//! `oleroma.engine.GelSound`: the app's whole sound in one object. The app hands over its settings
//! as JSON ([`engine::play::json`]) and says what happens (an item picked, a level opened, an action
//! run, each frame's signals and events); the engine plays it: whenever there is something to play
//! it opens Android's real-time audio stream ([`crate::out`]), mixes there, and closes the stream
//! after [`IDLE_MS`] of silence, keeping the last seconds it played as a WAV when asked ("Record
//! sound"). Opening and closing take the phone a while, so a thread of the player's own does both
//! (the keeper): the app's calls only ask for it and never wait.
//!
//! The direct buffer holds what isn't a single number: a click's place ([`click`] slots, then the
//! level's item ys), the frame's signals, and the stream's status, which [`sound_status`] writes.

use crate::io::{free, new, obj, shared};
use crate::out::{self, now_ns};
use crate::sound::{Cmd, GelMixer};
use engine::click::{ClickAt, ClickMoment, Goo, GooAt};
use engine::feedback::{signal, Event};
use engine::play::felt::{self, Felt};
use engine::play::{json, Do, Player, NO_LOOK};
use engine::taps::BounceTaps;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JObject, JString};
use jni::sys::{
    jboolean, jfloat, jfloatArray, jint, jintArray, jlong, jobjectArray, jshortArray, jstring,
};
use jni::JNIEnv;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

/// A click's slots in the buffer.
pub mod click {
    pub const INDEX: usize = 0;
    pub const COUNT: usize = 1;
    /// A stable hash of what the item is (its int bits), and whether it has one (1) or not (0).
    pub const KEY: usize = 2;
    pub const HAS_KEY: usize = 3;
    /// The item's own note, semitones (int bits), and whether it has one.
    pub const NOTE: usize = 4;
    pub const HAS_NOTE: usize = 5;
    /// The level's gel body: 0 the global one, 1 its own none, 2 its own (Hz, settle ms, mode damping).
    pub const GOO: usize = 6;
    pub const GOO_HZ: usize = 7;
    pub const GOO_SETTLE_MS: usize = 8;
    pub const GOO_DAMP: usize = 9;
    /// What the snap kicks the dot with (1 a plain one), the finger's speed 0..1, its place across
    /// the screen 0..1 (NaN not known).
    pub const KICK: usize = 10;
    pub const SPEED: usize = 11;
    pub const X: usize = 12;
    /// How many item ys follow (0: pitch doesn't follow the screen), then the ys.
    pub const YS: usize = 13;
    /// Room for the longest level an app opens (Swipely's file folders list up to 200).
    pub const MOST_YS: usize = 256;
    pub const N: usize = YS + 1 + MOST_YS;
}

/// Where the frame's signals start in the buffer, and the status after them.
pub const SIGNALS: usize = click::N;
pub const IN: usize = SIGNALS + signal::N;

/// The status slots (after [`IN`]): the stream is open (1) or not, its performance mode, sharing
/// mode, burst, buffer and capacity (frames), how often it ran dry, what a block costs (µs), and
/// how late the last note reached the speaker (ms, -1 not known).
pub mod status {
    pub const OPEN: usize = 0;
    pub const PERFORMANCE: usize = 1;
    pub const SHARING: usize = 2;
    pub const BURST: usize = 3;
    pub const BUFFER: usize = 4;
    pub const CAPACITY: usize = 5;
    pub const RAN_DRY: usize = 6;
    pub const COST_US: usize = 7;
    pub const LATE_MS: usize = 8;
    pub const N: usize = 9;
}

/// Silence this long, ms, closes the stream.
pub const IDLE_MS: i64 = 2_000;
/// No frame this long, ms, and the liquid counts as calm: nothing is drawing it.
const STALE_MS: i64 = 300;
/// How often the keeper looks at the stream, ms.
const KEEP_MS: u64 = 50;
/// The mixer's block, frames: 4 ms.
const BLOCK: usize = 192;
const NS_PER_MS: i64 = 1_000_000;

