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

mod body;
mod chip;
mod dot;
mod feedback;
mod fluid;
mod frame;
mod governor;
mod io;
mod maps_out;
mod menu;
mod out;
mod play;
mod restart;
mod rows;
mod slosh;
mod sound;
mod trail;
mod tune;
mod work;

use engine::body::GelBody;
use engine::physics::GooPhysics;
use engine::taps::BounceTaps;
use jni::sys::{
    jboolean, jclass, jfloat, jint, jlong, JNIEnv as RawEnv, JavaVM as RawVm, JNI_ERR,
    JNI_VERSION_1_6,
};
use jni::{JNIEnv, JavaVM, NativeMethod};
use std::ffi::c_void;
use trail::opt;

/// A native to bind: name, JNI signature, function.
type Native = (&'static str, &'static str, *mut c_void);

/// The calls that take and give only numbers, each defined once and bound twice: `crit` without
/// the JNI env and class (for `@CriticalNative`), `plain` with them. `$sig` is the JNI signature.
macro_rules! fast_calls {
    ($( $class:literal as $m:ident { $( fn $name:ident ( $($a:ident : $t:ty),* ) $(-> $r:ty)? , $sig:literal => $body:block )* } )*) => {
        $(
            #[allow(non_snake_case)]
            mod $m {
                pub mod crit {
                    #![allow(clippy::too_many_arguments, non_snake_case, unused_imports)]
                    use crate::*;
                    $( pub extern "C" fn $name($($a: $t),*) $(-> $r)? $body )*
                }
                pub mod plain {
                    #![allow(clippy::too_many_arguments, non_snake_case, unused_imports)]
                    use crate::*;
                    $( pub extern "system" fn $name(_env: *mut RawEnv, _class: jclass, $($a: $t),*) $(-> $r)? $body )*
                }
            }
        )*
        /// (Java class with `C` and `J`, [(name, signature, critical fn, plain fn)]).
        #[allow(clippy::type_complexity)]
        fn fast_table() -> Vec<(&'static str, Vec<(&'static str, &'static str, *mut c_void, *mut c_void)>)> {
            vec![$( ($class, vec![$( (stringify!($name), $sig, $m::crit::$name as *mut c_void, $m::plain::$name as *mut c_void) ),*]) ),*]
        }
    };
}

