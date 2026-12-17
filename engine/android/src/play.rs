//! `oleroma.engine.GelSound`: the app's whole sound in one object. The app hands over its settings
//! as JSON ([`engine::play::json`]) and says what happens (an item picked, a level opened, an action
//! run, each frame's signals and events); the engine plays it: it opens Android's real-time audio
//! stream ([`crate::out`]) at the first sound, mixes there, and closes the stream after
//! [`IDLE_MS`] of silence, keeping the last seconds it played as a WAV when asked ("Record sound").
//!
//! The direct buffer holds what isn't a single number: a click's place ([`click`] slots, then the
//! level's item ys), the frame's signals, and the stream's status, which [`sound_status`] writes.

use crate::io::{free, new, obj, shared};
use crate::out::{self, now_ns};
use crate::sound::{Cmd, GelMixer};
use engine::click::{ClickAt, ClickMoment, Goo, GooAt};
use engine::feedback::signal;
use engine::play::{json, Do, Player, NO_LOOK};
use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jfloat, jfloatArray, jint, jlong, jshortArray};
use jni::JNIEnv;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};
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
    pub const MOST_YS: usize = 64;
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

pub struct GelSound {
    mixer: GelMixer,
    player: Mutex<Player>,
    /// What a moment makes the mixer do: the player's scratch.
    todo: Mutex<Vec<Do>>,
    ptr: *mut f32,
    /// The open stream's handle ([`crate::out`]); 0 none.
    stream: Mutex<jlong>,
    /// When anything last happened or sounded, and the last frame's signals came, ms.
    last: AtomicI64,
    last_frame: AtomicI64,
    /// The liquid was told it is calm since the last frame.
    calm: AtomicBool,
    /// Where "Record sound" keeps what played, when on.
    capture_dir: Mutex<Option<String>>,
    keeper: Mutex<Option<JoinHandle<()>>>,
    quit: AtomicBool,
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
    fn new() -> Self {
        Self {
            mixer: GelMixer::new(BLOCK),
            player: Mutex::new(Player::new()),
            todo: Mutex::new(Vec::with_capacity(64)),
            ptr: std::ptr::null_mut(),
            stream: Mutex::new(0),
            last: AtomicI64::new(0),
            last_frame: AtomicI64::new(0),
            calm: AtomicBool::new(true),
            capture_dir: Mutex::new(None),
            keeper: Mutex::new(None),
            quit: AtomicBool::new(false),
        }
    }

    fn slots(&self, from: usize, n: usize) -> Option<&[f32]> {
        // SAFETY: `ptr` points at a direct buffer of at least IN + status::N floats that the Java
        // object holds for as long as this handle lives (checked by `sound_bind`).
        (!self.ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.ptr.add(from), n) })
    }

    /// Something is about to sound: the stream opens if it is shut, and the keeper watches it.
    fn wake(&self) {
        self.last.store(now_ms(), Ordering::Relaxed);
        let mut s = lock(&self.stream);
        if *s != 0 {
            return;
        }
        let capture = lock(&self.player).setup().capture;
        *s = out::open_for(&self.mixer, capture);
        if *s == 0 {
            return;
        }
        let mut k = lock(&self.keeper);
        if let Some(old) = k.take() {
            let _ = old.join();
        }
        let me = self as *const GelSound as usize;
        // SAFETY: `sound_free` stops and joins the keeper before the object goes.
        *k = Some(std::thread::spawn(move || {
            unsafe { &*(me as *const GelSound) }.keep()
        }));
    }

    /// The keeper: closes the stream after [`IDLE_MS`] of silence or once it died, and tells the
    /// liquid it is calm when no frame comes.
    fn keep(&self) {
        loop {
            std::thread::sleep(Duration::from_millis(KEEP_MS));
            let now = now_ms();
            if now - self.last_frame.load(Ordering::Relaxed) > STALE_MS
                && !self.calm.swap(true, Ordering::Relaxed)
            {
                self.mixer.send(Cmd::Liquid(0.0, 0.0, 0.0));
            }
            let mut s = lock(&self.stream);
            let st = out::state(*s);
            if st & 1 != 0 {
                self.last.store(now, Ordering::Relaxed);
            }
            let idle = now - self.last.load(Ordering::Relaxed) > IDLE_MS;
            if !(self.quit.load(Ordering::Relaxed) || st & 2 != 0 || idle) {
                continue;
            }
            self.close(&mut s);
            return;
        }
    }

    /// Closes the open stream, saving what it played when "Record sound" is on.
    fn close(&self, s: &mut jlong) {
        if *s == 0 {
            return;
        }
        let played = out::captured(*s);
        out::close(*s);
        *s = 0;
        if let (Some(dir), Some(pcm)) = (lock(&self.capture_dir).clone(), played) {
            if !pcm.is_empty() {
                let _ = std::fs::write(format!("{dir}/click-capture.wav"), wav(&pcm));
            }
        }
    }

    fn apply(&self, todo: &mut Vec<Do>) {
        let at = now_ns();
        for d in todo.drain(..) {
            self.mixer.send(match d {
                Do::Pulse(k) => Cmd::Pulse(k, 0.0, 1.0),
                Do::ReleaseHeld => Cmd::ReleaseHeld,
                Do::Start(p) => Cmd::Start(p, at),
            });
        }
    }

    fn settings(&self, p: &Player) {
        let (max_voices, room, stereo, volume, viscosity, settle_ms) = p.setup().click.mixer();
        self.mixer.send(Cmd::Settings {
            max_voices,
            room,
            stereo,
            volume,
            viscosity,
            settle_ms,
        });
        self.mixer.send(Cmd::Bank(Box::new(p.setup().bank.clone())));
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
    if todo.iter().any(|d| matches!(d, Do::Start(_))) {
        t.wake();
    }
    t.apply(&mut todo);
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
    t.mixer.send(Cmd::Follow(s, age_s));
}

/// One of the engine's events, due in `delay_ms`.
pub fn sound_event(h: jlong, kind: jint, delay_ms: jfloat, size: jfloat, way: jfloat) {
    if let Some(t) = shared::<GelSound>(h) {
        t.mixer.send(Cmd::Event(kind, delay_ms, size, way));
    }
}

/// The finger left its item or lifted: every held note lets go.
pub fn sound_release_held(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        t.mixer.send(Cmd::ReleaseHeld);
    }
}

/// A swipe starts (or a sound is coming): the stream opens now, so the first click isn't late.
pub fn sound_wake(h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        if lock(&t.player).setup().click.on {
            t.wake();
        }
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
    let s = *lock(&t.stream);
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
    new(GelSound::new())
}

pub extern "system" fn sound_free(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = shared::<GelSound>(h) {
        t.quit.store(true, Ordering::Relaxed);
        if let Some(k) = lock(&t.keeper).take() {
            let _ = k.join();
        }
        t.close(&mut lock(&t.stream));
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
/// own settings are dropped: the app hands them again.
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
    if !todo.is_empty() {
        t.wake();
    }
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
    t.wake();
    t.mixer.send(Cmd::Start(p, now_ns()));
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_reaches_the_mixer_and_sounds() {
        let mut t = GelSound::new();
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

    #[test]
    fn the_capture_is_a_stereo_wav() {
        let w = wav(&[0.5, -0.5]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 48);
        assert_eq!(i16::from_le_bytes([w[44], w[45]]), 16_383);
    }
}
