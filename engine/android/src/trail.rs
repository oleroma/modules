//! `oleroma.engine.GelTrail`, `GelPhysics` and `GelTaps`: the goo accent's motion along
//! a row, its physics settings and its haptic taps.

use crate::body::Body;
use crate::io::{free, new, obj, Io};
use engine::physics::{GooPhysics, Settings};
use engine::taps::BounceTaps;
use engine::trail::GooTrail;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JIntArray, ReleaseMode};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;

/// Physics as 13 floats, in `GooPhysics`' field order (`GelPhysics`' too).
pub const PHYSICS: usize = 13;

pub fn physics_of(p: &[f32]) -> GooPhysics {
    GooPhysics {
        overshoot: p[0],
        squash: p[1],
        hz: p[2],
        settle_ms: p[3],
        throw_k: p[4],
        carry: p[5],
        build_top: p[6],
        tension: p[7],
        mode_damp: p[8],
        rim: p[9],
        breath: p[10],
        liquid_rim: p[11],
        skin_tension: p[12],
    }
}

fn physics_floats(p: &GooPhysics) -> [f32; PHYSICS] {
    [
        p.overshoot,
        p.squash,
        p.hz,
        p.settle_ms,
        p.throw_k,
        p.carry,
        p.build_top,
        p.tension,
        p.mode_damp,
        p.rim,
        p.breath,
        p.liquid_rim,
        p.skin_tension,
    ]
}

/// A physics value with every field 0 but those `set` sets: for the methods that read only a few.
pub fn physics_with(set: impl FnOnce(&mut GooPhysics)) -> GooPhysics {
    let mut p = physics_of(&[0.0; PHYSICS]);
    set(&mut p);
    p
}

/// A setting `Int?` as Java passes it: `Integer.MIN_VALUE` for null.
pub fn opt(v: jint) -> Option<i32> {
    (v != i32::MIN).then_some(v)
}

// ---- GelTrail ----

/// Java writes the physics (13), then a liquid push (6), before the calls that use them.
const IN: usize = PHYSICS + 6;
const HEAD: usize = 0;
const TAIL: usize = 1;
const SIZE: usize = 2;
const BOUNCE: usize = 3;
const SQUASH: usize = 4;
const RIM3X: usize = 5;
const RIM3Y: usize = 6;
const RIM4X: usize = 7;
const RIM4Y: usize = 8;
const RIMMED: usize = 9;
const RIM_SIZE: usize = 10;
const DIRECTION: usize = 11;
const HEAD_BEFORE: usize = 12;
const STEP_MS: usize = 13;
const FINGER_SPEED: usize = 14;
const OUT: usize = 15;

pub struct Trail {
    trail: GooTrail,
    physics: Option<GooPhysics>,
    io: Io<IN, OUT>,
    /// The Java `GelBody` viewing `trail.body`; freed with the trail, before it.
    view: *mut Body,
}

impl Drop for Trail {
    fn drop(&mut self) {
        free::<Body>(self.view as jlong);
    }
}

impl Trail {
    fn publish(&mut self) {
        let t = &self.trail;
        if let Some(s) = self.io.out() {
            s[HEAD] = t.head();
            s[TAIL] = t.tail();
            s[SIZE] = t.size();
            s[BOUNCE] = t.bounce();
            s[SQUASH] = t.squash();
            s[RIM3X] = t.rim3x();
            s[RIM3Y] = t.rim3y();
            s[RIM4X] = t.rim4x();
            s[RIM4Y] = t.rim4y();
            s[RIMMED] = if t.rimmed() { 1.0 } else { 0.0 };
            s[RIM_SIZE] = t.rim_size();
            s[DIRECTION] = t.direction();
            s[HEAD_BEFORE] = t.head_before();
            s[STEP_MS] = t.step_ms();
            s[FINGER_SPEED] = t.finger_speed();
        }
        // SAFETY: `view` is null or this trail's own view, alive until the trail drops.
        if let Some(v) = unsafe { self.view.as_mut() } {
            v.publish();
        }
    }
}

fn with_trail<R>(h: jlong, none: R, f: impl FnOnce(&mut Trail) -> R) -> R {
    match obj::<Trail>(h) {
        Some(t) => {
            let r = f(t);
            t.publish();
            r
        }
        None => none,
    }
}

/// Takes the physics Java wrote (`has` false: none) for the calls that follow.
pub fn trail_physics(h: jlong, has: jboolean) {
    if let Some(t) = obj::<Trail>(h) {
        t.physics = if has != 0 {
            t.io.input().map(|i| physics_of(&i[..PHYSICS]))
        } else {
            None
        };
    }
}