fast_calls! {
    "oleroma/engine/Calls" as calls {
        // Returns its argument when called as a critical native (see the top of this file).
        fn nProbe(x: jlong) -> jlong, "(J)J" => { x }
    }
    "oleroma/engine/GelSound" as gel_sound {
        fn nClick(h: jlong, kind: jint, look: jint), "(JII)V" => { play::sound_click(h, kind, look) }
        fn nFollow(h: jlong, age_s: jfloat), "(JF)V" => { play::sound_follow(h, age_s) }
        fn nEvent(h: jlong, kind: jint, delay_ms: jfloat, size: jfloat, way: jfloat), "(JIFFF)V" => {
            play::sound_event(h, kind, delay_ms, size, way)
        }
        fn nReleaseHeld(h: jlong), "(J)V" => { play::sound_release_held(h) }
        fn nWake(h: jlong), "(J)V" => { play::sound_wake(h) }
        fn nCalm(h: jlong), "(J)V" => { play::sound_calm(h) }
        fn nOutput(h: jlong, output: jint), "(JI)V" => { play::sound_output(h, output) }
        fn nStatus(h: jlong), "(J)V" => { play::sound_status(h) }
    }
    "oleroma/engine/GelBody" as gel_body {
        fn nConfigure(h: jlong, hz: jfloat, settle_ms: jfloat), "(JFF)V" => {
            body::with(h, |b| b.configure(hz, settle_ms))
        }
        fn nRimSprings(h: jlong, tension: jfloat, mode_damp: jfloat, skin: jfloat), "(JFFF)V" => {
            body::with(h, |b| b.rim_springs(tension, mode_damp, skin))
        }
        fn nKick(h: jlong, way: jfloat, gain: jfloat, carry: jfloat, top: jfloat, lobes: jint, breathes: jboolean), "(JFFFFIZ)V" => {
            body::with(h, |b| b.kick(way, gain, carry, top, lobes, breathes != 0))
        }
        // The speeds are the buffer's first floats, written by Java just before.
        fn nPush(h: jlong), "(J)V" => { body::push(h) }
        fn nTug(h: jlong, dv: jfloat), "(JF)V" => { body::with(h, |b| b.tug(dv)) }
        fn nReset(h: jlong), "(J)V" => { body::with(h, |b| b.reset()) }
        fn nAdvanceTo(h: jlong, now: jlong), "(JJ)V" => { body::with(h, |b| b.advance_to(now)) }
        // A frame's three calls in one: configure, rimSprings, advanceTo.
        fn nStep(h: jlong, now: jlong, hz: jfloat, settle_ms: jfloat, tension: jfloat, mode_damp: jfloat, skin: jfloat), "(JJFFFFF)V" => {
            body::with(h, |b| {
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
    "oleroma/engine/GelTrail" as gel_trail {
        // The physics Java wrote into the buffer (has false: none), for the calls that follow.
        fn nPhysics(h: jlong, has: jboolean), "(JZ)V" => { trail::trail_physics(h, has) }
        fn nStep(h: jlong, to: jint, now: jlong, finger_items: jfloat, rim_lobes: jint) -> jboolean, "(JIJFI)Z" => {
            trail::trail_step(h, to, now, finger_items, rim_lobes)
        }
        fn nLiquidPush(h: jlong, flow_along: jfloat, per_item: jfloat, has_push: jboolean, angle: jfloat, dt_s: jfloat, lobes: jint), "(JFFZFFI)V" => {
            trail::trail_liquid_push(h, flow_along, per_item, has_push, angle, dt_s, lobes)
        }
        fn nCue(h: jlong, to: jint, now: jlong, taps: jlong), "(JIJJ)V" => { trail::trail_cue(h, to, now, taps) }
        // Along the row Java wrote, out of a point outside it (NaN: none); or resting at one place.
        fn nPlace(h: jlong, n: jint, scale: jfloat, from_x: jfloat, from_y: jfloat, from_r: jfloat), "(JIFFFF)V" => {
            trail::trail_place(h, n, scale, from_x, from_y, from_r)
        }
        fn nRest(h: jlong, x: jfloat, y: jfloat, r: jfloat), "(JFFF)V" => { trail::trail_rest(h, x, y, r) }
        // The same over items in two directions.
        fn nStepOver(h: jlong, to: jint, x: jfloat, y: jfloat, pitch: jfloat, now: jlong, vx: jfloat, vy: jfloat, rim_lobes: jint) -> jboolean, "(JIFFFJFFI)Z" => {
            trail::trail_step_over(h, to, x, y, pitch, now, vx, vy, rim_lobes)
        }
        fn nPlaceOver(h: jlong, r: jfloat, scale: jfloat), "(JFF)V" => { trail::trail_place_over(h, r, scale) }
        fn nCueOver(h: jlong, to: jint, now: jlong, taps: jlong), "(JIJJ)V" => { trail::trail_cue_over(h, to, now, taps) }
        fn nReset(h: jlong), "(J)V" => { trail::trail_reset(h) }
        fn nTailR(h: jlong, r: jfloat) -> jfloat, "(JF)F" => { trail::trail_tail_r(h, r) }
    }
    "oleroma/engine/GelPhysics" as gel_physics {
        fn nSkinYield(hz: jfloat, tension: jfloat, skin_tension: jfloat) -> jfloat, "(FFF)F" => {
            trail::physics_with(|p| { p.hz = hz; p.tension = tension; p.skin_tension = skin_tension; }).skin_yield()
        }
        fn nLobes(rim: jfloat, squash: jfloat, most: jint) -> jint, "(FFI)I" => {
            trail::physics_with(|p| { p.rim = rim; p.squash = squash; }).lobes(most)
        }
        fn nThrowGain(throw_k: jfloat, items_per_s: jfloat) -> jfloat, "(FF)F" => {
            trail::physics_with(|p| p.throw_k = throw_k).throw_gain(items_per_s)
        }
        fn nSkinOf(pct: jint) -> jfloat, "(I)F" => { GooPhysics::skin_of(opt(pct)) }
        fn nSkinTensionOf(skin_pct: jint, density: jint) -> jfloat, "(II)F" => { GooPhysics::skin_tension_of(opt(skin_pct), opt(density)) }
        fn nTensionOf(tension_pct: jint, density: jint) -> jfloat, "(II)F" => { GooPhysics::tension_of(opt(tension_pct), opt(density)) }
        fn nModeDampOf(step: jint) -> jfloat, "(I)F" => { GooPhysics::mode_damp_of(opt(step)) }
        fn nHzOf(stiffness: jint, density: jint) -> jfloat, "(II)F" => { GooPhysics::hz_of(opt(stiffness), opt(density)) }
        fn nSettleOf(damping: jint) -> jfloat, "(I)F" => { GooPhysics::settle_of(opt(damping)) }
    }
    "oleroma/engine/GelTaps" as gel_taps {
        fn nCue(h: jlong, now: jlong, x: jfloat, v: jfloat, hz: jfloat, settle_ms: jfloat, kick: jfloat, carry: jfloat, top: jfloat), "(JJFFFFFFF)V" => {
            trail::taps_cue(h, now, x, v, hz, settle_ms, kick, carry, top)
        }
        fn nClear(h: jlong), "(J)V" => { trail::taps_clear(h) }
        // The taps go into the buffer: count, then ms and level of each.
        fn nTake(h: jlong, now: jlong, follow: jfloat) -> jint, "(JJF)I" => { trail::taps_take(h, now, follow) }
        fn nPlan(h: jlong, x: jfloat, v: jfloat, hz: jfloat, settle_ms: jfloat, follow: jfloat, snapped: jboolean) -> jint, "(JFFFFFZ)I" => {
            trail::taps_plan(h, x, v, hz, settle_ms, follow, snapped)
        }
        fn nKicked(x: jfloat, v: jfloat, hz: jfloat, kick: jfloat, top: jfloat) -> jfloat, "(FFFFF)F" => {
            BounceTaps::kicked(x, v, hz, kick, top)
        }
    }
    "oleroma/engine/GelFeedback" as gel_feedback {
        fn nFinger(h: jlong, t: jlong, x: jfloat, y: jfloat), "(JJFF)V" => { feedback::fb_finger(h, t, x, y) }
        fn nLift(h: jlong), "(J)V" => { feedback::fb_lift(h) }
        fn nRow(h: jlong, dx: jfloat, dy: jfloat), "(JFF)V" => { feedback::fb_row(h, dx, dy) }
        fn nDot(h: jlong, x: jfloat), "(JF)V" => { feedback::fb_dot(h, x) }
        fn nBegin(h: jlong, now: jlong), "(JJ)V" => { feedback::fb_begin(h, now) }
        fn nBind(h: jlong, body: jlong), "(JJ)V" => { feedback::fb_bind(h, body) }
        // The frame's events go into the buffer; how many.
        fn nEnd(h: jlong, energy: jfloat, flow: jfloat, spin: jfloat, side: jfloat, eddies: jfloat, shear: jfloat) -> jint, "(JFFFFFF)I" => {
            feedback::fb_end(h, energy, flow, spin, side, eddies, shear)
        }
        fn nSleep(h: jlong) -> jint, "(J)I" => { feedback::fb_sleep(h) }
        fn nFrameMs(h: jlong) -> jlong, "(J)J" => { feedback::fb_frame_ms(h) }
        fn nFrameId(h: jlong) -> jlong, "(J)J" => { feedback::fb_frame_id(h) }
    }
    "oleroma/engine/GelDrive" as gel_drive {
        fn nReset(h: jlong), "(J)V" => { feedback::drive_reset(h) }
        fn nMove(h: jlong, mx: jfloat, my: jfloat, dt: jfloat, frame: jlong), "(JFFFJ)V" => { feedback::drive_move(h, mx, my, dt, frame) }
        fn nDrop(h: jlong), "(J)V" => { feedback::drive_drop(h) }
        fn nTake(h: jlong, room: jint) -> jint, "(JI)I" => { feedback::drive_take(h, room) }
        fn nFrame(h: jlong) -> jlong, "(J)J" => { feedback::drive_frame(h) }
    }
    "oleroma/engine/GelFluid" as gel_fluid {
        fn nSparkles(h: jlong) -> jint, "(J)I" => { fluid::fluid_sparkles(h) }
    }
    "oleroma/engine/GelDot" as gel_dot {
        fn nPower(h: jlong, mode: jint, screen_hz: jint), "(JII)V" => { dot::dot_power(h, mode, screen_hz) }
        fn nWork(h: jlong, work_ms: jfloat, interval_ms: jfloat), "(JFF)V" => { dot::dot_work(h, work_ms, interval_ms) }
        fn nFinger(h: jlong, t: jlong, x: jfloat, y: jfloat), "(JJFF)V" => { dot::dot_finger(h, t, x, y) }
        fn nLift(h: jlong), "(J)V" => { dot::dot_lift(h) }
        fn nRow(h: jlong, dx: jfloat, dy: jfloat), "(JFF)V" => { dot::dot_row(h, dx, dy) }
        fn nNext(h: jlong, moving: jboolean) -> jfloat, "(JZ)F" => { dot::dot_next(h, moving) }
    }
    "oleroma/engine/GelSlosh" as gel_slosh {
        // Reads the frame's input from the buffer, writes the liquid's state after it.
        fn nStep(h: jlong, switches: jlong), "(JJ)V" => { slosh::slosh_step(h, switches) }
    }
    "oleroma/engine/GelGovernor" as gel_governor {
        fn nSet(h: jlong, mode: jint, fps_cap: jint, screen_hz: jint, cells: jint, liquid_hz: jint, sparkle_pct: jint, rim_lobes: jint), "(JIIIIIII)V" => {
            governor::with(h, |t| governor::set(t, mode, fps_cap, screen_hz, cells, liquid_hz, sparkle_pct, rim_lobes))
        }
        fn nFrame(h: jlong, work_ms: jfloat, interval_ms: jfloat) -> jint, "(JFF)I" => {
            governor::with(h, |t| governor::frame(t, work_ms, interval_ms))
        }
        fn nFixed(h: jlong, fixed: jboolean), "(JZ)V" => { governor::with(h, |t| t.g.fixed = fixed != 0) }
        fn nMayBrake(h: jlong, on: jboolean), "(JZ)V" => { governor::with(h, |t| t.g.may_brake(on != 0)) }
    }
    "oleroma/engine/GelFrame" as gel_frame {
        fn nGlowFrame(h: jlong, now: jlong, fx: jfloat, fy: jfloat, hovered: jlong), "(JJFFJ)V" => {
            frame::with(h, |t| t.glow.frame(now, fx, fy, hovered))
        }
        fn nSeed(h: jlong, now: jlong, frame_id: jlong, hovered: jlong, switches: jlong), "(JJJJJ)V" => {
            frame::with(h, |t| t.glow.seed(now, frame_id, hovered, switches))
        }
        fn nSleepFrame(h: jlong, id: jlong, now: jlong, pushed: jboolean, energy: jfloat, drifts: jboolean) -> jint, "(JJJZFZ)I" => {
            frame::with(h, |t| t.sleep.frame(id, now, pushed != 0, energy, drifts != 0))
        }
        fn nMoved(h: jlong, x: jfloat, y: jfloat, r: jfloat) -> jboolean, "(JFFF)Z" => {
            frame::with(h, |t| t.sleep.moved(x, y, r) as jboolean)
        }
        fn nInput(h: jlong, now: jlong), "(JJ)V" => { frame::with(h, |t| t.sleep.input(now)) }
        fn nSkip(h: jlong, id: jlong), "(JJ)V" => { frame::with(h, |t| t.sleep.skip(id)) }
        fn nResumes(h: jlong, id: jlong) -> jboolean, "(JJ)Z" => { frame::with(h, |t| t.sleep.resumes(id) as jboolean) }
        fn nSleepReset(h: jlong), "(J)V" => { frame::with(h, |t| t.sleep.reset()) }
        fn nQuality(h: jlong, mode: jint, fps_cap: jint, liquid_hz: jint, sparkle_pct: jint, cells: jint), "(JIIIII)V" => {
            frame::with(h, |t| t.quality.read(mode, fps_cap, liquid_hz, sparkle_pct, cells))
        }
        fn nEnergy(body: jfloat, stir: jfloat, flow: jfloat, fluid_top: jfloat, drifts: jboolean) -> jfloat, "(FFFFZ)F" => {
            engine::frame::sleep::energy(body, stir, flow, fluid_top, drifts != 0)
        }
        fn nFlare(live: jboolean, energy: jfloat) -> jfloat, "(ZF)F" => { engine::frame::glow::GlowMotion::flare(live != 0, energy) }
        fn nGain(strength: jfloat, motion: jfloat, snap: jfloat, flare: jfloat) -> jfloat, "(FFFF)F" => {
            frame::fx(0.0, strength, 0.0, motion).gain(snap, flare)
        }
        fn nThicknessNow(thickness: jfloat, motion: jfloat, flare: jfloat) -> jfloat, "(FFF)F" => {
            frame::fx(thickness, 0.0, 0.0, motion).thickness_now(flare)
        }
        fn nAnimated(motion: jfloat, snap: jfloat, flare: jfloat) -> jboolean, "(FFF)Z" => {
            frame::fx(0.0, 0.0, 0.0, motion).animated(snap, flare) as jboolean
        }
        fn nTau(clarity: jfloat) -> jfloat, "(F)F" => { frame::fx(0.0, 0.0, clarity, 0.0).tau() }
        fn nWay(cz: jfloat, h: jfloat, n: jfloat) -> jfloat, "(FFF)F" => { engine::frame::glow::way(cz, h, n) }
        fn nShellLight(cz: jfloat, h: jfloat, k: jfloat, n: jfloat) -> jfloat, "(FFFF)F" => { engine::frame::glow::shell_light(cz, h, k, n) }
        fn nShellCover(cz: jfloat, h: jfloat, k: jfloat, n: jfloat) -> jfloat, "(FFFF)F" => { engine::frame::glow::shell_cover(cz, h, k, n) }
        fn nDomeCos(x: jfloat) -> jfloat, "(F)F" => { engine::frame::glow::dome_cos(x) }
        fn nThicknessOf(depth: jint, falloff: jint) -> jint, "(II)I" => { engine::frame::glow::thickness_of(depth, falloff) }
        fn nClarityOf(additive: jboolean, falloff: jint) -> jint, "(ZI)I" => { engine::frame::glow::clarity_of(additive != 0, falloff) }
        fn nGlowOf(strength: jint, falloff: jint, alpha: jint, top: jint) -> jint, "(IIII)I" => {
            engine::frame::glow::glow_of(strength, falloff, alpha, top)
        }
        fn nFalloffOf(falloff: jint, hot: jint) -> jint, "(II)I" => { engine::frame::glow::falloff_of(falloff, hot) }
        fn nThicknessStep(pm: jint) -> jint, "(I)I" => { engine::frame::glow::thickness_step(pm) as jint }
        fn nPctOf(alpha: jint) -> jint, "(I)I" => { engine::frame::lamp::pct_of(alpha) }
    }
    "oleroma/engine/GelChip" as gel_chip {
        fn nFrame(h: jlong, now: jlong, x: jfloat, y: jfloat, r: jfloat, fx: jfloat, fy: jfloat, pressed: jboolean, density: jfloat) -> jint, "(JJFFFFFZF)I" => {
            chip::chip_frame(h, now, x, y, r, fx, fy, pressed, density)
        }
        fn nPour(h: jlong, x: jfloat, y: jfloat, r: jfloat, argb: jint), "(JFFFI)V" => { chip::chip_pour(h, x, y, r, argb) }
        fn nPower(h: jlong, mode: jint, cap: jint, hz: jint), "(JIII)V" => { chip::chip_power(h, mode, cap, hz) }
        fn nPace(h: jlong, work: jfloat, interval: jfloat) -> jint, "(JFF)I" => { chip::chip_pace(h, work, interval) }
    }
}

// ---- Calls that need the JNI env (made, bound and freed once per object; bound only in `J`) --

fn slow_table() -> Vec<(&'static str, Vec<Native>)> {
    [
        engine_calls(),
        gel_calls(),
        fluid_calls(),
        vec![("oleroma/engine/GelDot", dot_calls())],
        vec![("oleroma/engine/GelMenu", menu_calls())],
        chip_calls(),
        rows_calls(),
        play_calls(),
        frame_calls(),
    ]
    .concat()
}

/// Calls an app may do without: one built before they came has no class for them, and still takes
/// this library (they aren't in [`fingerprint`]); a newer app with an older library finds them not
/// bound, and its class says so.
fn optional_table() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        (
            "oleroma/engine/Work",
            vec![("nRead", "([J)I", f(work::work_read as *const ()))],
        ),
        (
            "oleroma/engine/Restart",
            vec![("nRestart", "(IJ)V", f(restart::restart as *const ()))],
        ),
    ]
}

/// The goo dot whole. Plain natives where a call meets the liquid's thread.
fn dot_calls() -> Vec<Native> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        ("nNew", "(J)J", f(dot::dot_new as *const ())),
        ("nFree", "(J)V", f(dot::dot_free as *const ())),
        (
            "nBind",
            "(JLjava/nio/ByteBuffer;)Z",
            f(dot::dot_bind as *const ()),
        ),
        ("nValues", "(JJ[F)Z", f(dot::dot_values as *const ())),
        ("nBegin", "(JJ)V", f(dot::dot_begin as *const ())),
        ("nShow", "(JJIFFFFIF)I", f(dot::dot_show as *const ())),
        ("nEnd", "(JJ)V", f(dot::dot_end as *const ())),
        ("nGone", "(JJ)V", f(dot::dot_gone as *const ())),
        ("nSignals", "(J[F)V", f(dot::dot_signals as *const ())),
        (
            "nRecord",
            "(J)Ljava/lang/String;",
            f(dot::dot_record as *const ()),
        ),
        (
            "nReadout",
            "(JI)Ljava/lang/String;",
            f(dot::dot_readout as *const ()),
        ),
        (
            "nSnapCurve",
            "([FIF)[F",
            f(dot::dot_snap_curve as *const ()),
        ),
    ]
}

