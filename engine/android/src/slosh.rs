//! `oleroma.engine.GelSlosh`: the goo dot's surface liquid (swipely's `Slosh`). Java writes a frame's
//! input into the buffer's first floats; the step writes the liquid's state after them.

use crate::io::{free, new, obj, Io};
use engine::fluid::SurfaceMotion;
use engine::slosh::{Grid, Slosh, SloshStep};
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jlong};
use jni::JNIEnv;

/// In: the motion's nine settings, body vx vy, finger vx vy, dtMs, noise (0/1), grid on (0/1),
/// grid flowX flowY spin kinetic, flat, angle.
pub const IN: usize = 22;
/// Out: energy, driftX, driftY, driftWay, clock, slipX, slipY, spin, velX, velY, flowX, flowY,
/// offsetX, offsetY, time, warp, zoom, m00, m01, m10, m11, w1x, w1y, w2x, w2y.
pub const OUT: usize = 25;

pub struct GelSlosh {
    s: Slosh,
    seed: i64,
    io: Io<IN, OUT>,
}

impl GelSlosh {
    fn publish(&mut self) {
        let s = &self.s;
        let Some(o) = self.io.out() else { return };
        o.copy_from_slice(&[
            s.energy,
            s.drift_x,
            s.drift_y,
            s.drift_way,
            s.clock,
            s.slip_x,
            s.slip_y,
            s.spin(),
            s.vel_x,
            s.vel_y,
            s.flow_x,
            s.flow_y,
            s.offset_x,
            s.offset_y,
            s.time,
            s.warp,
            s.zoom,
            s.m00,
            s.m01,
            s.m10,
            s.m11,
            s.w1x,
            s.w1y,
            s.w2x,
            s.w2y,
        ]);
    }
}

pub fn slosh_step(h: jlong, switches: jlong) {
    let Some(t) = obj::<GelSlosh>(h) else { return };
    let Some(i) = t.io.input() else { return };
    let m = SurfaceMotion {
        slosh: i[0],
        settle_ms: i[1],
        curve: i[2],
        inertia_ms: i[3],
        drift: i[4],
        turbulence: i[5],
        finer: i[6],
        drive: i[7],
        squash: i[8],
    };
    let grid = Grid {
        on: true,
        flow_x: i[16],
        flow_y: i[17],
        spin: i[18],
        kinetic: i[19],
    };
    t.s.step(&SloshStep {
        motion: m,
        body_vx: i[9],
        body_vy: i[10],
        finger_vx: i[11],
        finger_vy: i[12],
        switches,
        dt_ms: i[13],
        with_noise: i[14] != 0.0,
        grid: (i[15] != 0.0).then_some(grid),
        flat: i[20],
        angle: i[21],
    });
    t.publish();
}

pub fn slosh_restart(h: jlong) {
    if let Some(t) = obj::<GelSlosh>(h) {
        t.s = Slosh::new(t.seed);
        t.publish();
    }
}

pub extern "system" fn slosh_new(_env: JNIEnv, _c: JClass, seed: jlong) -> jlong {
    new(GelSlosh {
        s: Slosh::new(seed),
        seed,
        io: Io::default(),
    })
}

pub extern "system" fn slosh_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelSlosh>(h)
}

pub extern "system" fn slosh_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelSlosh>(h) else {
        return 0;
    };
    if !t.io.bind(&env, &buf) {
        return 0;
    }
    t.publish();
    1
}
