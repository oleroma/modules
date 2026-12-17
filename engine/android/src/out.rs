//! `oleroma.engine.GelOut`: a live mixer ([`GelMixer`]) played through Android's real-time audio
//! stream (AAudio). The phone's audio thread asks for sound exactly when the speaker needs it and the
//! callback mixes it there and then, so what was struck reaches the speaker after only the stream's
//! own small buffer: one mixed block and two of the phone's bursts, fixed. The app's thread keeps feeding the mixer (notes,
//! signals, events) through `GelMixer`'s calls, which queue for the callback while it plays.
//!
//! The stream measures itself: how late the last struck note reached the speaker (from the
//! stream's timestamps), how often it ran dry, and what a block costs to mix. It keeps the last
//! seconds it played, for the app's "Record sound".
//!
//! Off Android (the host tests) there is no stream: [`out_open`] gives 0 and every other call is
//! inert.

// Off Android only the mixing ([`Live::fill`]) runs, in the tests below.
#![cfg_attr(not(target_os = "android"), allow(dead_code, clippy::boxed_local))]

use crate::io::{free, shared};
use crate::sound::{Cmd, GelMixer};
use jni::objects::JClass;
use jni::sys::{jboolean, jfloat, jfloatArray, jint, jlong};
use jni::JNIEnv;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Mutex;

/// The stream's rate, frames a second: the mixer's own.
const SR: i64 = engine::sound::SR as i64;
/// Bursts the stream's buffer holds besides the block the callback may have to mix: the one
/// playing, and one of slack for the audio thread's own timing.
const BURSTS: usize = 2;
/// Seconds of what it played kept for "Record sound".
const CAPTURE_S: usize = 8;
/// Bound to the stream's mixing: how far its filters are open, as the app's mixer uses it.
const FILTER_K: f32 = 1.0;

/// Now on the monotonic clock, ns: Java's `System.nanoTime` and the stream's timestamps use it.
#[cfg(target_os = "android")]
pub fn now_ns() -> i64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    const CLOCK_MONOTONIC: i32 = 1;
    extern "C" {
        fn clock_gettime(clock: i32, t: *mut Timespec) -> i32;
    }
    let mut t = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a valid pointer to a timespec; CLOCK_MONOTONIC always exists.
    unsafe { clock_gettime(CLOCK_MONOTONIC, &mut t) };
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

/// Off Android (the host tests): ns since the first call, which is all the tests compare.
#[cfg(not(target_os = "android"))]
pub fn now_ns() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_nanos() as i64
}

/// What the callback and the app's thread share. Boxed, so its place never moves.
struct Live {
    /// The mixer, kept alive by the Java object for as long as the stream is open.
    mixer: *const GelMixer,
    /// Touched by the callback only (one callback at a time): the last mixed block's frames
    /// not yet handed out, and where the next one starts.
    pending: Mutex<Pending>,
    /// Anything sounded in the last block mixed.
    busy: AtomicBool,
    /// The stream died (its device went away, the audio server restarted): the app opens a new one.
    dead: AtomicBool,
    /// The output frame the last struck note starts at, and when it was struck (ns); -1 none yet.
    onset_frame: AtomicI64,
    onset_struck_ns: AtomicI64,
    /// What the last block cost to mix, ns.
    cost_ns: AtomicU64,
}

struct Pending {
    left: Vec<f32>,
    at: usize,
    /// Frames handed to the stream so far.
    handed: i64,
    /// The app's calls taken for the next block.
    cmds: Vec<Cmd>,
    capture: Vec<f32>,
    cap_at: usize,
    cap_full: bool,
}

// SAFETY: `mixer` points at a `GelMixer`, which is Sync; it outlives the stream (see `Live::mixer`).
unsafe impl Send for Live {}
unsafe impl Sync for Live {}

pub struct GelOut {
    stream: *mut c_void,
    live: Box<Live>,
}

