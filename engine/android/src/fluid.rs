//! `oleroma.engine.GelFluid`: the goo dot's liquid (swipely's `FluidCore`). Its buffer holds the
//! step's input, then what the step gives, then its four maps, each slot four bytes (an `f32` or an
//! `i32`, as `GelFluid.java` lays them out).

use crate::io::{free, new, obj};
use engine::fluid::{FluidCore, FluidInput, FluidOutput};
use jni::objects::{JBooleanArray, JByteBuffer, JClass};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;
use std::sync::Arc;

// Input slots.
const CX: usize = 0;
const LOOK: usize = 6;
const MOTION: usize = 27;
const PART_N: usize = 36;
const PARTS: usize = 37;
const BASE: usize = PARTS + FluidCore::PARTS * 6;
const TICK_AX: usize = BASE + 9;
const TICK_AY: usize = TICK_AX + FluidInput::TICKS;
const TICK_N: usize = TICK_AY + FluidInput::TICKS;
const RIM: usize = TICK_N + 9;
pub const IN: usize = RIM + 5;
// Output slots, after the input.
const OUT: usize = IN;
pub const SCALARS: usize = 48;
pub const MAPS: usize = OUT + SCALARS;
const MW: usize = FluidCore::MAX_W * FluidCore::MAX_W;
pub const MAP_SLOTS: usize = FluidCore::G * FluidCore::G + 3 * MW;
pub const SIZE: usize = MAPS + MAP_SLOTS;

pub struct Fluid {
    core: FluidCore,
    input: FluidInput,
    out: FluidOutput,
    buf: *mut u8,
}

