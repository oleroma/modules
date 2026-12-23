//! `oleroma.engine.GelGovernor`: the frame-time governor (engine `governor`). After every call it
//! writes the plan and its readout into the shared buffer as [`Out`], which Java reads without a call.

use crate::io::{free, new, obj};
use engine::governor::{Base, Governor, Mode, Step};
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jlong};
use jni::JNIEnv;

/// What Java reads, at these byte offsets (GelGovernor.java's).
#[repr(C)]
#[derive(Default)]
pub struct Out {
    fps: i32,
    liquid_cells: i32,
    liquid_hz: i32,
    rim_lobes: i32,
    sparkles: f32,
    rung: i32,
    rungs: i32,
    downs: i32,
    ups: i32,
    fast_ms: f32,
    slow_ms: f32,
    budget_ms: f32,
    hold_ms: f32,
    /// 1: a frame's work doesn't grow with its rate (kept for apps that show it).
    ratio_up: f32,
    fixed: i32,
    _pad: i32,
}

pub const OUT_BYTES: usize = std::mem::size_of::<Out>();

pub struct GelGovernor {
    pub g: Governor,
    ptr: Option<std::ptr::NonNull<Out>>,
}

impl GelGovernor {
    fn publish(&mut self) {
        let Some(p) = self.ptr else { return };
        let g = &self.g;
        let plan = g.plan();
        let (fast, slow) = g.averages();
        let o = Out {
            fps: plan.fps,
            liquid_cells: plan.liquid_cells,
            liquid_hz: plan.liquid_hz,
            rim_lobes: plan.rim_lobes,
            sparkles: plan.sparkles,
            rung: g.rung() as i32,
            rungs: g.rungs().len() as i32,
            downs: g.downs as i32,
            ups: g.ups as i32,
            fast_ms: fast,
            slow_ms: slow,
            budget_ms: plan.budget_ms(),
            hold_ms: g.hold_ms(),
            ratio_up: 1.0,
            fixed: g.fixed as i32,
            _pad: 0,
        };
        // SAFETY: `ptr` points at the Java object's direct buffer, at least OUT_BYTES long and
        // 4-aligned (checked by `governor_bind`), which it holds for as long as this handle lives.
        unsafe { p.as_ptr().write(o) }
    }
}

/// Runs `f` on the object behind `h` and publishes what changed.
pub fn with<R: Default>(h: jlong, f: impl FnOnce(&mut GelGovernor) -> R) -> R {
    let Some(t) = obj::<GelGovernor>(h) else {
        return R::default();
    };
    let r = f(t);
    t.publish();
    r
}

/// New settings: swipely's quality mode and frame cap, the screen's rate, and the base fidelity.
#[allow(clippy::too_many_arguments)]
pub fn set(
    t: &mut GelGovernor,
    mode: i32,
    fps_cap: i32,
    screen_hz: i32,
    cells: i32,
    liquid_hz: i32,
    sparkle_pct: i32,
    rim_lobes: i32,
) {
    let base = Base {
        liquid_cells: cells,
        liquid_hz,
        sparkles: sparkle_pct.clamp(0, 100) as f32 / 100.0,
        rim_lobes,
    };
    t.g.set(Mode::of(mode, fps_cap), screen_hz, base);
}

/// A frame ended: 0 stayed, 1 stepped down, 2 stepped up.
pub fn frame(t: &mut GelGovernor, work_ms: f32, interval_ms: f32) -> i32 {
    match t.g.frame(work_ms, interval_ms) {
        Step::Stay => 0,
        Step::Down => 1,
        Step::Up => 2,
    }
}

pub extern "system" fn governor_new(_env: JNIEnv, _c: JClass) -> jlong {
    let base = Base {
        liquid_cells: 40,
        liquid_hz: 60,
        sparkles: 1.0,
        rim_lobes: 3,
    };
    new(GelGovernor {
        g: Governor::new(Mode::Normal, 120, base),
        ptr: None,
    })
}

pub extern "system" fn governor_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelGovernor>(h)
}

pub extern "system" fn governor_bind(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    buf: JByteBuffer,
) -> jboolean {
    let Some(t) = obj::<GelGovernor>(h) else {
        return 0;
    };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < OUT_BYTES || !(ptr as usize).is_multiple_of(4) {
        return 0;
    }
    t.ptr = std::ptr::NonNull::new(ptr as *mut Out);
    t.publish();
    1
}