/// What the app's calls ask of the keeper.
#[derive(Clone, Copy, Debug, Default)]
struct Asked {
    /// Something is about to sound: a stream open, for [`IDLE_MS`] more at least.
    play: bool,
    /// The sound starts afresh: the open stream closed.
    restart: bool,
    /// The player goes: the stream closed, the keeper done.
    quit: bool,
}

pub struct GelSound {
    mixer: GelMixer,
    player: Mutex<Player>,
    /// What a moment makes the mixer do: the player's scratch.
    todo: Mutex<Vec<Do>>,
    ptr: *mut f32,
    /// The open stream's handle ([`crate::out`]); 0 none. Held only to look at it or change it,
    /// never while a stream opens or closes.
    stream: Mutex<jlong>,
    /// How a stream opens.
    open: out::Open,
    asked: Mutex<Asked>,
    /// Told each time something is asked.
    ask: Condvar,
    /// When the last frame's signals came, ms.
    last_frame: AtomicI64,
    /// The liquid was told it is calm since the last frame.
    calm: AtomicBool,
    /// Where "Record sound" keeps what played, when on.
    capture_dir: Mutex<Option<String>>,
    keeper: Mutex<Option<JoinHandle<()>>>,
}

// SAFETY: `ptr` is the Java object's direct buffer: each region is written by the one Java thread
// that calls with it (clicks, frames, status) before its call; everything else is behind locks
// or atomics.
unsafe impl Sync for GelSound {}
unsafe impl Send for GelSound {}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> i64 {
    now_ns() / NS_PER_MS
}

fn int(x: f32) -> i32 {
    x.to_bits() as i32
}

impl GelSound {
    fn new(open: out::Open) -> Self {
        Self {
            mixer: GelMixer::new(BLOCK),
            player: Mutex::new(Player::new()),
            todo: Mutex::new(Vec::with_capacity(64)),
            ptr: std::ptr::null_mut(),
            stream: Mutex::new(0),
            open,
            asked: Mutex::new(Asked::default()),
            ask: Condvar::new(),
            last_frame: AtomicI64::new(0),
            calm: AtomicBool::new(true),
            capture_dir: Mutex::new(None),
            keeper: Mutex::new(None),
        }
    }