impl Fluid {
    fn f(&self, i: usize) -> f32 {
        // SAFETY: `buf` holds SIZE slots (checked by `bind`), kept alive by the Java object.
        unsafe { (self.buf.add(4 * i) as *const f32).read_unaligned() }
    }
    fn i(&self, i: usize) -> i32 {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *const i32).read_unaligned() }
    }
    fn put_f(&self, i: usize, v: f32) {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *mut f32).write_unaligned(v) }
    }
    fn put_i(&self, i: usize, v: i32) {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *mut i32).write_unaligned(v) }
    }

    fn read_input(&mut self) {
        let mut p = std::mem::take(&mut self.input);
        p.cx = self.f(CX);
        p.cy = self.f(CX + 1);
        p.r = self.f(CX + 2);
        p.shape = self.i(CX + 3);
        p.squash = self.f(CX + 4);
        p.angle = self.f(CX + 5);
        let l = &mut p.look;
        let lf = |k: usize| self.f(LOOK + k);
        l.density = lf(0);
        l.brightness = lf(1);
        l.size = lf(2);
        l.twinkle = lf(3);
        l.ink = lf(4);
        l.ink_pour = lf(5);
        l.ink_diffusion = lf(6);
        l.flake_gloss = lf(7);
        l.flake_reflect = lf(8);
        l.flake_glow = lf(9);
        l.half_x = lf(10);
        l.half_y = lf(11);
        l.half_z = lf(12);
        l.pearl = lf(13);
        l.surface_from_liquid = lf(14);
        l.compress = lf(15);
        l.see_through = lf(16);
        l.depth_glow = self.i(LOOK + 17) != 0;
        l.flow_glow = self.i(LOOK + 18) != 0;
        l.flow_clear = self.i(LOOK + 19) != 0;
        l.cloud = lf(20);
        let m = &mut l.motion;
        let mf = |k: usize| self.f(MOTION + k);
        m.slosh = mf(0);
        m.settle_ms = mf(1);
        m.curve = mf(2);
        m.inertia_ms = mf(3);
        m.drift = mf(4);
        m.turbulence = mf(5);
        m.finer = mf(6);
        m.drive = mf(7);
        m.squash = mf(8);
        p.part_n = (self.i(PART_N).max(0) as usize).min(FluidCore::PARTS);
        for k in 0..FluidCore::PARTS * 6 {
            p.parts[k] = self.f(PARTS + k);
        }
        p.base_color = self.i(BASE);
        p.ink_color = self.i(BASE + 1);
        p.sparkles = self.f(BASE + 2);
        p.finger_x = self.f(BASE + 3);
        p.finger_y = self.f(BASE + 4);
        p.finger_vx = self.f(BASE + 5);
        p.finger_vy = self.f(BASE + 6);
        p.body_vx = self.f(BASE + 7);
        p.body_vy = self.f(BASE + 8);
        for k in 0..FluidInput::TICKS {
            p.tick_ax[k] = self.f(TICK_AX + k);
            p.tick_ay[k] = self.f(TICK_AY + k);
        }
        p.tick_n = (self.i(TICK_N).max(0) as usize).min(FluidInput::TICKS);
        p.drift_x = self.f(TICK_N + 1);
        p.drift_y = self.f(TICK_N + 2);
        p.drift_way = self.f(TICK_N + 3);
        p.dt = self.f(TICK_N + 4);
        p.slow = self.f(TICK_N + 5);
        p.cells = self.i(TICK_N + 6);
        p.fresh = self.i(TICK_N + 7) != 0;
        p.forget = self.i(TICK_N + 8) != 0;
        for k in 0..4 {
            p.rim[k] = self.f(RIM + k);
        }
        p.want_push = self.i(RIM + 4) != 0;
        self.input = p;
    }

    /// Writes `input` into the buffer: `bind` starts it at `FluidInput`'s defaults.
    fn write_input(&self) {
        let p = &self.input;
        let l = &p.look;
        let m = &l.motion;
        let f = [p.cx, p.cy, p.r];
        for (k, v) in f.iter().enumerate() {
            self.put_f(CX + k, *v);
        }
        self.put_i(CX + 3, p.shape);
        self.put_f(CX + 4, p.squash);
        self.put_f(CX + 5, p.angle);
        let look = [
            l.density,
            l.brightness,
            l.size,
            l.twinkle,
            l.ink,
            l.ink_pour,
            l.ink_diffusion,
            l.flake_gloss,
            l.flake_reflect,
            l.flake_glow,
            l.half_x,
            l.half_y,
            l.half_z,
            l.pearl,
            l.surface_from_liquid,
            l.compress,
            l.see_through,
        ];
        for (k, v) in look.iter().enumerate() {
            self.put_f(LOOK + k, *v);
        }
        self.put_i(LOOK + 17, l.depth_glow as i32);
        self.put_i(LOOK + 18, l.flow_glow as i32);
        self.put_i(LOOK + 19, l.flow_clear as i32);
        self.put_f(LOOK + 20, l.cloud);
        let motion = [
            m.slosh,
            m.settle_ms,
            m.curve,
            m.inertia_ms,
            m.drift,
            m.turbulence,
            m.finer,
            m.drive,
            m.squash,
        ];
        for (k, v) in motion.iter().enumerate() {
            self.put_f(MOTION + k, *v);
        }
        self.put_i(PART_N, p.part_n as i32);
        for k in 0..FluidCore::PARTS * 6 {
            self.put_f(PARTS + k, p.parts[k]);
        }
        self.put_i(BASE, p.base_color);
        self.put_i(BASE + 1, p.ink_color);
        let rest = [
            p.sparkles,
            p.finger_x,
            p.finger_y,
            p.finger_vx,
            p.finger_vy,
            p.body_vx,
            p.body_vy,
        ];
        for (k, v) in rest.iter().enumerate() {
            self.put_f(BASE + 2 + k, *v);
        }
        for k in 0..FluidInput::TICKS {
            self.put_f(TICK_AX + k, p.tick_ax[k]);
            self.put_f(TICK_AY + k, p.tick_ay[k]);
        }
        self.put_i(TICK_N, p.tick_n as i32);
        let rest = [p.drift_x, p.drift_y, p.drift_way, p.dt, p.slow];
        for (k, v) in rest.iter().enumerate() {
            self.put_f(TICK_N + 1 + k, *v);
        }
        self.put_i(TICK_N + 6, p.cells);
        self.put_i(TICK_N + 7, p.fresh as i32);
        self.put_i(TICK_N + 8, p.forget as i32);
        for k in 0..4 {
            self.put_f(RIM + k, p.rim[k]);
        }
        self.put_i(RIM + 4, p.want_push as i32);
    }

    fn write_output(&self) {
        let o = &self.out;
        let s = [
            o.ink_unrest,
            o.reach,
            o.top,
            o.swirl,
            o.flow_x,
            o.flow_y,
            o.core_x,
            o.core_y,
            o.kinetic,
            o.curl,
            o.shear,
        ];
        for (k, v) in s.iter().enumerate() {
            self.put_f(OUT + k, *v);
        }
        for k in 0..6 {
            self.put_f(OUT + 11 + k, o.push[k]);
        }
        self.put_i(OUT + 17, o.cells);
        let drawn = (o.glints_drawn as i32)
            | (o.height_drawn as i32) << 1
            | (o.liquid_drawn as i32) << 2
            | (o.ink_drawn as i32) << 3;
        self.put_i(OUT + 18, drawn);
        self.put_i(OUT + 19, o.glint_n as i32);
        self.put_i(OUT + 20, o.wall_n as i32);
        for k in 0..FluidCore::GLINT_EV * 2 {
            self.put_f(OUT + 21 + k, o.glint_ev[k]);
            self.put_f(OUT + 33 + k, o.wall_ev[k]);
        }
        let w = (o
            .cells
            .clamp(FluidCore::MIN_N as i32, FluidCore::MAX_N as i32) as usize
            + 2)
        .min(FluidCore::MAX_W);
        let mut at = MAPS;
        for (map, drawn, size) in [
            (&o.glints, o.glints_drawn, o.glints.len()),
            (&o.height, o.height_drawn, w * w),
            (&o.liquid, o.liquid_drawn, w * w),
            (&o.ink, o.ink_drawn, w * w),
        ] {
            if drawn {
                // SAFETY: as in `f`; the maps' region holds MAP_SLOTS slots.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        map.as_ptr() as *const u8,
                        self.buf.add(4 * at),
                        4 * size,
                    )
                };
            }
            at += map.len();
        }
    }
}

