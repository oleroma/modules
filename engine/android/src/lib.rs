//! JNI bridge for Android apps: `oleroma.engine.*` (java/) over the engine crate.
//!
//! One native object per Java object, held as a handle (a boxed pointer in a `long`). Each call that
//! changes the object writes its whole drawn state into a direct buffer the Java side owns, so Java
//! reads every value with no further JNI call. Nothing here allocates per call, and no Java objects
//! are made. A null or zero handle is ignored, never dereferenced.

use engine::body::GelBody;
use jni::objects::{JByteBuffer, JClass, JFloatArray};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;

/// What the Java side reads, in this order (`oleroma.engine.GelBody`'s constants match).
const SWING: usize = 0;
const SWING_VEL: usize = 1;
const FLAT: usize = 2;
const FLAT_VEL: usize = 3;
const RIM: usize = 4; // 5 values
const RIM_VEL: usize = 9; // 5 values
const AWAKE: usize = 14;
const ENERGY: usize = 15;
const LEVEL: usize = 16;
const RIM_HZ: usize = 17;
const HZ: usize = 18;
const SETTLE_MS: usize = 19;
const KICKS: usize = 20;
const WAY: usize = 21;
const GAIN: usize = 22;
const SWING_QUAD: usize = 23;
const FLAT_QUAD: usize = 24;
const STATE: usize = 25;

struct Body {
    body: GelBody,
    out: *mut f32,
}

impl Body {
    fn publish(&self) {
        if self.out.is_null() {
            return;
        }
        let b = &self.body;
        // SAFETY: `out` points at a direct buffer of at least STATE floats that the Java object
        // holds for as long as this handle lives (set by `bind`, checked for size there).
        let s = unsafe { std::slice::from_raw_parts_mut(self.out, STATE) };
        s[SWING] = b.swing();
        s[SWING_VEL] = b.swing_vel();
        s[FLAT] = b.flat();
        s[FLAT_VEL] = b.flat_vel();
        s[RIM..RIM + GelBody::RIMS].copy_from_slice(&b.rim);
        s[RIM_VEL..RIM_VEL + GelBody::RIMS].copy_from_slice(&b.rim_vel);
        s[AWAKE] = if b.awake() { 1.0 } else { 0.0 };
        s[ENERGY] = b.energy();
        s[LEVEL] = b.level();
        s[RIM_HZ] = b.rim_hz();
        s[HZ] = b.hz();
        s[SETTLE_MS] = b.settle_ms();
        s[KICKS] = b.kicks() as f32;
        s[WAY] = b.way();
        s[GAIN] = b.gain();
        s[SWING_QUAD] = b.swing_quad();
        s[FLAT_QUAD] = b.flat_quad();
    }
}

fn body<'a>(h: jlong) -> Option<&'a mut Body> {
    // SAFETY: a non-zero handle is one `nNew` returned and `nFree` has not freed (the Java class
    // zeroes its handle on free and never passes a freed one).
    unsafe { (h as *mut Body).as_mut() }
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nNew(_env: JNIEnv, _c: JClass) -> jlong {
    Box::into_raw(Box::new(Body { body: GelBody::new(), out: std::ptr::null_mut() })) as jlong
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nFree(_env: JNIEnv, _c: JClass, h: jlong) {
    if h != 0 {
        // SAFETY: as in `body`; freed once.
        drop(unsafe { Box::from_raw(h as *mut Body) });
    }
}

/// Binds the Java object's direct buffer as where the state goes. Whether it was big enough.
#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nBind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(b) = body(h) else { return 0 };
    let (Ok(ptr), Ok(cap)) = (env.get_direct_buffer_address(&buf), env.get_direct_buffer_capacity(&buf)) else {
        return 0;
    };
    if cap < STATE * 4 || (ptr as usize) % 4 != 0 {
        return 0;
    }
    b.out = ptr as *mut f32;
    b.publish();
    1
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nConfigure(_env: JNIEnv, _c: JClass, h: jlong, hz: jfloat, settle_ms: jfloat) {
    if let Some(b) = body(h) {
        b.body.configure(hz, settle_ms);
        b.publish();
    }
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nRimSprings(_env: JNIEnv, _c: JClass, h: jlong, tension: jfloat, mode_damp: jfloat, skin: jfloat) {
    if let Some(b) = body(h) {
        b.body.rim_springs(tension, mode_damp, skin);
        b.publish();
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_oleroma_engine_GelBody_nKick(
    _env: JNIEnv,
    _c: JClass,
    h: jlong,
    way: jfloat,
    gain: jfloat,
    carry: jfloat,
    top: jfloat,
    lobes: jint,
    breathes: jboolean,
) {
    if let Some(b) = body(h) {
        b.body.kick(way, gain, carry, top, lobes, breathes != 0);
        b.publish();
    }
}

/// `dv`: the rim shapes' changes of speed, then flat's ([`GelBody::RIMS`] + 1 values).
#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nPush(env: JNIEnv, _c: JClass, h: jlong, dv: JFloatArray) {
    let Some(b) = body(h) else { return };
    let mut d = [0f32; GelBody::RIMS + 1];
    if env.get_float_array_region(&dv, 0, &mut d).is_err() {
        return;
    }
    b.body.push(&d);
    b.publish();
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nTug(_env: JNIEnv, _c: JClass, h: jlong, dv: jfloat) {
    if let Some(b) = body(h) {
        b.body.tug(dv);
        b.publish();
    }
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nReset(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(b) = body(h) {
        b.body.reset();
        b.publish();
    }
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nAdvanceTo(_env: JNIEnv, _c: JClass, h: jlong, now: jlong) {
    if let Some(b) = body(h) {
        b.body.advance_to(now);
        b.publish();
    }
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nAfterKick(_env: JNIEnv, _c: JClass, x: jfloat, v: jfloat, wd: jfloat, kick: jfloat, top: jfloat) -> jfloat {
    GelBody::after_kick(x, v, wd, kick, top)
}

#[no_mangle]
pub extern "system" fn Java_oleroma_engine_GelBody_nLimit(_env: JNIEnv, _c: JClass, x: jfloat, knee: jfloat, top: jfloat) -> jfloat {
    GelBody::limit(x, knee, top)
}