    fn slots(&self, from: usize, n: usize) -> Option<&[f32]> {
        // SAFETY: `ptr` points at a direct buffer of at least IN + status::N floats that the Java
        // object holds for as long as this handle lives (checked by `sound_bind`).
        (!self.ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.ptr.add(from), n) })
    }

    /// Something is about to sound: the keeper opens a stream if none is, and keeps it.
    fn wake(&self) {
        lock(&self.asked).play = true;
        self.ask.notify_one();
    }

    /// Does `c` on the mixer; if that gives it something to play, a stream opens for it.
    fn send(&self, c: Cmd) {
        if self.mixer.send(c) {
            self.wake();
        }
    }

    /// The goo no longer heard ([`Player::hears`]), its sounds let go.
    fn calm_unheard(&self) {
        if !lock(&self.player).hears() && !self.calm.swap(true, Ordering::Relaxed) {
            self.send(Cmd::Follow([0.0; signal::N], 0.0));
        }
    }

    /// Starts the keeper of the player behind handle `h`.
    fn start_keeper(h: jlong) {
        let Some(t) = shared::<GelSound>(h) else {
            return;
        };
        let keeper = std::thread::Builder::new()
            .name("gel-sound".into())
            .spawn(move || {
                // `stop_keeper` joins this thread before the object goes.
                if let Some(t) = shared::<GelSound>(h) {
                    t.keep();
                }
            });
        *lock(&t.keeper) = keeper.ok();
    }

    /// Ends the keeper, which closes the stream it keeps.
    fn stop_keeper(&self) {
        lock(&self.asked).quit = true;
        self.ask.notify_one();
        if let Some(k) = lock(&self.keeper).take() {
            let _ = k.join();
        }
    }

    /// The keeper: opens a stream whenever one is asked for, and closes it once it is quiet or
    /// died, until the player goes.
    fn keep(&self) {
        while self.wait_for_ask() {
            let capture = lock(&self.player).setup().capture;
            let s = out::open_for(&self.mixer, capture, self.open);
            if s == 0 {
                // The phone gives none now: at most one try each look.
                std::thread::sleep(Duration::from_millis(KEEP_MS));
                continue;
            }
            *lock(&self.stream) = s;
            self.watch(s);
            if self.close() {
                self.wake();
            }
        }
    }

    /// Sleeps until a stream is asked for; false when the player goes.
    fn wait_for_ask(&self) -> bool {
        let mut a = lock(&self.asked);
        while !a.play && !a.quit {
            a = self.ask.wait(a).unwrap_or_else(|e| e.into_inner());
        }
        (a.play, a.restart) = (false, false);
        !a.quit
    }

    /// Stays while stream `s` is needed: until [`IDLE_MS`] of silence, its death, a restart or the
    /// player's end. Tells the liquid it is calm when no frame comes.
    fn watch(&self, s: jlong) {
        let mut last = now_ms();
        loop {
            std::thread::sleep(Duration::from_millis(KEEP_MS));
            let now = now_ms();
            if now - self.last_frame.load(Ordering::Relaxed) > STALE_MS
                && !self.calm.swap(true, Ordering::Relaxed)
            {
                self.send(Cmd::Liquid(0.0, 0.0, 0.0));
            }
            let st = out::state(s);
            let mut a = lock(&self.asked);
            if st & 1 != 0 || a.play {
                last = now;
            }
            if a.quit || a.restart || st & 2 != 0 || now - last > IDLE_MS {
                return;
            }
            a.play = false;
        }
    }

    /// Closes the open stream, saving what it played when "Record sound" is on. True when the
    /// mixer has something to play again.
    fn close(&self) -> bool {
        let s = std::mem::take(&mut *lock(&self.stream));
        let played = out::captured(s);
        let again = out::close(s);
        if let (Some(dir), Some(pcm)) = (lock(&self.capture_dir).clone(), played) {
            if !pcm.is_empty() {
                let _ = std::fs::write(format!("{dir}/click-capture.wav"), wav(&pcm));
            }
        }
        again
    }

    fn apply(&self, todo: &mut Vec<Do>) {
        let at = now_ns();
        for d in todo.drain(..) {
            self.send(Cmd::of(d, at));
        }
    }

    fn settings(&self, p: &Player) {
        for c in p.settings() {
            self.send(c);
        }
    }
}

/// Stereo float samples as a 16-bit WAV.
fn wav(pcm: &[f32]) -> Vec<u8> {
    let sr = engine::sound::SR as u32;
    let data = (pcm.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&sr.to_le_bytes());
    b.extend_from_slice(&(sr * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for v in pcm {
        b.extend_from_slice(&((v * 32_767.0).clamp(-32_768.0, 32_767.0) as i16).to_le_bytes());
    }
    b
}

// ---- Calls that take and give only numbers (fast) ----

/// The app's moment `kind` (`GelSound.PICK` ..) with item settings `look` (-1 none), the click's
/// place in the buffer ([`click`]).
pub fn sound_click(h: jlong, kind: jint, look: jint) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    let Some(c) = t.slots(0, click::N) else {
        return;
    };
    let ys_n = (c[click::YS].max(0.0) as usize).min(click::MOST_YS);
    let ys = &c[click::YS + 1..click::YS + 1 + ys_n];
    let goo = match c[click::GOO] as i32 {
        1 => GooAt::Own(None),
        2 => GooAt::Own(Some(Goo {
            hz: c[click::GOO_HZ],
            settle_ms: c[click::GOO_SETTLE_MS],
            mode_damp: c[click::GOO_DAMP],
        })),
        _ => GooAt::Global,
    };
    let at = ClickAt {
        index: c[click::INDEX] as i32,
        count: c[click::COUNT] as i32,
        key: (c[click::HAS_KEY] != 0.0).then(|| int(c[click::KEY])),
        ys: (ys_n > 0).then_some(ys),
        note: (c[click::HAS_NOTE] != 0.0).then(|| int(c[click::NOTE])),
        goo,
    };
    let x = c[click::X];
    let m = ClickMoment {
        kick: c[click::KICK],
        speed: c[click::SPEED],
        x: (!x.is_nan()).then_some(x),
        now_ms: now_ms(),
    };
    let mut todo = lock(&t.todo);
    lock(&t.player).play(
        kind,
        if look < 0 { NO_LOOK } else { look },
        Some(&at),
        m,
        &mut todo,
    );
    t.apply(&mut todo);
    drop(todo);
    t.calm_unheard();
}

/// The frame's signals (in the buffer), the frame `age_s` seconds old.
pub fn sound_follow(h: jlong, age_s: jfloat) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    let Some(i) = t.slots(SIGNALS, signal::N) else {
        return;
    };
    let mut s = [0f32; signal::N];
    s.copy_from_slice(i);
    t.last_frame.store(now_ms(), Ordering::Relaxed);
    t.calm.store(false, Ordering::Relaxed);
    t.send(Cmd::Follow(s, engine::play::age(age_s)));
}