/// An app's menu drawn by the engine. `nDraw` is a plain native: it leaves the list for the menu's
/// thread, which may be at the same place for a moment.
fn menu_calls() -> Vec<Native> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        ("nNew", "(J)J", f(menu::menu_new as *const ())),
        ("nFree", "(J)V", f(menu::menu_free as *const ())),
        (
            "nBind",
            "(JLjava/nio/ByteBuffer;)Z",
            f(menu::menu_bind as *const ()),
        ),
        (
            "nAttach",
            "(JLandroid/view/Surface;II)Ljava/lang/String;",
            f(menu::menu_attach as *const ()),
        ),
        ("nDetach", "(J)V", f(menu::menu_detach as *const ())),
        ("nOutline", "(J[F)V", f(menu::menu_outline as *const ())),
        (
            "nPicture",
            "(JIIILjava/nio/ByteBuffer;)Z",
            f(menu::menu_picture as *const ()),
        ),
        ("nForget", "(JI)V", f(menu::menu_forget as *const ())),
        ("nStart", "(J)I", f(menu::menu_start as *const ())),
        ("nDraw", "(JI)V", f(menu::menu_draw as *const ())),
        (
            "nStatus",
            "(J)Ljava/lang/String;",
            f(menu::menu_status as *const ()),
        ),
    ]
}