impl Live {
    /// Fills `out` (`frames` stereo frames) from the mixer, a block at a time.
    fn fill(&self, out: &mut [f32]) {
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: as in `Live::mixer`.
        let g = unsafe { &*self.mixer };
        let mut done = 0;
        while done < out.len() {
            if p.at == p.left.len() {
                let start = p.handed + (done / 2) as i64;
                let t0 = now_ns();
                let p = &mut *p;
                g.take(&mut p.cmds);
                // Only this callback takes the mixer while the stream plays: no waiting here.
                let mut m = g.mixer();
                let mut struck = None;
                for c in p.cmds.drain(..) {
                    struck = c.apply(&mut m).or(struck);
                }
                let any = m.render(FILTER_K);
                p.left.clear();
                p.left.extend_from_slice(&m.out);
                drop(m);
                self.cost_ns
                    .store((now_ns() - t0).max(0) as u64, Ordering::Relaxed);
                self.busy.store(any, Ordering::Relaxed);
                p.at = 0;
                if let Some(at) = struck {
                    self.onset_struck_ns.store(at, Ordering::Relaxed);
                    self.onset_frame.store(start, Ordering::Release);
                }
            }
            let n = (p.left.len() - p.at).min(out.len() - done);
            let (from, to) = (p.at, p.at + n);
            out[done..done + n].copy_from_slice(&p.left[from..to]);
            p.at = to;
            done += n;
        }
        p.handed += (out.len() / 2) as i64;
        if !p.capture.is_empty() {
            for &v in out.iter() {
                let i = p.cap_at;
                p.capture[i] = v;
                p.cap_at += 1;
                if p.cap_at == p.capture.len() {
                    p.cap_at = 0;
                    p.cap_full = true;
                }
            }
        }
    }
}

#[cfg(target_os = "android")]
mod sys {
    use std::ffi::c_void;

    pub type Stream = c_void;
    pub type Builder = c_void;
    pub type DataCb = unsafe extern "C" fn(*mut Stream, *mut c_void, *mut c_void, i32) -> i32;
    pub type ErrorCb = unsafe extern "C" fn(*mut Stream, *mut c_void, i32);

    pub const OK: i32 = 0;
    pub const FORMAT_PCM_FLOAT: i32 = 2;
    pub const SHARING_EXCLUSIVE: i32 = 0;
    pub const PERFORMANCE_LOW_LATENCY: i32 = 12;
    pub const USAGE_ASSISTANCE_SONIFICATION: i32 = 13;
    pub const CONTENT_SONIFICATION: i32 = 4;
    pub const CALLBACK_CONTINUE: i32 = 0;
    pub const CLOCK_MONOTONIC: i32 = 1;

    #[link(name = "aaudio")]
    extern "C" {
        pub fn AAudio_createStreamBuilder(b: *mut *mut Builder) -> i32;
        pub fn AAudioStreamBuilder_setFormat(b: *mut Builder, f: i32);
        pub fn AAudioStreamBuilder_setChannelCount(b: *mut Builder, n: i32);
        pub fn AAudioStreamBuilder_setSampleRate(b: *mut Builder, sr: i32);
        pub fn AAudioStreamBuilder_setSharingMode(b: *mut Builder, m: i32);
        pub fn AAudioStreamBuilder_setPerformanceMode(b: *mut Builder, m: i32);
        pub fn AAudioStreamBuilder_setUsage(b: *mut Builder, u: i32);
        pub fn AAudioStreamBuilder_setContentType(b: *mut Builder, c: i32);
        pub fn AAudioStreamBuilder_setDataCallback(b: *mut Builder, cb: DataCb, user: *mut c_void);
        pub fn AAudioStreamBuilder_setErrorCallback(
            b: *mut Builder,
            cb: ErrorCb,
            user: *mut c_void,
        );
        pub fn AAudioStreamBuilder_openStream(b: *mut Builder, s: *mut *mut Stream) -> i32;
        pub fn AAudioStreamBuilder_delete(b: *mut Builder) -> i32;
        pub fn AAudioStream_requestStart(s: *mut Stream) -> i32;
        pub fn AAudioStream_requestStop(s: *mut Stream) -> i32;
        pub fn AAudioStream_close(s: *mut Stream) -> i32;
        pub fn AAudioStream_getFramesPerBurst(s: *mut Stream) -> i32;
        pub fn AAudioStream_setBufferSizeInFrames(s: *mut Stream, n: i32) -> i32;
        pub fn AAudioStream_getBufferSizeInFrames(s: *mut Stream) -> i32;
        pub fn AAudioStream_getBufferCapacityInFrames(s: *mut Stream) -> i32;
        pub fn AAudioStream_getPerformanceMode(s: *mut Stream) -> i32;
        pub fn AAudioStream_getSharingMode(s: *mut Stream) -> i32;
        pub fn AAudioStream_getSampleRate(s: *mut Stream) -> i32;
        pub fn AAudioStream_getChannelCount(s: *mut Stream) -> i32;
        pub fn AAudioStream_getFormat(s: *mut Stream) -> i32;
        pub fn AAudioStream_getXRunCount(s: *mut Stream) -> i32;
        pub fn AAudioStream_getTimestamp(
            s: *mut Stream,
            clock: i32,
            frame: *mut i64,
            ns: *mut i64,
        ) -> i32;
    }
}

