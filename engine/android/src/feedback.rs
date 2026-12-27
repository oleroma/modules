//! `oleroma.engine.GelFeedback` and `GelDrive`: the frame clock, finger, signals and snap events
//! (swipely's `FeedbackEngine`), and how the goo dot's body moves on screen (`BodyDrive`).

use crate::body::Body;
use crate::io::{free, new, obj, Io};
use engine::feedback::{signal, BodyDrive, Feedback};
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;

// ---- GelFeedback ----

/// Java's feedback buffer: nothing in; out the signals, then these, then the frame's events.
pub const DT: usize = signal::N;
pub const VX: usize = DT + 1;
pub const VY: usize = DT + 2;
pub const SPEED: usize = DT + 3;
pub const ITEMS: usize = DT + 4;
pub const DOWN: usize = DT + 5;
pub const X: usize = DT + 6;
pub const Y: usize = DT + 7;
/// How many events the last end of frame wrote, then each as kind, time (ms after the frame's), size, way.
pub const EVENTS: usize = DT + 8;
pub const EVENT_SLOTS: usize = 8;
const FEEDBACK_OUT: usize = EVENTS + 1 + 4 * EVENT_SLOTS;

pub struct Fb {
    fb: Feedback,
    io: Io<0, FEEDBACK_OUT>,
}

impl Fb {
    fn publish(&mut self) {
        let fb = &mut self.fb;
        let Some(s) = self.io.out() else { return };
        s[..signal::N].copy_from_slice(fb.signals());
        s[DT] = fb.dt_ms();
        s[VX] = fb.finger.vx();
        s[VY] = fb.finger.vy();
        s[SPEED] = fb.finger.speed();
        s[ITEMS] = fb.finger_items();
        s[DOWN] = if fb.finger.down() { 1.0 } else { 0.0 };
        s[X] = fb.finger.x();
        s[Y] = fb.finger.y();
    }

    /// The events written since the last frame's, into the buffer; how many.
    fn events(&mut self) -> jint {
        let now = self.fb.frame_ms();
        let Some(s) = self.io.out() else {
            self.fb.take_events().for_each(drop);
            return 0;
        };
        let mut n = 0;
        for e in self.fb.take_events() {
            if n == EVENT_SLOTS {
                continue;
            }
            let at = EVENTS + 1 + 4 * n;
            s[at] = e.kind as f32;
            s[at + 1] = (e.time_ms - now) as f32;
            s[at + 2] = e.size;
            s[at + 3] = e.way;
            n += 1;
        }
        s[EVENTS] = n as f32;
        n as jint
    }
}

fn with_fb(h: jlong, f: impl FnOnce(&mut Feedback)) {
    if let Some(t) = obj::<Fb>(h) {
        f(&mut t.fb);
        t.publish();
    }
}

pub fn fb_finger(h: jlong, t: jlong, x: f32, y: f32) {
    with_fb(h, |f| f.finger.add(t, x, y))
}

pub fn fb_restart(h: jlong) {
    with_fb(h, |f| f.restart())
}

pub fn fb_lift(h: jlong) {
    with_fb(h, |f| f.finger.reset())
}

pub fn fb_row(h: jlong, dx: f32, dy: f32) {
    with_fb(h, |f| f.row_step(dx, dy))
}

pub fn fb_dot(h: jlong, x: f32) {
    if let Some(t) = obj::<Fb>(h) {
        t.fb.dot_x = x;
    }
}

pub fn fb_begin(h: jlong, now: jlong) {
    with_fb(h, |f| f.begin_frame(now))
}

