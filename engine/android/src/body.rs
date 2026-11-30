//! `oleroma.engine.GelBody`: the gel body, on its own or a trail's (a view onto it).

use crate::io::{free, new, obj, Io};
use engine::body::GelBody;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jlong};
use jni::JNIEnv;

/// Floats Java writes before a call (`push`'s speeds).
pub const IN: usize = GelBody::RIMS + 1;
/// What the Java side reads, in this order (`GelBody`'s constants match).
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
pub const OUT: usize = 25;

/// A Java `GelBody`: its own gel body, or a view onto one a trail owns (`own` empty).
pub struct Body {
    body: *mut GelBody,
    /// Holds the body `body` points at, when it is this object's own.
    _own: Option<Box<GelBody>>,
    pub io: Io<IN, OUT>,
}

impl Body {
    fn owned() -> Self {
        let mut own = Box::new(GelBody::new());
        Self {
            body: &mut *own,
            _own: Some(own),
            io: Io::default(),
        }
    }

    /// A view onto `body`, which must outlive it (the trail frees its view first).
    pub fn view(body: &mut GelBody) -> Self {
        Self {
            body,
            _own: None,
            io: Io::default(),
        }
    }

    pub fn body(&mut self) -> &mut GelBody {
        // SAFETY: `body` is `own`'s, or the owning trail's, which frees this view before itself.
        unsafe { &mut *self.body }
    }

    pub fn publish(&mut self) {
        // SAFETY: as in `body` (read only, while `io` is borrowed).
        let b = unsafe { &*self.body };
        let Some(s) = self.io.out() else { return };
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

pub fn with(h: jlong, f: impl FnOnce(&mut GelBody)) {
    if let Some(b) = obj::<Body>(h) {
        f(b.body());
        b.publish();
    }
}

pub fn push(h: jlong) {
    if let Some(b) = obj::<Body>(h) {
        let Some(d) = b.io.input() else { return };
        b.body().push(&d);
        b.publish();
    }
}

pub extern "system" fn n_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Body::owned())
}

/// Frees a body, or a view (never the trail's body itself).
pub extern "system" fn n_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Body>(h)
}

/// Binds the Java object's direct buffer. Whether it was big enough.
pub extern "system" fn n_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(b) = obj::<Body>(h) else { return 0 };
    if !b.io.bind(&env, &buf) {
        return 0;
    }
    b.publish();
    1
}