#[cfg(target_os = "android")]
unsafe extern "C" fn on_data(
    _s: *mut c_void,
    user: *mut c_void,
    data: *mut c_void,
    frames: i32,
) -> i32 {
    // SAFETY: `user` is the stream's `Live`, alive until the stream is closed; `data` holds
    // `frames` stereo float frames (the format the stream was opened with, checked in `out_open`).
    let live = unsafe { &*(user as *const Live) };
    let out =
        unsafe { std::slice::from_raw_parts_mut(data as *mut f32, frames.max(0) as usize * 2) };
    live.fill(out);
    sys::CALLBACK_CONTINUE
}

#[cfg(target_os = "android")]
unsafe extern "C" fn on_error(_s: *mut c_void, user: *mut c_void, _err: i32) {
    // SAFETY: as in `on_data`.
    let live = unsafe { &*(user as *const Live) };
    live.dead.store(true, Ordering::Release);
}

/// A stream playing the mixer `mixer` ([`GelMixer`]'s handle), started; 0 when none could be opened
/// (or it isn't the stereo float stream asked for, or off Android).
pub extern "system" fn out_open(
    _env: JNIEnv,
    _c: JClass,
    mixer: jlong,
    capture: jboolean,
) -> jlong {
    match shared::<GelMixer>(mixer) {
        Some(m) => open_for(m, capture != 0),
        None => 0,
    }
}

/// A stream playing `m` (which must outlive it), keeping what it plays when `capture`; 0 when the
/// phone gives none.
pub(crate) fn open_for(m: &GelMixer, capture: bool) -> jlong {
    let block = m.mixer().out.len();
    let live = Box::new(Live {
        mixer: m as *const GelMixer,
        pending: Mutex::new(Pending {
            left: Vec::with_capacity(block),
            at: 0,
            handed: 0,
            cmds: Vec::with_capacity(crate::sound::QUEUE),
            capture: if capture {
                vec![0.0; SR as usize * 2 * CAPTURE_S]
            } else {
                Vec::new()
            },
            cap_at: 0,
            cap_full: false,
        }),
        busy: AtomicBool::new(false),
        dead: AtomicBool::new(false),
        onset_frame: AtomicI64::new(-1),
        onset_struck_ns: AtomicI64::new(0),
        cost_ns: AtomicU64::new(0),
    });
    // From the first callback on, the app's calls queue for it.
    m.stream(true);
    let h = open(live);
    if h == 0 {
        m.stream(false);
    }
    h
}