/// A frame of the goo dot ([`crate::dot`]) at `frame_ms`: its signals and its events, each with the
/// time it is due. Nothing while none is heard ([`Player::hears`]).
pub fn sound_goo(h: jlong, signals: &[f32; signal::N], frame_ms: i64, events: &[Event]) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    if !lock(&t.player).hears() {
        return;
    }
    let now = now_ms();
    t.last_frame.store(now, Ordering::Relaxed);
    t.calm.store(false, Ordering::Relaxed);
    let age = engine::play::age((now - frame_ms) as f32 / 1000.0);
    t.send(Cmd::Follow(*signals, age));
    for e in events {
        if let Some(delay) = engine::play::due(e.kind, (e.time_ms - now) as f32) {
            t.send(Cmd::Event(e.kind, delay, e.size, e.way));
        }
    }
}

/// The goo is gone, and the finger off it.
pub fn sound_gone(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        lock(&t.player).leave();
    }
    sound_calm(h);
}

/// The goo is left: a last calm frame, so its sounds let go.
pub fn sound_calm(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        t.send(Cmd::Follow([0.0; signal::N], 0.0));
        t.calm.store(true, Ordering::Relaxed);
    }
}

/// One of the engine's events, due in `delay_ms`; negative: it was, that long ago.
pub fn sound_event(h: jlong, kind: jint, delay_ms: jfloat, size: jfloat, way: jfloat) {
    let Some(delay_ms) = engine::play::due(kind, delay_ms) else {
        return;
    };
    if let Some(t) = shared::<GelSound>(h) {
        t.send(Cmd::Event(kind, delay_ms, size, way));
    }
}

/// The finger left its item or lifted: every held note lets go.
pub fn sound_release_held(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        t.send(Cmd::ReleaseHeld);
    }
}

/// A swipe starts (or a sound is coming): the stream is asked for now, so the first click isn't late.
pub fn sound_wake(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        if lock(&t.player).setup().click.on {
            t.wake();
        }
    }
}

/// The player and the mixer made anew, set up as they were, on a stream opened anew. The keeper
/// closes one that is open, so the call doesn't wait for it; what is asked from now on sounds on
/// the next.
pub fn sound_restart(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        let mut p = lock(&t.player);
        p.restart();
        if t.mixer.restart() {
            lock(&t.asked).restart = true;
        }
        t.settings(&p);
    }
}

/// Where the mix plays (`GelSound.FULL_RANGE`, `PHONE_SPEAKER`).
pub fn sound_output(h: jlong, output: jint) {
    crate::sound::send_to(shared::<GelSound>(h).map(|t| &t.mixer), output);
}

/// The stream's status into the buffer ([`status`]).
pub fn sound_status(h: jlong) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    if t.ptr.is_null() {
        return;
    }
    // Held, so the keeper doesn't close the stream while it is read.
    let open = lock(&t.stream);
    let s = *open;
    // SAFETY: as in `slots`.
    let o = unsafe { std::slice::from_raw_parts_mut(t.ptr.add(IN), status::N) };
    o[status::OPEN] = (s != 0) as i32 as f32;
    for (slot, kind) in [
        (status::PERFORMANCE, 0),
        (status::SHARING, 1),
        (status::BURST, 2),
        (status::BUFFER, 3),
        (status::CAPACITY, 4),
        (status::RAN_DRY, 5),
        (status::COST_US, 6),
    ] {
        o[slot] = out::info(s, kind) as f32;
    }
    o[status::LATE_MS] = out::latency(s);
}

