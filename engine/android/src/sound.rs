//! `oleroma.engine.GelMixer`: the live synth's mixer (swipely's `SynthMixer`). The buffer holds
//! [`IN`] slots Java writes before a call (a struck note's [`Patch`], or a frame's signals), then the
//! last mixed block, stereo interleaved, which [`mixer_render`] writes. Slots that hold whole numbers
//! (a patch's instrument, ring, seed, wobble alone and source) are written as ints, bit for bit.

use crate::io::{free, new, obj, shared};
use engine::sound::{Effect, Patch, Sound, SoundBank, SynthMixer};
use jni::objects::{JByteBuffer, JClass, JFloatArray, JIntArray};
use jni::sys::{jboolean, jfloat, jfloatArray, jint, jlong};
use jni::JNIEnv;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

/// The slots before the block: a patch's 32 fields, or the engine's 20 signals.
pub const IN: usize = 32;

pub struct GelMixer {
    /// Locked by each call, and by the audio stream's callback ([`crate::out`]) as it mixes.
    m: Mutex<SynthMixer>,
    ptr: *mut f32,
    /// Notes struck so far, and when the last one was, ns on the monotonic clock: the stream
    /// measures from it how late a note reaches the speaker.
    pub(crate) strikes: AtomicU32,
    pub(crate) struck_ns: AtomicI64,
}

// SAFETY: `ptr` is only read and written by the Java thread that calls the mixer (the stream's
// callback never touches it); the mixer itself is behind its lock.
unsafe impl Sync for GelMixer {}

impl GelMixer {
    pub(crate) fn new(block: usize) -> Self {
        Self {
            m: Mutex::new(SynthMixer::new(block)),
            ptr: std::ptr::null_mut(),
            strikes: AtomicU32::new(0),
            struck_ns: AtomicI64::new(0),
        }
    }

    /// The mixer, waiting for the stream's callback if it is mixing (never longer than a block).
    pub(crate) fn mixer(&self) -> MutexGuard<'_, SynthMixer> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn input(&self) -> Option<&[f32]> {
        // SAFETY: `ptr` points at a direct buffer of at least IN + 2 * block floats that the Java
        // object holds for as long as this handle lives (checked by `mixer_bind`).
        (!self.ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.ptr, IN) })
    }
}

fn int(x: f32) -> i32 {
    x.to_bits() as i32
}

pub(crate) fn patch_of(i: &[f32]) -> Patch {
    Patch {
        instrument: int(i[0]),
        hz: i[1],
        level: i[2],
        pan: i[3],
        sharp: i[4],
        ring: int(i[5]),
        body: i[6],
        delay_ms: i[7],
        vary: i[8],
        seed: int(i[9]),
        attack_ms: i[10],
        hold: i[11],
        release_ms: i[12],
        glide_from_hz: i[13],
        glide_ms: i[14],
        wob_depth: i[15],
        wob_hz: i[16],
        wob_settle_ms: i[17],
        wob_overshoot: i[18],
        wob_squash: i[19],
        wob_ring_ms: i[20],
        wob_alone: int(i[21]) != 0,
        reverb: i[22],
        ring_k: i[23],
        body_k: i[24],
        source: int(i[25]),
        kick: i[26],
        size: i[27],
        place: i[28],
        viscosity: i[29],
        settle_ms: i[30],
        liquid_hold: i[31],
    }
}

pub fn mixer_start(h: jlong) {
    let Some(t) = shared::<GelMixer>(h) else {
        return;
    };
    let Some(i) = t.input() else { return };
    let mut p = patch_of(i);
    t.mixer().start(&mut p);
    t.struck_ns.store(crate::out::now_ns(), Ordering::Relaxed);
    t.strikes.fetch_add(1, Ordering::Release);
}

pub fn mixer_follow(h: jlong, age_s: jfloat) {
    let Some(t) = shared::<GelMixer>(h) else {
        return;
    };
    let Some(i) = t.input() else { return };
    let mut s = [0f32; engine::feedback::signal::N];
    s.copy_from_slice(&i[..engine::feedback::signal::N]);
    t.mixer().follow(&s, age_s);
}

pub fn mixer_settings(
    h: jlong,
    max_voices: jint,
    room: jfloat,
    stereo: jfloat,
    volume: jfloat,
    viscosity: jfloat,
    settle_ms: jfloat,
) {
    with(h, |m| {
        m.max_voices = max_voices;
        m.room = room;
        m.stereo = stereo;
        m.volume = volume;
        m.viscosity = viscosity;
        m.settle_ms = settle_ms;
    })
}

pub fn mixer_render(h: jlong, filter_k: jfloat) -> jboolean {
    let Some(t) = shared::<GelMixer>(h) else {
        return 0;
    };
    if t.ptr.is_null() {
        return 0;
    }
    let mut m = t.mixer();
    let any = m.render(filter_k);
    // SAFETY: as in `input`.
    let out = unsafe { std::slice::from_raw_parts_mut(t.ptr.add(IN), m.out.len()) };
    out.copy_from_slice(&m.out);
    any as jboolean
}