#[cfg(target_os = "android")]
fn open(live: Box<Live>) -> jlong {
    use sys::*;
    // SAFETY: AAudio's builder and stream calls, each on the pointer it gave; the builder is
    // deleted on every path, the stream closed on every path that doesn't keep it.
    unsafe {
        let mut b = std::ptr::null_mut();
        if AAudio_createStreamBuilder(&mut b) != OK {
            return 0;
        }
        AAudioStreamBuilder_setFormat(b, FORMAT_PCM_FLOAT);
        AAudioStreamBuilder_setChannelCount(b, 2);
        AAudioStreamBuilder_setSampleRate(b, SR as i32);
        AAudioStreamBuilder_setSharingMode(b, SHARING_EXCLUSIVE);
        AAudioStreamBuilder_setPerformanceMode(b, PERFORMANCE_LOW_LATENCY);
        AAudioStreamBuilder_setUsage(b, USAGE_ASSISTANCE_SONIFICATION);
        AAudioStreamBuilder_setContentType(b, CONTENT_SONIFICATION);
        let user = &*live as *const Live as *mut c_void;
        AAudioStreamBuilder_setDataCallback(b, on_data, user);
        AAudioStreamBuilder_setErrorCallback(b, on_error, user);
        let mut s = std::ptr::null_mut();
        let r = AAudioStreamBuilder_openStream(b, &mut s);
        AAudioStreamBuilder_delete(b);
        if r != OK || s.is_null() {
            return 0;
        }
        let right = AAudioStream_getFormat(s) == FORMAT_PCM_FLOAT
            && AAudioStream_getChannelCount(s) == 2
            && AAudioStream_getSampleRate(s) == SR as i32;
        if !right {
            AAudioStream_close(s);
            return 0;
        }
        let burst = AAudioStream_getFramesPerBurst(s).max(1) as usize;
        let block = (*(live.mixer)).mixer().block;
        AAudioStream_setBufferSizeInFrames(s, buffer_frames(block, burst) as i32);
        if AAudioStream_requestStart(s) != OK {
            AAudioStream_close(s);
            return 0;
        }
        crate::io::new(GelOut { stream: s, live })
    }
}

/// The stream's buffer, frames, for a mixer of `block` frames and the phone's `burst`: a whole
/// number of bursts that holds one block besides [`BURSTS`] bursts. A callback that finds nothing
/// left mixes a whole block before it can hand out its burst, and a buffer of only two bursts runs
/// dry while it does (a crackle on every busy moment, when the phone's burst is under a block).
fn buffer_frames(block: usize, burst: usize) -> usize {
    let burst = burst.max(1);
    (block + BURSTS * burst).div_ceil(burst) * burst
}

#[cfg(not(target_os = "android"))]
fn open(_live: Box<Live>) -> jlong {
    0
}

/// Stops and closes the stream (waiting for a callback that is mixing), hands the mixer back to
/// the app's calls, then frees it.
pub extern "system" fn out_free(_env: JNIEnv, _c: JClass, h: jlong) {
    close(h)
}

/// Stops and closes stream `h`; what was queued for it is done on the mixer.
pub(crate) fn close(h: jlong) {
    if let Some(o) = shared::<GelOut>(h) {
        #[cfg(target_os = "android")]
        // SAFETY: the stream this object opened, closed once here.
        unsafe {
            sys::AAudioStream_requestStop(o.stream);
            sys::AAudioStream_close(o.stream);
        }
        // SAFETY: as in `Live::mixer`.
        unsafe { &*o.live.mixer }.stream(false);
    }
    free::<GelOut>(h)
}

/// Whether anything sounded in the last block, and whether the stream died: bit 0 busy, bit 1 dead.
pub extern "system" fn out_state(_env: JNIEnv, _c: JClass, h: jlong) -> jint {
    state(h)
}

/// 1 while anything sounds, plus 2 once the stream died.
pub(crate) fn state(h: jlong) -> jint {
    let Some(o) = shared::<GelOut>(h) else {
        return 2;
    };
    o.live.busy.load(Ordering::Relaxed) as jint | (o.live.dead.load(Ordering::Acquire) as jint) << 1
}

/// How late the last struck note reached (or will reach) the speaker, ms: from its strike to when
/// the stream presents the frame it starts at. Negative when nothing was struck yet or the stream
/// can't tell the time.
pub extern "system" fn out_latency(_env: JNIEnv, _c: JClass, h: jlong) -> jfloat {
    latency(h)
}