// ---- Slow calls ----

pub extern "system" fn sound_new(_env: JNIEnv, _c: JClass) -> jlong {
    let h = new(GelSound::new(out::open));
    GelSound::start_keeper(h);
    h
}

pub extern "system" fn sound_free(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        t.stop_keeper();
    }
    free::<GelSound>(h)
}

pub extern "system" fn sound_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelSound>(h) else {
        return 0;
    };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < (IN + status::N) * 4 || !(ptr as usize).is_multiple_of(4) {
        return 0;
    }
    t.ptr = ptr as *mut f32;
    1
}

fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(Into::into)
}

/// New global settings, as JSON (`spec/sound/SETUP.md`); false when it isn't JSON. Every item's
/// own settings stay, over the new ones.
pub extern "system" fn sound_setup(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    json_text: JString,
) -> jboolean {
    let Some(t) = shared::<GelSound>(h) else {
        return 0;
    };
    let Some(s) = text(&mut env, &json_text).and_then(|j| json::setup(&j)) else {
        return 0;
    };
    let mut p = lock(&t.player);
    p.set(s);
    t.settings(&p);
    1
}

/// Item settings numbered `id`, as JSON over the global ones; null drops them.
pub extern "system" fn sound_look(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    id: jint,
    json_text: JString,
) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    let j = text(&mut env, &json_text);
    lock(&t.player).look(id, j.as_deref());
}

/// Where "Record sound" keeps what played (`click-capture.wav` there); null nowhere.
pub extern "system" fn sound_capture_dir(mut env: JNIEnv, _c: JClass, h: jlong, dir: JString) {
    if let Some(t) = shared::<GelSound>(h) {
        *lock(&t.capture_dir) = text(&mut env, &dir);
    }
}

