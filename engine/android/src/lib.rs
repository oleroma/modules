//! JNI bridge for Android apps: `oleroma.engine.*` (java/) over the engine crate.
//!
//! **Fast calls.** Every call an app makes per frame is a static native with only numbers in and out,
//! so ART can run it as `@CriticalNative` (no JNIEnv, no class, no thread-state change: a plain C
//! call, a few tens of ns). Each Java class keeps two copies of its natives:
//! - `C`, marked `@CriticalNative`, bound here to functions without the JNI env and class arguments;
//! - `J`, plain natives, bound to the same functions with them, for any VM that doesn't honour the mark
//!   (a desktop JVM in the host tests, or an app build that dropped the annotation).
//!
//! `JNI_OnLoad` registers both (RegisterNatives, so no symbol lookups by name), and
//! `oleroma.engine.Engine.fastCalls()` asks `Calls.C.nProbe(x)` once which copy works: on a VM
//! that honours the mark it returns `x`, otherwise its first argument is really the JNI env, which
//! isn't `x`. Every call then goes through the copy that works.
//!
//! **State without calls.** One native object per Java object, held as a handle (a boxed pointer in a
//! `long`). Each object shares a direct buffer with its Java object: what Java passes that isn't a
//! single number goes in at the front (`push`'s six speeds), and after every call that changes it, the
//! object writes its whole drawn state behind that, so Java reads every value with no JNI call.
//! Nothing here allocates per call, and no Java objects are made. A null or zero handle is ignored,
//! never dereferenced.

use engine::body::GelBody;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{
    jboolean, jclass, jfloat, jint, jlong, JNIEnv as RawEnv, JavaVM as RawVm, JNI_ERR,
    JNI_VERSION_1_6,
};
use jni::{JNIEnv, JavaVM, NativeMethod};
use std::ffi::c_void;

/// A native to bind: name, JNI signature, function.
type Native = (&'static str, &'static str, *mut c_void);

// ---- The gel body ---------------------------------------------------------------------------

/// Floats Java writes before a call (`push`'s speeds), at the front of the shared buffer.
const BODY_IN: usize = GelBody::RIMS + 1;
/// What the Java side reads, in this order, after [BODY_IN] (`oleroma.engine.GelBody`'s constants match).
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
const BODY_STATE: usize = 25;

struct Body {
    body: GelBody,
    /// The shared buffer: [BODY_IN] floats in, then [BODY_STATE] out. Null until bound.
    io: *mut f32,
}

impl Body {
    fn publish(&mut self) {
        if self.io.is_null() {
            return;
        }
        let b = &self.body;
        // SAFETY: `io` points at a direct buffer of at least BODY_IN + BODY_STATE floats that the
        // Java object holds for as long as this handle lives (set by `bind`, checked for size there).
        let s = unsafe { std::slice::from_raw_parts_mut(self.io.add(BODY_IN), BODY_STATE) };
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

    fn input(&self) -> Option<&[f32]> {
        // SAFETY: as in `publish`.
        (!self.io.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.io, BODY_IN) })
    }
}

/// The object behind a handle. `T` must be the type the handle was made for: each Java class only
/// ever passes its own handles.
fn obj<'a, T>(h: jlong) -> Option<&'a mut T> {
    // SAFETY: a non-zero handle is one this bridge returned for a `T` and hasn't freed (the Java
    // class zeroes its handle on free and never passes a freed one).
    unsafe { (h as *mut T).as_mut() }
}

fn new<T>(t: T) -> jlong {
    Box::into_raw(Box::new(t)) as jlong
}

fn free<T>(h: jlong) {
    if h != 0 {
        // SAFETY: as in `obj`; freed once.
        drop(unsafe { Box::from_raw(h as *mut T) });
    }
}

/// The address of a direct buffer of at least `floats` floats, aligned for them.
fn direct(env: &JNIEnv, buf: &JByteBuffer, floats: usize) -> Option<*mut f32> {
    let ptr = env.get_direct_buffer_address(buf).ok()?;
    let cap = env.get_direct_buffer_capacity(buf).ok()?;
    (cap >= floats * 4 && (ptr as usize).is_multiple_of(4)).then_some(ptr as *mut f32)
}

fn with_body(h: jlong, f: impl FnOnce(&mut GelBody)) {
    if let Some(b) = obj::<Body>(h) {
        f(&mut b.body);
        b.publish();
    }
}

/// The calls that take and give only numbers, each defined once and bound twice: `crit` without
/// the JNI env and class (for `@CriticalNative`), `plain` with them. `$sig` is the JNI signature.
macro_rules! fast_calls {
    ($( $class:literal { $( fn $name:ident ( $($a:ident : $t:ty),* ) $(-> $r:ty)? , $sig:literal => $body:block )* } )*) => {
        mod crit {
            #![allow(clippy::too_many_arguments, non_snake_case)]
            use super::*;
            $( $( pub extern "C" fn $name($($a: $t),*) $(-> $r)? $body )* )*
        }
        mod plain {
            #![allow(clippy::too_many_arguments, non_snake_case)]
            use super::*;
            $( $( pub extern "system" fn $name(_env: *mut RawEnv, _class: jclass, $($a: $t),*) $(-> $r)? $body )* )*
        }
        /// (Java class with `C` and `J`, [(name, signature, critical fn, plain fn)]).
        #[allow(clippy::type_complexity)]
        fn fast_table() -> Vec<(&'static str, Vec<(&'static str, &'static str, *mut c_void, *mut c_void)>)> {
            vec![$( ($class, vec![$( (stringify!($name), $sig, crit::$name as *mut c_void, plain::$name as *mut c_void) ),*]) ),*]
        }
    };
}

