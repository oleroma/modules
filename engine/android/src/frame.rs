//! `oleroma.engine.GelFrame`: the frame's CPU parts (engine `frame`): one object holds what
//! animates the skin glow ([`GlowMotion`]), the engine's sleep ([`EngineSleep`]) and the animation
//! quality ([`AnimQuality`]); after every call that changes them it writes all of them into the
//! shared buffer as [`Out`], which Java reads without a call. The Lamp, the shell and the glow's
//! flare are plain functions.

use crate::io::{free, new, obj};
use engine::frame::glow::{GlowMotion, InnerFx};
use engine::frame::lamp::Lamp;
use engine::frame::quality::AnimQuality;
use engine::frame::sleep::EngineSleep;
use jni::objects::{JByteBuffer, JClass, JFloatArray};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;

/// What Java reads, at these byte offsets (GelFrame.java's): the longs first, then the floats, then the ints.
#[repr(C)]
#[derive(Default)]
pub struct Out {
    frame_id: i64,
    switches: i64,
    now: i64,
    liquid_step_ms: i64,
    x: f32,
    y: f32,
    dt: f32,
    level: f32,
    sparkles: f32,
    idle_period_ms: f32,
    frame_period_ms: f32,
    state: i32,
    fps_cap: i32,
    liquid_hz: i32,
    liquid_cells: i32,
    rim_lobes: i32,
    liquid_rim: i32,
    idle_fps: i32,
    _pad: i32,
}

pub const OUT_BYTES: usize = std::mem::size_of::<Out>();

#[derive(Default)]
pub struct GelFrame {
    pub glow: GlowMotion,
    pub sleep: EngineSleep,
    pub quality: AnimQuality,
    ptr: Option<std::ptr::NonNull<Out>>,
}

impl GelFrame {
    fn publish(&mut self) {
        let Some(p) = self.ptr else { return };
        let (g, s, q) = (&self.glow, &self.sleep, &self.quality);
        let o = Out {
            frame_id: g.frame_id,
            switches: g.switches,
            now: g.now(),
            liquid_step_ms: q.liquid_step_ms(),
            x: g.x,
            y: g.y,
            dt: g.dt,
            level: s.level,
            sparkles: q.sparkles,
            idle_period_ms: q.idle_period_ms(),
            frame_period_ms: q.frame_period_ms(),
            state: s.state,
            fps_cap: q.fps_cap,
            liquid_hz: q.liquid_hz,
            liquid_cells: q.liquid_cells,
            rim_lobes: q.rim_lobes,
            liquid_rim: q.liquid_rim as i32,
            idle_fps: q.idle_fps,
            _pad: 0,
        };
        // SAFETY: `ptr` points at the Java object's direct buffer, at least OUT_BYTES long and
        // 8-aligned (checked by `frame_bind`), which it holds for as long as this handle lives.
        unsafe { p.as_ptr().write(o) }
    }
}

/// Runs `f` on the object behind `h` and publishes what changed.
pub fn with<R: Default>(h: jlong, f: impl FnOnce(&mut GelFrame) -> R) -> R {
    let Some(t) = obj::<GelFrame>(h) else {
        return R::default();
    };
    let r = f(t);
    t.publish();
    r
}

/// An InnerFx with the numbers its flare reads (the rest don't matter to it).
pub fn fx(thickness: f32, strength: f32, clarity: f32, motion: f32) -> InnerFx {
    InnerFx {
        thickness,
        strength,
        clarity,
        motion,
        ..InnerFx::default()
    }
}

pub extern "system" fn frame_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(GelFrame::default())
}

pub extern "system" fn frame_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelFrame>(h)
}

pub extern "system" fn frame_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelFrame>(h) else {
        return 0;
    };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < OUT_BYTES || !(ptr as usize).is_multiple_of(8) {
        return 0;
    }
    t.ptr = std::ptr::NonNull::new(ptr as *mut Out);
    t.publish();
    1
}

/// The Lamp from its settings (`set` says which are set: bit 0 on, 1 colour, 2 brightness, 3
/// direction, 4 height, 5 ambient) into `out`: strength, colour (its bits), x, y, z, ambient,
/// shadeX, shadeY, halfX, halfY, halfZ.
#[allow(clippy::too_many_arguments)]
pub extern "system" fn lamp_of(
    env: JNIEnv,
    _c: JClass,
    set: jint,
    on: jboolean,
    color: jint,
    pct: jint,
    direction: jint,
    height: jint,
    ambient: jint,
    out: JFloatArray,
) -> jboolean {
    let has = |b: i32| set & (1 << b) != 0;
    let l = Lamp::of(
        has(0).then_some(on != 0),
        has(1).then_some(color),
        has(2).then_some(pct),
        has(3).then_some(direction),
        has(4).then_some(height),
        has(5).then_some(ambient),
    );
    let v = [
        l.strength,
        f32::from_bits(l.color as u32),
        l.x,
        l.y,
        l.z,
        l.ambient,
        l.shade_x(),
        l.shade_y(),
        l.half_x(),
        l.half_y(),
        l.half_z(),
    ];
    env.set_float_array_region(&out, 0, &v).is_ok() as jboolean
}

// GelFrame.java reads these offsets.
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Out, x) == 32 && offset_of!(Out, frame_period_ms) == 56);
    assert!(offset_of!(Out, state) == 60 && offset_of!(Out, idle_fps) == 84);
    assert!(OUT_BYTES == 96);
};