/// What `kind`'s click with item settings `look` sounds like, for the vibration: count, gap ms,
/// fade, attack ms, decay ms, level.
pub extern "system" fn sound_pulses<'a>(
    env: JNIEnv<'a>,
    _c: JClass,
    h: jlong,
    kind: jint,
    look: jint,
) -> jfloatArray {
    let Some(t) = shared::<GelSound>(h) else {
        return std::ptr::null_mut();
    };
    let p = lock(&t.player).pulses(kind, look);
    let v = [
        p.count as f32,
        p.gap_ms,
        p.fade,
        p.attack_ms,
        p.decay_ms,
        p.level,
    ];
    let Ok(a) = env.new_float_array(v.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&a, 0, &v).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

/// `kind`'s click with item settings `look`, rendered alone as 16-bit mono at its level: the settings' graph.
pub extern "system" fn sound_wave<'a>(
    env: JNIEnv<'a>,
    _c: JClass,
    h: jlong,
    kind: jint,
    look: jint,
) -> jshortArray {
    let Some(t) = shared::<GelSound>(h) else {
        return std::ptr::null_mut();
    };
    let w = lock(&t.player).wave(kind, look);
    let Ok(a) = env.new_short_array(w.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_short_array_region(&a, 0, &w).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

/// `kind`'s click's pitch with item settings `look`, Hz.
pub extern "system" fn sound_pitch(
    _env: JNIEnv,
    _c: JClass,
    h: jlong,
    kind: jint,
    look: jint,
) -> jfloat {
    shared::<GelSound>(h).map_or(0.0, |t| lock(&t.player).pitch(kind, look))
}

/// `kind`'s click with item settings `look` as the settings play it (at its plain pitch, never held).
pub extern "system" fn sound_preview(_env: JNIEnv, _c: JClass, h: jlong, kind: jint, look: jint) {
    let Some(t) = shared::<GelSound>(h) else {
        return;
    };
    let mut todo = lock(&t.todo);
    lock(&t.player).preview(kind, look, &mut todo);
    t.apply(&mut todo);
}

/// Goo sound `json` struck once ([`Player::audition`](engine::play::Player::audition)); false
/// when it isn't one.
#[allow(clippy::too_many_arguments)]
pub extern "system" fn sound_audition(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    json_text: JString,
    source: jint,
    size: jfloat,
    kick: jfloat,
    held: jboolean,
) -> jboolean {
    let Some(t) = shared::<GelSound>(h) else {
        return 0;
    };
    let Some(j) = text(&mut env, &json_text) else {
        return 0;
    };
    let Some(p) = lock(&t.player).audition(&j, source, size, kick, held != 0) else {
        return 0;
    };
    t.send(Cmd::Start(p, now_ns()));
    1
}

/// `kind`'s click with item settings `look` as a vibration ([`felt::vibration`]), `n` taps of the
/// bounce after it; null when nothing of it is felt.
#[allow(clippy::too_many_arguments)]
pub extern "system" fn sound_vibration<'a>(
    env: JNIEnv<'a>,
    _c: JClass,
    h: jlong,
    kind: jint,
    look: jint,
    strength: jfloat,
    length_ms: jint,
    repeats: jboolean,
    n: jint,
    tap_ms: JFloatArray,
    tap_level: JFloatArray,
    bounce: jfloat,
) -> jintArray {
    let none = std::ptr::null_mut();
    let Some(t) = shared::<GelSound>(h) else {
        return none;
    };
    let p = lock(&t.player).pulses(kind, look);
    let mut taps = [[0f32; BounceTaps::MAX]; 2];
    let n = (n.max(0) as usize).min(BounceTaps::MAX);
    if n > 0 {
        for (out, from) in taps.iter_mut().zip([&tap_ms, &tap_level]) {
            if from.is_null() || env.get_float_array_region(from, 0, &mut out[..n]).is_err() {
                return none;
            }
        }
    }
    let felt = Felt {
        strength,
        length_ms,
        repeats: repeats != 0,
        bounce,
    };
    let v = felt::vibration(&p, &felt, (&taps[0][..n], &taps[1][..n]));
    if v.is_empty() {
        return none;
    }
    env.new_int_array(v.len() as i32)
        .and_then(|a| env.set_int_array_region(&a, 0, &v).map(|()| a))
        .map_or(none, |a| a.into_raw())
}

/// The note item `index` of `count` gets from the scale or tune, cents from the plain pitch, the
/// items listed down the screen (`down`) or up it; NaN when it has none of its own.
pub extern "system" fn sound_note(
    _env: JNIEnv,
    _c: JClass,
    h: jlong,
    index: jint,
    count: jint,
    down: jboolean,
) -> jfloat {
    shared::<GelSound>(h)
        .and_then(|t| {
            let p = lock(&t.player);
            p.setup().click.fx.note_of(index, count, down != 0)
        })
        .unwrap_or(f32::NAN)
}

/// `cents` from middle C as a note's name.
pub extern "system" fn sound_note_name(env: JNIEnv, _c: JClass, cents: jfloat) -> jstring {
    crate::chip::string(&env, &engine::click::note_name(cents))
}

/// The scales (`tunes`: the tunes) a click can follow: each one's id, then its label.
pub extern "system" fn sound_scales(mut env: JNIEnv, _c: JClass, tunes: jboolean) -> jobjectArray {
    use engine::click::{melodies::TUNES, SCALES};
    let words: Vec<&str> = if tunes != 0 {
        TUNES.iter().flat_map(|t| [t.0, t.1]).collect()
    } else {
        SCALES.iter().flat_map(|s| [s.0, s.1]).collect()
    };
    let fill = |env: &mut JNIEnv| -> jni::errors::Result<jobjectArray> {
        let none = JObject::null();
        let a = env.new_object_array(words.len() as i32, "java/lang/String", none)?;
        for (k, w) in words.iter().enumerate() {
            let s = env.new_string(w)?;
            env.set_object_array_element(&a, k as i32, &s)?;
            env.delete_local_ref(s)?;
        }
        Ok(a.into_raw())
    };
    fill(&mut env).unwrap_or(std::ptr::null_mut())
}

/// The ready-made sounds, as JSON ([`engine::play::presets::json`]).
pub extern "system" fn sound_presets(env: JNIEnv, _c: JClass) -> jstring {
    crate::chip::string(&env, &engine::play::presets::json())
}

/// How far a full Pitch effect bends by a signal that shifts it, cents.
pub extern "system" fn sound_shift_cents(_env: JNIEnv, _c: JClass) -> jfloat {
    engine::sound::fx::SHIFT_CENTS
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::feedback::event;
    use engine::sound::Output;

    #[test]
    fn a_click_reaches_the_mixer_and_sounds() {
        let mut t = GelSound::new(out::open);
        let mut buf = vec![0f32; IN + status::N];
        t.ptr = buf.as_mut_ptr();
        {
            let mut p = lock(&t.player);
            p.set(json::setup(r#"{"on":true,"volume":100}"#).unwrap());
            t.settings(&p);
        }
        buf[click::INDEX] = -1.0;
        buf[click::KICK] = 1.0;
        buf[click::X] = f32::NAN;
        let h = &t as *const GelSound as jlong;
        sound_click(h, engine::click::kind::TICK, -1);
        let mut m = t.mixer.mixer();
        assert!(m.render(1.0));
        assert!(m.out.iter().any(|v| v.abs() > 1e-3), "the click is heard");
    }

    /// A player as the app has it: its keeper running, its streams opened by `open`, its settings
    /// `setup`. It goes when dropped.
    struct Playing {
        h: jlong,
        buf: Vec<f32>,
    }

    impl Playing {
        fn new(open: out::Open, setup: &str) -> Playing {
            let mut buf = vec![0f32; IN + status::N];
            let mut t = GelSound::new(open);
            t.ptr = buf.as_mut_ptr();
            {
                let mut p = lock(&t.player);
                p.set(json::setup(setup).unwrap());
                t.settings(&p);
            }
            let h = new(t);
            GelSound::start_keeper(h);
            Playing { h, buf }
        }

        fn sound(&self) -> &GelSound {
            shared(self.h).unwrap()
        }

        /// The app writes `v` into slot `i` of the buffer.
        fn put(&mut self, i: usize, v: f32) {
            self.buf[i] = v;
        }

        /// The stream once one is open (`open`), or 0 once none is; within a few seconds.
        fn stream(&self, open: bool) -> jlong {
            for _ in 0..400 {
                let s = *lock(&self.sound().stream);
                if (s != 0) == open {
                    return s;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no stream {}", if open { "opened" } else { "closed" });
        }

        /// Plays the open stream until it is silent, then waits for it to close.
        fn quiet(&self) {
            let s = self.stream(true);
            while out::fake::play(s, 100, BLOCK) > 0.0 {}
            self.stream(false);
        }

        /// A frame with the liquid stirred this much, 0..1.
        fn stir(&mut self, energy: f32) {
            self.put(SIGNALS + signal::ENERGY, energy);
            sound_follow(self.h, 0.0);
        }

        fn sounding(&self) -> usize {
            let m = self.sound().mixer.mixer();
            m.voices.iter().filter(|v| v.active).count()
        }
    }

    impl Drop for Playing {
        fn drop(&mut self) {
            self.sound().stop_keeper();
            free::<GelSound>(self.h);
        }
    }

    /// A chime at each sparkle's flash.
    const CHIME: &str = r#"{"on":true,"volume":100,"bank":{"sounds":[
        {"trigger":"flash","instrument":"glass","hz":2000,"level":100}]}}"#;
    /// A tone while the liquid is stirred past 30 %.
    const STIR: &str = r#"{"on":true,"volume":100,"bank":{"sounds":[
        {"trigger":"stir","instrument":"sine","hz":600,"level":100,"gate":30}]}}"#;

    #[test]
    fn a_swipe_never_waits_for_the_stream_to_open() {
        // Review 2026-12-23, number 4: a stream that takes the phone long to open held the app's
        // main thread up.
        fn slow(live: Box<out::Live>) -> jlong {
            std::thread::sleep(Duration::from_millis(800));
            out::fake::open(live)
        }
        let mut p = Playing::new(slow, r#"{"on":true,"volume":100}"#);
        let t0 = std::time::Instant::now();
        sound_wake(p.h);
        std::thread::sleep(Duration::from_millis(100));
        // The stream is opening now: a click, a frame and the status don't wait for it either.
        p.put(click::KICK, 1.0);
        sound_click(p.h, engine::click::kind::TICK, -1);
        p.stir(0.0);
        sound_status(p.h);
        let took = t0.elapsed().as_millis();
        assert!(took < 500, "{took} ms");
        assert!(
            out::fake::play(p.stream(true), 20, BLOCK) > 1e-3,
            "the click is heard"
        );
    }

    #[test]
    fn a_goo_sound_after_a_quiet_while_is_heard_at_once_and_once() {
        // Number 16: with the stream closed after its quiet seconds, goo sounds went unheard and
        // piled up until the next click.
        let p = Playing::new(out::fake::open, CHIME);
        sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
        p.quiet();
        sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
        assert!(
            out::fake::play(p.stream(true), 20, BLOCK) > 1e-3,
            "the chime is heard"
        );
        assert_eq!(p.sounding(), 1);
    }

    #[test]
    fn a_restart_silences_what_sounds_and_the_next_sound_is_heard_on_a_new_stream() {
        let p = Playing::new(out::fake::open, CHIME);
        sound_output(p.h, 1);
        // With no stream open: at once.
        sound_restart(p.h);
        sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
        let s = p.stream(true);
        assert!(out::fake::play(s, 5, BLOCK) > 1e-3, "heard, as set up");
        // Mid-sound: the old stream closes, and a sound asked for right after isn't lost.
        sound_output(p.h, 0);
        sound_output(p.h, 1);
        sound_restart(p.h);
        sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
        // (A new stream may come where the old one was: the keeper took the restart once it closed.)
        for _ in 0..400 {
            if !lock(&p.sound().asked).restart {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!lock(&p.sound().asked).restart, "the old one closed");
        let new = p.stream(true);
        assert!(out::fake::play(new, 20, BLOCK) > 1e-3, "heard");
        assert_eq!(p.sounding(), 1, "the old one is gone");
        assert!(p.sound().mixer.mixer().output == Output::PhoneSpeaker);
    }

    #[test]
    fn a_sound_on_a_state_opens_the_stream_as_the_liquid_gets_there() {
        let mut p = Playing::new(out::fake::open, STIR);
        p.stir(0.1);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(
            *lock(&p.sound().stream),
            0,
            "under its gate there is nothing to play"
        );
        p.stir(0.9);
        assert!(
            out::fake::play(p.stream(true), 100, BLOCK) > 1e-3,
            "it is heard"
        );
    }

    #[test]
    fn a_stream_that_dies_takes_the_rest_of_its_sounds_with_it() {
        // Number 28: headphones gone mid-sound left the rest of it for the next swipe.
        let p = Playing::new(out::fake::open, CHIME);
        sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
        let s = p.stream(true);
        assert!(out::fake::play(s, 5, BLOCK) > 1e-3);
        assert_eq!(p.sounding(), 1);
        out::fake::die(s);
        p.stream(false);
        sound_wake(p.h);
        assert_eq!(out::fake::play(p.stream(true), 50, BLOCK), 0.0);
    }

    #[test]
    fn sounds_the_phone_gave_no_stream_for_never_pile_up() {
        let p = Playing::new(out::open, CHIME);
        for _ in 0..5 {
            sound_event(p.h, event::GLINT, 0.0, 1.0, 0.0);
            std::thread::sleep(Duration::from_millis(120));
        }
        assert_eq!(p.sounding(), 0);
    }

    #[test]
    fn a_pick_far_down_a_long_list_plays() {
        // Number 1: the 65th item closed the app.
        let mut p = Playing::new(out::fake::open, r#"{"on":true,"volume":100}"#);
        p.put(click::X, f32::NAN);
        p.put(click::KICK, 1.0);
        for (count, index) in [(200, 64), (200, 199), (300, 299)] {
            p.put(click::COUNT, count as f32);
            p.put(click::INDEX, index as f32);
            p.put(click::YS, count.min(click::MOST_YS) as f32);
            sound_click(p.h, engine::click::kind::TICK, -1);
        }
        assert!(out::fake::play(p.stream(true), 20, BLOCK) > 1e-3);
    }

    #[test]
    fn the_capture_is_a_stereo_wav() {
        let w = wav(&[0.5, -0.5]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 48);
        assert_eq!(i16::from_le_bytes([w[44], w[45]]), 16_383);
    }
}