fast_calls! {
    "oleroma/engine/Calls" {
        // Returns its argument when called as a critical native (see the top of this file).
        fn nProbe(x: jlong) -> jlong, "(J)J" => { x }
    }
    "oleroma/engine/GelBody" {
        fn nConfigure(h: jlong, hz: jfloat, settle_ms: jfloat), "(JFF)V" => {
            with_body(h, |b| b.configure(hz, settle_ms))
        }
        fn nRimSprings(h: jlong, tension: jfloat, mode_damp: jfloat, skin: jfloat), "(JFFF)V" => {
            with_body(h, |b| b.rim_springs(tension, mode_damp, skin))
        }
        fn nKick(h: jlong, way: jfloat, gain: jfloat, carry: jfloat, top: jfloat, lobes: jint, breathes: jboolean), "(JFFFFIZ)V" => {
            with_body(h, |b| b.kick(way, gain, carry, top, lobes, breathes != 0))
        }
        // The speeds are the buffer's first BODY_IN floats, written by Java just before.
        fn nPush(h: jlong), "(J)V" => {
            if let Some(b) = obj::<Body>(h) {
                let Some(input) = b.input() else { return };
                let mut d = [0f32; BODY_IN];
                d.copy_from_slice(input);
                b.body.push(&d);
                b.publish();
            }
        }
        fn nTug(h: jlong, dv: jfloat), "(JF)V" => { with_body(h, |b| b.tug(dv)) }
        fn nReset(h: jlong), "(J)V" => { with_body(h, |b| b.reset()) }
        fn nAdvanceTo(h: jlong, now: jlong), "(JJ)V" => { with_body(h, |b| b.advance_to(now)) }
        // A frame's three calls in one: configure, rimSprings, advanceTo.
        fn nStep(h: jlong, now: jlong, hz: jfloat, settle_ms: jfloat, tension: jfloat, mode_damp: jfloat, skin: jfloat), "(JJFFFFF)V" => {
            with_body(h, |b| {
                b.configure(hz, settle_ms);
                b.rim_springs(tension, mode_damp, skin);
                b.advance_to(now);
            })
        }
        fn nAfterKick(x: jfloat, v: jfloat, wd: jfloat, kick: jfloat, top: jfloat) -> jfloat, "(FFFFF)F" => {
            GelBody::after_kick(x, v, wd, kick, top)
        }
        fn nLimit(x: jfloat, knee: jfloat, top: jfloat) -> jfloat, "(FFF)F" => { GelBody::limit(x, knee, top) }
    }
}

// ---- Calls that need the JNI env (made and freed once per object; bound only in `J`) ---------

extern "system" fn body_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Body {
        body: GelBody::new(),
        io: std::ptr::null_mut(),
    })
}

extern "system" fn body_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Body>(h)
}

/// Binds the Java object's direct buffer. Whether it was big enough.
extern "system" fn body_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(b) = obj::<Body>(h) else { return 0 };
    let Some(io) = direct(&env, &buf, BODY_IN + BODY_STATE) else {
        return 0;
    };
    b.io = io;
    b.publish();
    1
}

fn slow_table() -> Vec<(&'static str, Vec<Native>)> {
    vec![(
        "oleroma/engine/GelBody",
        vec![
            ("nNew", "()J", body_new as *mut c_void),
            ("nFree", "(J)V", body_free as *mut c_void),
            (
                "nBind",
                "(JLjava/nio/ByteBuffer;)Z",
                body_bind as *mut c_void,
            ),
        ],
    )]
}

fn register(env: &mut JNIEnv) -> jni::errors::Result<()> {
    let method = |name: &str, sig: &str, f: *mut c_void| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr: f,
    };
    for (class, calls) in fast_table() {
        let crit: Vec<_> = calls.iter().map(|&(n, s, c, _)| method(n, s, c)).collect();
        let plain: Vec<_> = calls.iter().map(|&(n, s, _, p)| method(n, s, p)).collect();
        env.register_native_methods(format!("{class}$C"), &crit)?;
        env.register_native_methods(format!("{class}$J"), &plain)?;
    }
    for (class, calls) in slow_table() {
        let calls: Vec<_> = calls.iter().map(|&(n, s, f)| method(n, s, f)).collect();
        env.register_native_methods(format!("{class}$J"), &calls)?;
    }
    Ok(())
}

/// Binds every native when the library loads. If any can't be bound, the load fails, and
/// `Engine.available()` says false (the app keeps its own code).
///
/// # Safety
/// Only the VM calls this, with its own pointer.
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut RawVm, _reserved: *mut c_void) -> jint {
    // SAFETY: the VM calls this with its own valid pointer.
    let Ok(vm) = (unsafe { JavaVM::from_raw(vm) }) else {
        return JNI_ERR;
    };
    let Ok(mut env) = vm.get_env() else {
        return JNI_ERR;
    };
    match register(&mut env) {
        Ok(()) => JNI_VERSION_1_6,
        Err(_) => {
            let _ = env.exception_clear();
            JNI_ERR
        }
    }
}