pub fn fluid_step(h: jlong) {
    let Some(t) = obj::<Fluid>(h) else { return };
    if t.buf.is_null() {
        return;
    }
    t.read_input();
    t.core.step(&t.input, &mut t.out);
    t.write_output();
}

pub fn fluid_sparkles(h: jlong) -> jint {
    obj::<Fluid>(h).map_or(0, |t| t.core.sparkle_count() as jint)
}

pub extern "system" fn fluid_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Fluid {
        core: FluidCore::new(),
        input: FluidInput::default(),
        out: FluidOutput::default(),
        buf: std::ptr::null_mut(),
    })
}

pub extern "system" fn fluid_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Fluid>(h)
}

pub extern "system" fn fluid_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<Fluid>(h) else { return 0 };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < SIZE * 4 {
        return 0;
    }
    t.buf = ptr;
    t.write_input();
    1
}

/// The icon mask ([`FluidCore::MASK_N`] square), or none (null).
pub extern "system" fn fluid_region(env: JNIEnv, _c: JClass, h: jlong, mask: JBooleanArray) {
    let Some(t) = obj::<Fluid>(h) else { return };
    if mask.is_null() {
        t.input.region = None;
        return;
    }
    let n = FluidCore::MASK_N * FluidCore::MASK_N;
    let mut v = vec![0u8; n];
    if env
        .get_array_length(&mask)
        .map_or(true, |l| l as usize != n)
        || env.get_boolean_array_region(&mask, 0, &mut v).is_err()
    {
        t.input.region = None;
        return;
    }
    t.input.region = Some(Arc::new(v.into_iter().map(|b| b != 0).collect()));
}