pub fn trail_step(h: jlong, to: jint, now: jlong, finger_items: f32, rim_lobes: jint) -> jboolean {
    with_trail(h, 0, |t| {
        t.trail
            .step(to, now, t.physics.as_ref(), finger_items, rim_lobes) as jboolean
    })
}

#[allow(clippy::too_many_arguments)]
pub fn trail_liquid_push(
    h: jlong,
    flow_along: f32,
    per_item: f32,
    has_push: jboolean,
    angle: f32,
    dt_s: f32,
    lobes: jint,
) {
    with_trail(h, (), |t| {
        let Some(p) = t.physics.as_ref() else { return };
        let Some(i) = t.io.input() else { return };
        let push: [f32; 6] = std::array::from_fn(|k| i[PHYSICS + k]);
        t.trail.liquid_push(
            p,
            flow_along,
            per_item,
            (has_push != 0).then_some(&push),
            angle,
            dt_s,
            lobes,
        );
    })
}

pub fn trail_cue(h: jlong, to: jint, now: jlong, taps: jlong) {
    let (Some(t), Some(taps)) = (obj::<Trail>(h), obj::<Taps>(taps)) else {
        return;
    };
    t.trail.cue(to, t.physics.as_ref(), now, &mut taps.taps);
}

pub fn trail_reset(h: jlong) {
    with_trail(h, (), |t| t.trail.reset())
}

pub fn trail_tail_r(h: jlong, r: f32) -> f32 {
    obj::<Trail>(h).map_or(0.0, |t| t.trail.tail_r(r))
}

pub extern "system" fn trail_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Trail {
        trail: GooTrail::new(),
        physics: None,
        io: Io::default(),
        view: std::ptr::null_mut(),
    })
}

pub extern "system" fn trail_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Trail>(h)
}

pub extern "system" fn trail_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<Trail>(h) else { return 0 };
    if !t.io.bind(&env, &buf) {
        return 0;
    }
    t.publish();
    1
}

/// The handle of a view onto the trail's gel body, for a Java `GelBody` (made once per trail).
pub extern "system" fn trail_body(_env: JNIEnv, _c: JClass, h: jlong) -> jlong {
    let Some(t) = obj::<Trail>(h) else { return 0 };
    if t.view.is_null() {
        t.view = new(Body::view(&mut t.trail.body)) as *mut Body;
    }
    t.view as jlong
}

// ---- GelPhysics ----

/// `GooPhysics.of` of the 14 settings (`Integer.MIN_VALUE`: null) into `out` (13 floats). Whether
/// it has any physics (false: null).
pub extern "system" fn physics_of_settings(
    env: JNIEnv,
    _c: JClass,
    settings: JIntArray,
    out: JFloatArray,
) -> jboolean {
    let mut s = [0i32; 14];
    if env.get_int_array_region(&settings, 0, &mut s).is_err() {
        return 0;
    }
    let Some(p) = GooPhysics::of(&settings_of(&s)) else {
        return 0;
    };
    (env.set_float_array_region(&out, 0, &physics_floats(&p))
        .is_ok()) as jboolean
}

/// The 14 settings as Java passes them (`Integer.MIN_VALUE`: null).
fn settings_of(s: &[i32; 14]) -> Settings {
    Settings {
        elasticity: opt(s[0]),
        softness: opt(s[1]),
        stiffness: opt(s[2]),
        damping: opt(s[3]),
        density: opt(s[4]),
        throw_pct: opt(s[5]),
        carry_pct: opt(s[6]),
        build_pct: opt(s[7]),
        tension_pct: opt(s[8]),
        viscosity_step: opt(s[9]),
        rim_pct: opt(s[10]),
        compress_pct: opt(s[11]),
        liquid_rim_pct: opt(s[12]),
        skin_pct: opt(s[13]),
    }
}

/// The gel body as the engine's settings `vals` (in their order) make it, the 14 settings (an
/// item's own, `Integer.MIN_VALUE`: the engine's) over them ([`engine::host::Host::physics`]),
/// into `out` (13 floats). Whether it has any physics (false: null, or not the engine's settings).
pub extern "system" fn physics_of_engine(
    mut env: JNIEnv,
    _c: JClass,
    vals: JFloatArray,
    settings: JIntArray,
    out: JFloatArray,
) -> jboolean {
    let mut s = [0i32; 14];
    if env.get_int_array_region(&settings, 0, &mut s).is_err() {
        return 0;
    }
    // The app's values read in place (no Host, nothing allocated per call).
    // SAFETY: `vals` is a live float[] for this call; nothing else touches it meanwhile.
    let Ok(v) = (unsafe { env.get_array_elements(&vals, ReleaseMode::NoCopyBack) }) else {
        return 0;
    };
    if v.len() != engine::host::settings::SETTINGS.len() {
        return 0;
    }
    let p = engine::host::gel::physics(&v, &settings_of(&s));
    drop(v);
    let Some(p) = p else {
        return 0;
    };
    (env.set_float_array_region(&out, 0, &physics_floats(&p))
        .is_ok()) as jboolean
}

