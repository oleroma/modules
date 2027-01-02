//! `oleroma.engine.Restart`: each of the app's engine objects started afresh in place, keeping what
//! the app gave it (`Engine.restart`; on Rust apps `engine::link::restart`). Java calls it once for
//! each object, on the thread that next uses it.

use crate::{body, chip, dot, feedback, fluid, frame, governor, play, slosh, trail};
use jni::objects::JClass;
use jni::sys::{jint, jlong};
use jni::JNIEnv;

/// The object of `kind` (`Restart.java`'s numbers) behind `h`; 0 asks only whether this call is here.
pub extern "system" fn restart(_env: JNIEnv, _c: JClass, kind: jint, h: jlong) {
    match kind {
        1 => body::with(h, |b| b.reset()),
        2 => trail::trail_reset(h),
        3 => trail::taps_clear(h),
        4 => feedback::fb_restart(h),
        5 => feedback::drive_reset(h),
        6 => slosh::slosh_restart(h),
        7 => frame::with(h, |t| t.sleep.reset()),
        8 => governor::with(h, |t| t.g.restart()),
        9 => fluid::fluid_restart(h),
        10 => chip::chip_restart(h),
        11 => play::sound_restart(h),
        12 => dot::dot_restart(h),
        _ => {}
    }
}