/// From the last struck note to the speaker playing it, ms; -1 not known.
pub(crate) fn latency(h: jlong) -> jfloat {
    let Some(o) = shared::<GelOut>(h) else {
        return -1.0;
    };
    let frame = o.live.onset_frame.load(Ordering::Acquire);
    if frame < 0 {
        return -1.0;
    }
    let Some((pos, at)) = o.timestamp() else {
        return -1.0;
    };
    let shown = at + (frame - pos) * 1_000_000_000 / SR;
    (shown - o.live.onset_struck_ns.load(Ordering::Relaxed)) as f32 / 1e6
}

/// The stream as it was opened, for the debug box: performance mode, sharing mode, burst, buffer
/// and its capacity (frames), times it ran dry, and the last block's mixing cost (µs).
pub extern "system" fn out_info(_env: JNIEnv, _c: JClass, h: jlong, kind: jint) -> jint {
    info(h, kind)
}

/// The stream's `kind` of fact (`GelOut.PERFORMANCE_MODE` ..); -1 none.
pub(crate) fn info(h: jlong, kind: jint) -> jint {
    let Some(o) = shared::<GelOut>(h) else {
        return -1;
    };
    if kind == 6 {
        return (o.live.cost_ns.load(Ordering::Relaxed) / 1000) as jint;
    }
    o.info(kind)
}