pub fn with(h: jlong, f: impl FnOnce(&mut SynthMixer)) {
    if let Some(t) = shared::<GelMixer>(h) {
        f(&mut t.mixer())
    }
}

pub extern "system" fn mixer_new(_env: JNIEnv, _c: JClass, block: jint) -> jlong {
    let block = (block.clamp(1, engine::sound::MAX_BLOCK as i32)) as usize;
    new(GelMixer::new(block))
}

pub extern "system" fn mixer_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelMixer>(h)
}

pub extern "system" fn mixer_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelMixer>(h) else {
        return 0;
    };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    let out = t.mixer().out.len();
    if cap < (IN + out) * 4 || !(ptr as usize).is_multiple_of(4) {
        return 0;
    }
    t.ptr = ptr as *mut f32;
    1
}

/// A new bank, from Java's numbers: the click's effects (a count, then six ints each: signal,
/// param, amount, curve, smooth, fade), then the sounds (a count, then each sound's 18 ints: on,
/// trigger, instrument, hz, sharp, ring, body, attack, release, glide, glideMs, level, reverb, vary,
/// pentatonic, chance, gap, gate; then its effects as the click's). False when they don't add up.
pub extern "system" fn mixer_bank(env: JNIEnv, _c: JClass, h: jlong, data: JIntArray) -> jboolean {
    let Some(t) = shared::<GelMixer>(h) else {
        return 0;
    };
    let Ok(n) = env.get_array_length(&data) else {
        return 0;
    };
    let mut d = vec![0i32; n as usize];
    if env.get_int_array_region(&data, 0, &mut d).is_err() {
        return 0;
    }
    match bank_of(&d) {
        Some(b) => {
            t.mixer().set_bank(b);
            1
        }
        None => 0,
    }
}

fn bank_of(d: &[i32]) -> Option<SoundBank> {
    let mut at = 0usize;
    let mut next = || -> Option<i32> {
        let x = *d.get(at)?;
        at += 1;
        Some(x)
    };
    fn effects(next: &mut dyn FnMut() -> Option<i32>) -> Option<Vec<Effect>> {
        let n = next()?;
        if !(0..=1024).contains(&n) {
            return None;
        }
        (0..n)
            .map(|_| {
                Some(Effect {
                    signal: next()?,
                    param: next()?,
                    amount_pct: next()?,
                    curve: next()?,
                    smooth: next()?,
                    fade_ms: next()?,
                })
            })
            .collect()
    }
    let click_effects = effects(&mut next)?;
    let n = next()?;
    if !(0..=1024).contains(&n) {
        return None;
    }
    let mut sounds = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let mut s = Sound {
            on: next()? != 0,
            trigger: next()?,
            instrument: next()?,
            hz: next()?,
            sharp_pct: next()?,
            ring_level: next()?,
            body_pct: next()?,
            attack_ms: next()?,
            release_ms: next()?,
            glide_pct: next()?,
            glide_ms: next()?,
            level_pct: next()?,
            reverb_pct: next()?,
            vary_pct: next()?,
            pentatonic: next()? != 0,
            chance_pct: next()?,
            gap_ms: next()?,
            gate_pct: next()?,
            effects: Vec::new(),
        };
        s.effects = effects(&mut next)?;
        sounds.push(s);
    }
    Some(SoundBank {
        click_effects,
        sounds,
    })
}

/// A note alone, rendered offline (swipely's `VoiceRender.renderOffline`): `patch` holds the 32
/// slots as `GelMixer`'s buffer does (whole numbers as their int bits), `ms` its length. Mono,
/// unnormalised; null when the patch is short.
pub extern "system" fn voice_render<'a>(
    env: JNIEnv<'a>,
    _c: JClass,
    patch: JFloatArray,
    ms: jfloat,
) -> jfloatArray {
    let Some(p) = patch_from(&env, &patch) else {
        return std::ptr::null_mut();
    };
    let o = engine::sound::offline::render(&p, ms);
    let Ok(n) = i32::try_from(o.len()) else {
        return std::ptr::null_mut();
    };
    let Ok(a) = env.new_float_array(n) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&a, 0, &o).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

/// How long the note sounds, ms (`VoiceRender.lengthMs`); -1 when the patch is short.
pub extern "system" fn voice_length(env: JNIEnv, _c: JClass, patch: JFloatArray) -> jfloat {
    patch_from(&env, &patch).map_or(-1.0, |p| engine::sound::offline::length_ms(&p))
}

fn patch_from(env: &JNIEnv, a: &JFloatArray) -> Option<Patch> {
    let mut i = [0f32; IN];
    if env.get_array_length(a).ok()? < IN as i32 {
        return None;
    }
    env.get_float_array_region(a, 0, &mut i).ok()?;
    Some(patch_of(&i))
}