/// `body` is a GelBody's handle: its id here, and where its values are read at the frame's end.
pub fn fb_bind(h: jlong, body: jlong) {
    if body == 0 {
        return;
    }
    if let Some(t) = obj::<Fb>(h) {
        t.fb.bind(body as u64);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fb_end(
    h: jlong,
    energy: f32,
    flow: f32,
    spin: f32,
    side: f32,
    eddies: f32,
    shear: f32,
) -> jint {
    let Some(t) = obj::<Fb>(h) else { return 0 };
    // The frame's body is one Java bound this frame and still holds (it passes only live handles).
    let b =
        t.fb.frame_body()
            .and_then(|id| obj::<Body>(id as jlong))
            .map(|b| &*b.body());
    t.fb.end_frame(b, energy, flow, spin, side, eddies, shear);
    t.publish();
    t.events()
}

pub fn fb_sleep(h: jlong) -> jint {
    let Some(t) = obj::<Fb>(h) else { return 0 };
    t.fb.sleep();
    t.publish();
    t.events()
}

pub fn fb_frame_ms(h: jlong) -> jlong {
    obj::<Fb>(h).map_or(0, |t| t.fb.frame_ms())
}

pub fn fb_frame_id(h: jlong) -> jlong {
    obj::<Fb>(h).map_or(0, |t| t.fb.frame_id())
}

pub extern "system" fn fb_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Fb {
        fb: Feedback::new(),
        io: Io::default(),
    })
}

pub extern "system" fn fb_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Fb>(h)
}

pub extern "system" fn fb_bind_buffer(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    buf: JByteBuffer,
) -> jboolean {
    let Some(t) = obj::<Fb>(h) else { return 0 };
    if !t.io.bind(&env, &buf) {
        return 0;
    }
    t.publish();
    1
}

// ---- GelDrive ----

/// Java's drive buffer: nothing in; out velocity x, y, ticks pending, the last take's count, and its
/// accelerations (x, y each).
pub const DRIVE_TAKE: usize = 8;
const DRIVE_OUT: usize = 4 + 2 * DRIVE_TAKE;

pub struct Drive {
    drive: BodyDrive,
    io: Io<0, DRIVE_OUT>,
}

impl Drive {
    fn publish(&mut self) {
        let d = &self.drive;
        let Some(s) = self.io.out() else { return };
        s[0] = d.vel_x();
        s[1] = d.vel_y();
        s[2] = d.pending() as f32;
    }
}

fn with_drive(h: jlong, f: impl FnOnce(&mut BodyDrive)) {
    if let Some(t) = obj::<Drive>(h) {
        f(&mut t.drive);
        t.publish();
    }
}

pub fn drive_reset(h: jlong) {
    with_drive(h, |d| d.reset())
}

pub fn drive_move(h: jlong, mx: f32, my: f32, dt: f32, frame: jlong) {
    with_drive(h, |d| d.move_by(mx, my, dt, frame))
}

pub fn drive_drop(h: jlong) {
    with_drive(h, |d| d.drop_ticks())
}

/// Up to `room` (at most [`DRIVE_TAKE`]) waiting ticks into the buffer; how many.
pub fn drive_take(h: jlong, room: jint) -> jint {
    let Some(t) = obj::<Drive>(h) else { return 0 };
    let room = (room.max(0) as usize).min(DRIVE_TAKE);
    let mut xs = [0f32; DRIVE_TAKE];
    let mut ys = [0f32; DRIVE_TAKE];
    let k = t.drive.take(&mut xs[..room], &mut ys[..room], 0);
    t.publish();
    if let Some(s) = t.io.out() {
        s[3] = k as f32;
        for i in 0..k {
            s[4 + 2 * i] = xs[i];
            s[5 + 2 * i] = ys[i];
        }
    }
    k as jint
}

pub fn drive_frame(h: jlong) -> jlong {
    obj::<Drive>(h).map_or(i64::MIN, |t| t.drive.frame())
}

pub extern "system" fn drive_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Drive {
        drive: BodyDrive::new(),
        io: Io::default(),
    })
}

pub extern "system" fn drive_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Drive>(h)
}

pub extern "system" fn drive_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<Drive>(h) else { return 0 };
    if !t.io.bind(&env, &buf) {
        return 0;
    }
    t.publish();
    1
}
