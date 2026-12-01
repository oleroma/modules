//! `oleroma.engine.GelBank`: the sound bank v2 mixer ([`BankMixer`]). Its buffer holds [`IN`]
//! slots Java writes before a call (a click note's patch as `GelMixer` writes it, the engine's
//! signals, or the gel body's ten mode numbers), then the last mixed block, stereo interleaved.
//! Banks go in as JSON text (v2, or v1 carried over).

use crate::io::{free, new, obj};
use engine::bank::json::Json;
use engine::bank::mixer::BankMixer;
use engine::bank::{carry, Bank};
use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

/// The slots before the block, as `GelMixer`'s.
pub const IN: usize = crate::sound::IN;

pub struct GelBank {
    m: BankMixer,
    ptr: *mut f32,
}

impl GelBank {
    fn input(&self) -> Option<&[f32]> {
        // SAFETY: `ptr` points at a direct buffer of at least IN + 2 * block floats that the Java
        // object holds for as long as this handle lives (checked by `bank_bind`).
        (!self.ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.ptr, IN) })
    }
}

pub fn with(h: jlong, f: impl FnOnce(&mut BankMixer)) {
    if let Some(t) = obj::<GelBank>(h) {
        f(&mut t.m)
    }
}

/// The click note in the buffer on menu moment `kind`; its voice, or -1 when the bank's click is off.
pub fn bank_click(h: jlong, kind: jint) -> jint {
    let Some(t) = obj::<GelBank>(h) else {
        return -1;
    };
    let Some(i) = t.input() else { return -1 };
    let mut p = crate::sound::patch_of(i);
    t.m.click(&mut p, kind).map_or(-1, |v| v as jint)
}

pub fn bank_follow(h: jlong, age_s: jfloat) {
    let Some(t) = obj::<GelBank>(h) else { return };
    let Some(i) = t.input() else { return };
    let mut s = [0f32; engine::feedback::signal::N];
    s.copy_from_slice(&i[..engine::feedback::signal::N]);
    t.m.follow(&s, age_s);
}

pub fn bank_modes(h: jlong) {
    let Some(t) = obj::<GelBank>(h) else { return };
    let Some(i) = t.input() else { return };
    let mut m = [0f32; 10];
    m.copy_from_slice(&i[..10]);
    t.m.modes(&m);
}

/// The modes of the gel body behind `GelBody` handle `body`, read straight from it.
pub fn bank_body_modes(h: jlong, body: jlong) {
    let Some(t) = obj::<GelBank>(h) else { return };
    let Some(b) = obj::<crate::body::Body>(body) else {
        return;
    };
    t.m.modes(&b.body().modes());
}

pub fn bank_render(h: jlong, filter_k: jfloat) -> jboolean {
    let Some(t) = obj::<GelBank>(h) else { return 0 };
    if t.ptr.is_null() {
        return 0;
    }
    let any = t.m.render(filter_k);
    // SAFETY: as in `input`.
    let out = unsafe { std::slice::from_raw_parts_mut(t.ptr.add(IN), t.m.out.len()) };
    out.copy_from_slice(&t.m.out);
    any as jboolean
}

pub extern "system" fn bank_new(_env: JNIEnv, _c: JClass, block: jint) -> jlong {
    let block = block.clamp(1, engine::sound::MAX_BLOCK as i32) as usize;
    new(GelBank {
        m: BankMixer::new(block),
        ptr: std::ptr::null_mut(),
    })
}

pub extern "system" fn bank_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelBank>(h)
}

pub extern "system" fn bank_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelBank>(h) else { return 0 };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < (IN + t.m.out.len()) * 4 || !(ptr as usize).is_multiple_of(4) {
        return 0;
    }
    t.ptr = ptr as *mut f32;
    1
}

fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(Into::into)
}

/// A new bank as saved (v2, or v1 carried over); false, and the old bank kept, when it can't be read.
pub extern "system" fn bank_set(mut env: JNIEnv, _c: JClass, h: jlong, json: JString) -> jboolean {
    let Some(t) = obj::<GelBank>(h) else { return 0 };
    let Some(s) = text(&mut env, &json) else {
        return 0;
    };
    t.m.set_bank_json(&s) as jboolean
}

/// A v1 bank as saved, carried over to v2 JSON, the click on pick, open and run as the flags say;
/// null when it can't be read.
pub extern "system" fn bank_carry<'a>(
    mut env: JNIEnv<'a>,
    _c: JClass,
    v1: JString,
    pick: jboolean,
    open: jboolean,
    run: jboolean,
) -> jstring {
    let out = text(&mut env, &v1)
        .and_then(|s| Json::parse(&s))
        .map(|j| carry::from_v1(&j, [pick != 0, open != 0, run != 0]).to_json());
    match out.and_then(|s| env.new_string(s).ok()) {
        Some(s) => s.into_raw(),
        None => std::ptr::null_mut(),
    }
}

/// A bank as saved (v2, or v1 carried over), written back as v2 JSON; null when it can't be read.
pub extern "system" fn bank_normal<'a>(mut env: JNIEnv<'a>, _c: JClass, json: JString) -> jstring {
    let out = text(&mut env, &json)
        .and_then(|s| Bank::from_json(&s))
        .map(|b| b.to_json());
    match out.and_then(|s| env.new_string(s).ok()) {
        Some(s) => s.into_raw(),
        None => std::ptr::null_mut(),
    }
}

/// The default bank as v2 JSON.
pub extern "system" fn bank_presets<'a>(env: JNIEnv<'a>, _c: JClass) -> jstring {
    match env.new_string(Bank::presets().to_json()) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