/// The last seconds the stream played, stereo interleaved, oldest first; empty when it wasn't
/// asked to keep them.
pub extern "system" fn out_capture<'a>(env: JNIEnv<'a>, _c: JClass, h: jlong) -> jfloatArray {
    let Some(v) = captured(h) else {
        return std::ptr::null_mut();
    };
    let Ok(a) = env.new_float_array(v.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&a, 0, &v).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

/// What stream `h` kept of what it played, oldest first, stereo interleaved.
pub(crate) fn captured(h: jlong) -> Option<Vec<f32>> {
    let o = shared::<GelOut>(h)?;
    let p = o.live.pending.lock().unwrap_or_else(|e| e.into_inner());
    Some(if p.cap_full {
        [&p.capture[p.cap_at..], &p.capture[..p.cap_at]].concat()
    } else {
        p.capture[..p.cap_at].to_vec()
    })
}

impl GelOut {
    #[cfg(target_os = "android")]
    fn timestamp(&self) -> Option<(i64, i64)> {
        let (mut pos, mut at) = (0i64, 0i64);
        // SAFETY: this object's open stream.
        let r = unsafe {
            sys::AAudioStream_getTimestamp(self.stream, sys::CLOCK_MONOTONIC, &mut pos, &mut at)
        };
        (r == sys::OK).then_some((pos, at))
    }

    #[cfg(not(target_os = "android"))]
    fn timestamp(&self) -> Option<(i64, i64)> {
        None
    }

    #[cfg(target_os = "android")]
    fn info(&self, kind: jint) -> jint {
        let s = self.stream;
        // SAFETY: this object's open stream.
        unsafe {
            match kind {
                0 => sys::AAudioStream_getPerformanceMode(s),
                1 => sys::AAudioStream_getSharingMode(s),
                2 => sys::AAudioStream_getFramesPerBurst(s),
                3 => sys::AAudioStream_getBufferSizeInFrames(s),
                4 => sys::AAudioStream_getBufferCapacityInFrames(s),
                5 => sys::AAudioStream_getXRunCount(s),
                _ => -1,
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    fn info(&self, _kind: jint) -> jint {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::sound::Patch;

    const BLOCK: usize = 192;

    /// A stream's shared part playing `mixer`, as `out_open` makes it.
    fn live(mixer: &GelMixer) -> Live {
        mixer.stream(true);
        Live {
            mixer: mixer as *const GelMixer,
            pending: Mutex::new(Pending {
                left: Vec::new(),
                at: 0,
                handed: 0,
                cmds: Vec::new(),
                capture: vec![0.0; BLOCK * 8],
                cap_at: 0,
                cap_full: false,
            }),
            busy: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            onset_frame: AtomicI64::new(-1),
            onset_struck_ns: AtomicI64::new(0),
            cost_ns: AtomicU64::new(0),
        }
    }

    /// Strikes a note as the app does; when, ns.
    fn strike(g: &GelMixer) -> i64 {
        let p = Patch {
            hz: 880.0,
            level: 0.3,
            release_ms: 80.0,
            ..Patch::default()
        };
        let at = now_ns();
        g.send(Cmd::Start(p, at));
        at
    }

    /// The stream hands out exactly the mixer's blocks, in the phone's own burst sizes.
    #[test]
    fn bursts_play_the_mixers_blocks_in_order() {
        let (played, reference) = (GelMixer::new(BLOCK), GelMixer::new(BLOCK));
        let l = live(&played);
        strike(&played);
        strike(&reference);
        let mut got = Vec::new();
        for n in [96, 96, 37, 250, 1, 288] {
            let mut out = vec![0.0; n * 2];
            l.fill(&mut out);
            got.extend_from_slice(&out);
        }
        let mut want = Vec::new();
        while want.len() < got.len() {
            let mut m = reference.mixer();
            m.render(FILTER_K);
            want.extend_from_slice(&m.out);
        }
        assert!(got.iter().any(|&v| v != 0.0), "the note sounds");
        assert_eq!(got, want[..got.len()]);
    }

    /// The buffer always holds a whole block besides two bursts, in whole bursts, whatever the
    /// phone's burst: with only two small bursts it ran dry while a block was mixed, and crackled.
    #[test]
    fn the_buffer_holds_a_block_besides_two_bursts() {
        for burst in [1, 32, 48, 96, 128, 144, 192, 240, 256, 480] {
            let b = buffer_frames(BLOCK, burst);
            assert!(b >= BLOCK + 2 * burst, "burst {burst}: {b}");
            assert_eq!(b % burst, 0, "burst {burst}: {b}");
            assert!(
                b < BLOCK + 3 * burst,
                "burst {burst}: no more than it needs, {b}"
            );
        }
        assert_eq!(buffer_frames(BLOCK, 48), 288);
    }

    /// A note struck between two bursts starts in the next block mixed: its frame is where that
    /// block starts, never later.
    #[test]
    fn a_struck_note_starts_at_the_next_block() {
        let g = GelMixer::new(BLOCK);
        let l = live(&g);
        let mut out = vec![0.0; 96 * 2];
        l.fill(&mut out);
        assert_eq!(
            l.onset_frame.load(Ordering::Acquire),
            -1,
            "nothing struck yet"
        );
        let at = strike(&g);
        l.fill(&mut out);
        assert_eq!(
            l.onset_frame.load(Ordering::Acquire),
            -1,
            "the block already mixed plays on"
        );
        l.fill(&mut out);
        assert_eq!(l.onset_frame.load(Ordering::Acquire), BLOCK as i64);
        assert_eq!(l.onset_struck_ns.load(Ordering::Relaxed), at);
    }

    /// The callback never waits for the app: while the app is queueing a call it mixes on, and
    /// the call plays in the next block. (It used to share the mixer's lock with every call, and
    /// ran late, crackling, whenever the app's thread was held up holding it.)
    #[test]
    fn the_callback_never_waits_for_the_app() {
        let g = GelMixer::new(BLOCK);
        let l = live(&g);
        let mut out = vec![0.0; BLOCK * 2];
        strike(&g);
        let held = g.hold_queue();
        l.fill(&mut out);
        assert!(
            out.iter().all(|&v| v == 0.0),
            "the note waits for the next block"
        );
        drop(held);
        l.fill(&mut out);
        assert!(out.iter().any(|&v| v != 0.0), "and plays in it");
    }

    /// Calls left queued when the stream stops are done then, in order.
    #[test]
    fn calls_left_when_the_stream_stops_are_done() {
        let g = GelMixer::new(BLOCK);
        let _l = live(&g);
        strike(&g);
        g.stream(false);
        assert!(g.mixer().render(FILTER_K), "the note sounds");
    }
}