/// The engine's own: its look, live tuning and profiles.
fn engine_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        (
            "oleroma/engine/Engine",
            vec![
                (
                    "nLookAgsl",
                    "()Ljava/lang/String;",
                    f(tune::look_agsl as *const ()),
                ),
                ("nLookDome", "([FII)[I", f(tune::look_dome as *const ())),
            ],
        ),
        (
            "oleroma/engine/Tune",
            vec![
                (
                    "nWatch",
                    "(Ljava/lang/String;)V",
                    f(tune::tune_watch as *const ()),
                ),
                ("nGeneration", "()I", f(tune::tune_generation as *const ())),
                (
                    "nStatus",
                    "()Ljava/lang/String;",
                    f(tune::tune_status as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/Profile",
            vec![(
                "nJson",
                "(Ljava/lang/String;)Ljava/lang/String;",
                f(tune::profile_json as *const ()),
            )],
        ),
    ]
}

/// The gel and its liquid: body, trail, physics, taps, feedback, drive, fluid, slosh.
fn gel_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        (
            "oleroma/engine/GelBody",
            vec![
                ("nNew", "()J", f(body::n_new as *const ())),
                ("nFree", "(J)V", f(body::n_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(body::n_bind as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelTrail",
            vec![
                ("nNew", "()J", f(trail::trail_new as *const ())),
                ("nFree", "(J)V", f(trail::trail_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(trail::trail_bind as *const ()),
                ),
                ("nBody", "(J)J", f(trail::trail_body as *const ())),
            ],
        ),
        (
            "oleroma/engine/GelPhysics",
            vec![
                ("nOf", "([I[F)Z", f(trail::physics_of_settings as *const ())),
                (
                    "nOfEngine",
                    "([F[I[F)Z",
                    f(trail::physics_of_engine as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelTaps",
            vec![
                ("nNew", "()J", f(trail::taps_new as *const ())),
                ("nFree", "(J)V", f(trail::taps_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(trail::taps_bind as *const ()),
                ),
                ("nMix", "([III[F[FFFFF)V", f(trail::taps_mix as *const ())),
            ],
        ),
        (
            "oleroma/engine/GelFeedback",
            vec![
                ("nNew", "()J", f(feedback::fb_new as *const ())),
                ("nFree", "(J)V", f(feedback::fb_free as *const ())),
                (
                    "nBindBuffer",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(feedback::fb_bind_buffer as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelDrive",
            vec![
                ("nNew", "()J", f(feedback::drive_new as *const ())),
                ("nFree", "(J)V", f(feedback::drive_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(feedback::drive_bind as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelSlosh",
            vec![
                ("nNew", "(J)J", f(slosh::slosh_new as *const ())),
                ("nFree", "(J)V", f(slosh::slosh_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(slosh::slosh_bind as *const ()),
                ),
            ],
        ),
    ]
}

/// The goo dot's liquid, on the processor or the graphics chip.
fn fluid_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![(
        "oleroma/engine/GelFluid",
        vec![
            ("nNew", "()J", f(fluid::fluid_new as *const ())),
            ("nFree", "(J)V", f(fluid::fluid_free as *const ())),
            (
                "nBind",
                "(JLjava/nio/ByteBuffer;)Z",
                f(fluid::fluid_bind as *const ()),
            ),
            ("nRegion", "(J[Z)V", f(fluid::fluid_region as *const ())),
            // Reads the step's input from the buffer and writes what it gives (and its maps) after it.
            ("nStep", "(J)V", f(fluid::fluid_step as *const ())),
            ("nChip", "(J)V", f(fluid::fluid_chip as *const ())),
            (
                "nMaps",
                "(J[Landroid/hardware/HardwareBuffer;)V",
                f(fluid::fluid_maps as *const ()),
            ),
            ("nValues", "(J[F)Z", f(fluid::fluid_values as *const ())),
            (
                "nIconMask",
                "(JII[B)V",
                f(fluid::fluid_icon_mask as *const ()),
            ),
            (
                "nLook",
                "([FLjava/lang/String;)[F",
                f(fluid::fluid_look as *const ()),
            ),
            (
                "nStatus",
                "(J)Ljava/lang/String;",
                f(fluid::fluid_status as *const ()),
            ),
        ],
    )]
}

/// The goo dot on the graphics chip, and the settings list an app's page shows.
fn chip_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![(
        "oleroma/engine/GelChip",
        vec![
            (
                "nNew",
                "(Ljava/lang/String;)J",
                f(chip::chip_new as *const ()),
            ),
            ("nFree", "(J)V", f(chip::chip_free as *const ())),
            (
                "nBind",
                "(JLjava/nio/ByteBuffer;)Z",
                f(chip::chip_bind as *const ()),
            ),
            (
                "nAttach",
                "(JLandroid/view/Surface;II)Ljava/lang/String;",
                f(chip::chip_attach as *const ()),
            ),
            ("nDetach", "(J)V", f(chip::chip_detach as *const ())),
            (
                "nSet",
                "(JLjava/lang/String;F)Z",
                f(chip::chip_set as *const ()),
            ),
            (
                "nStatus",
                "(J)Ljava/lang/String;",
                f(chip::chip_status as *const ()),
            ),
            (
                "nSettings",
                "(Ljava/lang/String;)Ljava/lang/String;",
                f(chip::chip_settings as *const ()),
            ),
            (
                "nRestore",
                "(Ljava/lang/String;[Ljava/lang/String;[F)Ljava/lang/String;",
                f(chip::chip_restore as *const ()),
            ),
            ("nShown", "([F)[Z", f(chip::chip_shown as *const ())),
            ("nValues", "(J[F)Z", f(chip::chip_values as *const ())),
            ("nPrepare", "(J)V", f(chip::chip_prepare as *const ())),
            (
                "nNotes",
                "([FIF)Ljava/lang/String;",
                f(chip::chip_notes as *const ()),
            ),
            ("nBudget", "([FI[F)Z", f(chip::chip_budget as *const ())),
            (
                "nAppValues",
                "(Ljava/lang/String;[Ljava/lang/String;[F)[F",
                f(chip::chip_app_values as *const ()),
            ),
        ],
    )]
}

/// How an app shows the engine's settings ([`rows`]).
fn rows_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        (
            "oleroma/engine/GelSlider",
            vec![
                ("nStops", "(FFFZ)I", f(rows::slider_stops as *const ())),
                ("nStop", "(FFFZF)I", f(rows::slider_stop as *const ())),
                ("nValue", "(FFFZI)F", f(rows::slider_value as *const ())),
                (
                    "nText",
                    "(FFFZLjava/lang/String;F)Ljava/lang/String;",
                    f(rows::slider_text as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelColour",
            vec![
                (
                    "nLabel",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    f(rows::colour_label as *const ()),
                ),
                (
                    "nOf",
                    "(Ljava/lang/String;[F)I",
                    f(rows::colour_of as *const ()),
                ),
                (
                    "nSet",
                    "(Ljava/lang/String;[F[FI)Z",
                    f(rows::colour_set as *const ()),
                ),
            ],
        ),
    ]
}

/// The app's whole sound ([`play`]): its settings, the vibration's shape, the settings' graph.
fn play_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![(
        "oleroma/engine/GelSound",
        vec![
            ("nNew", "()J", f(play::sound_new as *const ())),
            ("nFree", "(J)V", f(play::sound_free as *const ())),
            (
                "nBind",
                "(JLjava/nio/ByteBuffer;)Z",
                f(play::sound_bind as *const ()),
            ),
            (
                "nSetup",
                "(JLjava/lang/String;)Z",
                f(play::sound_setup as *const ()),
            ),
            (
                "nLook",
                "(JILjava/lang/String;)V",
                f(play::sound_look as *const ()),
            ),
            (
                "nCaptureDir",
                "(JLjava/lang/String;)V",
                f(play::sound_capture_dir as *const ()),
            ),
            ("nPulses", "(JII)[F", f(play::sound_pulses as *const ())),
            ("nWave", "(JII)[S", f(play::sound_wave as *const ())),
            ("nPitch", "(JII)F", f(play::sound_pitch as *const ())),
            (
                "nVibration",
                "(JIIFIZI[F[FF)[I",
                f(play::sound_vibration as *const ()),
            ),
            ("nNote", "(JIIZ)F", f(play::sound_note as *const ())),
            (
                "nNoteName",
                "(F)Ljava/lang/String;",
                f(play::sound_note_name as *const ()),
            ),
            (
                "nScales",
                "(Z)[Ljava/lang/String;",
                f(play::sound_scales as *const ()),
            ),
            (
                "nPresets",
                "()Ljava/lang/String;",
                f(play::sound_presets as *const ()),
            ),
            (
                "nShiftCents",
                "()F",
                f(play::sound_shift_cents as *const ()),
            ),
            ("nPreview", "(JII)V", f(play::sound_preview as *const ())),
            (
                "nAudition",
                "(JLjava/lang/String;IFFZ)Z",
                f(play::sound_audition as *const ()),
            ),
        ],
    )]
}

/// Each frame: the governor, and the gel's look and lamp.
fn frame_calls() -> Vec<(&'static str, Vec<Native>)> {
    let f = |p: *const ()| p as *mut c_void;
    vec![
        (
            "oleroma/engine/GelGovernor",
            vec![
                ("nNew", "()J", f(governor::governor_new as *const ())),
                ("nFree", "(J)V", f(governor::governor_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(governor::governor_bind as *const ()),
                ),
            ],
        ),
        (
            "oleroma/engine/GelFrame",
            vec![
                ("nNew", "()J", f(frame::frame_new as *const ())),
                ("nFree", "(J)V", f(frame::frame_free as *const ())),
                (
                    "nBind",
                    "(JLjava/nio/ByteBuffer;)Z",
                    f(frame::frame_bind as *const ()),
                ),
                ("nLamp", "(IZIIIII[F)Z", f(frame::lamp_of as *const ())),
            ],
        ),
    ]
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
    for (class, calls) in optional_table() {
        let Ok(class) = env.find_class(format!("{class}$J")) else {
            env.exception_clear()?;
            continue;
        };
        let calls: Vec<_> = calls.iter().map(|&(n, s, f)| method(n, s, f)).collect();
        env.register_native_methods(&class, &calls)?;
    }
    Ok(())
}

/// The engine's table ([`engine::link`]), for an app that draws in Rust (Wall): the same library
/// serves it and, through the calls above, Swipely.
#[no_mangle]
pub extern "C" fn engine_api() -> *const engine::link::Api {
    engine::link::api()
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
            let _ = env.exception_describe();
            let _ = env.exception_clear();
            JNI_ERR
        }
    }
}

/// What an engine file and an app must agree on, as one number: every class, name and signature the
/// bridge binds (but [`optional_table`]'s), and all the look needs from the app (its "@host" lines, but for the optional ones).
/// A pushed or downloaded engine runs with the app's own classes and shader, so when this changes,
/// `API` (and `Engine.API` in java/) must go up: the test below says so.
pub fn fingerprint() -> u64 {
    let mut lines: Vec<String> = Vec::new();
    for (class, calls) in fast_table() {
        lines.extend(
            calls
                .iter()
                .map(|(n, s, _, _)| format!("{class} C {n} {s}")),
        );
    }
    for (class, calls) in slow_table() {
        lines.extend(calls.iter().map(|(n, s, _)| format!("{class} J {n} {s}")));
    }
    lines.extend(
        engine::look::AGSL
            .lines()
            .filter_map(|l| l.strip_prefix("// @host "))
            .filter(|l| !l.starts_with("optional "))
            .map(|l| format!("look {}", l.split("  ").next().unwrap_or(l))),
    );
    lines.sort();
    // FNV-1a, 64 bits.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in lines.join("\n").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    #[test]
    fn api_goes_up_when_the_calls_change() {
        let file = include_str!("../API");
        let line = file.lines().find(|l| !l.starts_with('#')).unwrap_or("");
        let mut words = line.split_whitespace();
        let api: u32 = words
            .next()
            .and_then(|w| w.parse().ok())
            .expect("API: a number first");
        let hash = words.next().unwrap_or("");
        let java = include_str!("../java/oleroma/engine/Engine.java");
        assert!(
            java.contains(&format!("public static final int API = {api};")),
            "Engine.API in java/ must be {api}, as engine/android/API says"
        );
        assert_eq!(
            hash,
            format!("{:016x}", super::fingerprint()),
            "the bridge's calls or what the look needs from the app changed: raise the number in engine/android/API and Engine.API, \
             and put this hash next to it"
        );
    }
}