// ---- GelTaps ----

/// Java's taps buffer: nothing in; `take`'s count, then ms and level of each.
const TAPS_OUT: usize = 1 + 2 * BounceTaps::MAX;

pub struct Taps {
    taps: BounceTaps,
    io: Io<0, TAPS_OUT>,
}

pub fn taps_take(h: jlong, now: jlong, follow: f32) -> jint {
    let Some(t) = obj::<Taps>(h) else { return 0 };
    let mut ms = [0f32; BounceTaps::MAX];
    let mut level = [0f32; BounceTaps::MAX];
    let n = t.taps.take(now, follow, &mut ms, &mut level);
    write_taps(&mut t.io, n, &ms, &level);
    n as jint
}

/// `plan` into the taps buffer of `h` (any GelTaps: the static calls use a scratch one).
#[allow(clippy::too_many_arguments)]
pub fn taps_plan(
    h: jlong,
    x: f32,
    v: f32,
    hz: f32,
    settle_ms: f32,
    follow: f32,
    snapped: jboolean,
) -> jint {
    let Some(t) = obj::<Taps>(h) else { return 0 };
    let mut ms = [0f32; BounceTaps::MAX];
    let mut level = [0f32; BounceTaps::MAX];
    let n = BounceTaps::plan(
        x,
        v,
        hz,
        settle_ms,
        follow,
        snapped != 0,
        &mut ms,
        &mut level,
    );
    write_taps(&mut t.io, n, &ms, &level);
    n as jint
}

fn write_taps(io: &mut Io<0, TAPS_OUT>, n: usize, ms: &[f32], level: &[f32]) {
    if let Some(s) = io.out() {
        s[0] = n as f32;
        for i in 0..BounceTaps::MAX {
            s[1 + 2 * i] = ms[i];
            s[2 + 2 * i] = level[i];
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn taps_cue(
    h: jlong,
    now: jlong,
    x: f32,
    v: f32,
    hz: f32,
    settle_ms: f32,
    kick: f32,
    carry: f32,
    top: f32,
) {
    if let Some(t) = obj::<Taps>(h) {
        t.taps.cue(now, x, v, hz, settle_ms, kick, carry, top);
    }
}

pub fn taps_clear(h: jlong) {
    if let Some(t) = obj::<Taps>(h) {
        t.taps.clear();
    }
}

pub extern "system" fn taps_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Taps {
        taps: BounceTaps::new(),
        io: Io::default(),
    })
}

pub extern "system" fn taps_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Taps>(h)
}

pub extern "system" fn taps_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    obj::<Taps>(h).is_some_and(|t| t.io.bind(&env, &buf)) as jboolean
}

/// `BounceTaps.mix` on Java's `amps` (rare: once a tick, so through ordinary JNI and arrays).
#[allow(clippy::too_many_arguments)]
pub extern "system" fn taps_mix(
    env: JNIEnv,
    _c: JClass,
    amps: JIntArray,
    step_ms: jint,
    n: jint,
    at_ms: JFloatArray,
    level: JFloatArray,
    each_ms: f32,
    attack_ms: f32,
    decay_ms: f32,
    k: f32,
) {
    let (Ok(len), Ok(at_len), Ok(level_len)) = (
        env.get_array_length(&amps),
        env.get_array_length(&at_ms),
        env.get_array_length(&level),
    ) else {
        return;
    };
    let n = (n.max(0) as usize)
        .min(at_len as usize)
        .min(level_len as usize);
    let mut a = vec![0i32; len as usize];
    let mut at = vec![0f32; n];
    let mut lv = vec![0f32; n];
    if env.get_int_array_region(&amps, 0, &mut a).is_err()
        || env.get_float_array_region(&at_ms, 0, &mut at).is_err()
        || env.get_float_array_region(&level, 0, &mut lv).is_err()
    {
        return;
    }
    BounceTaps::mix(
        &mut a, step_ms, n, &at, &lv, each_ms, attack_ms, decay_ms, k,
    );
    let _ = env.set_int_array_region(&amps, 0, &a);
}
