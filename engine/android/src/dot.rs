//! `oleroma.engine.GelDot`: the goo dot whole ([`engine::dot`]). The app's thread says each frame where
//! the finger and the dot are; the liquid is stepped on a thread of the dot's own, so no frame waits
//! for it (but the first of a swipe, a moment, which would show the last swipe's liquid). The two meet
//! at the [`Link`].

use crate::chip::string;
use crate::fluid::{self, values_of};
use crate::io::{free, new, obj, Io};
use crate::play;
use crate::trail::Trail;
use engine::body::GelBody;
use engine::dot::{Ask, GooDot, Now, Read, Shown};
use engine::feedback::{signal, Event, Feedback};
use engine::fluid::FluidInput;
use engine::governor::Mode;
use engine::host::pace::Pace;
use engine::host::settings::S;
use engine::menu::goo;
use engine::menu::list::Type;
use engine::trail::Placed;
use jni::objects::{JByteBuffer, JClass, JFloatArray};
use jni::sys::{jboolean, jfloatArray, jint, jlong, jstring};
use jni::JNIEnv;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What Java reads (GelDot.java's slots).
mod out {
    pub const STATE: usize = 0;
    pub const LIVE: usize = 1;
    pub const ENERGY: usize = 2;
    /// Its surface's flow and slip (x, y each), in surface sizes a second, its spin.
    pub const FLOW: usize = 3;
    pub const SLIP: usize = 5;
    pub const SPIN: usize = 7;
    /// How hard its body rings.
    pub const RING: usize = 8;
    /// The finger: items a second along the row, px a second (x, y), on the screen or not.
    pub const ITEMS: usize = 9;
    pub const FINGER: usize = 10;
    pub const DOWN: usize = 12;
    /// What the level it runs at spends now, as the governor has it.
    pub const FPS: usize = 13;
    pub const LIQUID_HZ: usize = 14;
    pub const CELLS: usize = 15;
    pub const SPARKLES: usize = 16;
    pub const RIM_LOBES: usize = 17;
    pub const IDLE_FPS: usize = 18;
    pub const RUNG: usize = 19;
    /// The liquid's work for the last frame, ms, and the steps it ever took.
    pub const WORK_MS: usize = 20;
    pub const STEPS: usize = 21;
    pub const N: usize = 22;
}

/// The longest a swipe's first frame waits for its liquid's first step.
const FIRST_WAIT: Duration = Duration::from_millis(20);
/// The most steps the liquid's thread catches up on.
const MOST_STEPS: usize = 2;

/// What the liquid's thread is asked for.
#[derive(Default)]
struct Asked {
    /// The dot as of the last frame, with the ticks no step has read.
    input: FluidInput,
    ask: Ask,
    px_per_dp: f32,
    quit: bool,
}

/// Where the app's thread and the liquid's meet.
#[derive(Default)]
struct Link {
    asked: Mutex<Asked>,
    /// Told when something is asked.
    ask: Condvar,
    read: Mutex<Read>,
    /// Told when the steps asked for are done.
    done: Condvar,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // (A thread that panicked here left whole values behind.)
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Link {
    /// The liquid's thread, until the dot goes.
    fn run(&self, liquid: jlong) {
        let mut i = FluidInput::default();
        loop {
            let idle = |a: &mut Asked| a.ask.steps == 0 && !a.quit;
            let waited = self.ask.wait_while(lock(&self.asked), idle);
            let mut a = waited.unwrap_or_else(|e| e.into_inner());
            if a.quit {
                return;
            }
            i.clone_from(&a.input);
            a.input.tick_n = 0;
            let (ask, px_per_dp) = (std::mem::take(&mut a.ask), a.px_per_dp);
            drop(a);
            self.step(liquid, &mut i, ask, px_per_dp);
        }
    }

    fn step(&self, liquid: jlong, i: &mut FluidInput, ask: Ask, px_per_dp: f32) {
        let start = Instant::now();
        (i.dt, i.slow) = (ask.dt, ask.slow);
        for k in 0..ask.steps {
            (i.fresh, i.forget) = (ask.fresh && k == 0, ask.forget && k == 0);
            fluid::with(liquid, |f| {
                f.flow(i, px_per_dp);
                let (did, surface) = f.did();
                let mut read = lock(&self.read);
                read.take(did, surface);
                read.ready = f.ready();
            });
            i.tick_n = 0;
        }
        lock(&self.read).work_ms = 1e3 * start.elapsed().as_secs_f32();
        self.done.notify_all();
    }
}

pub struct Dot {
    dot: GooDot,
    feedback: Feedback,
    pace: Pace,
    vals: Vec<f32>,
    /// What the liquid did, as of this frame.
    read: Read,
    /// The body that moves the dot, once shown this frame, and how hard it rings.
    body: Option<GelBody>,
    ring: f32,
    /// The goo's events of the frame: the liquid's flakes, then the body's.
    events: Vec<Event>,
    link: Arc<Link>,
    thread: Option<JoinHandle<()>>,
    io: Io<0, { out::N }>,
    frames: Frames,
}

/// Which frame a [`dot_work`] is about: one is told of as the next starts.
#[derive(Default)]
struct Frames {
    /// When the frame it is about began, until it is told of, and the one told of before it.
    begun: Option<i64>,
    told: Option<i64>,
    /// The next one comes by itself at the full rate ([`dot_next`]): it is late when the device is slow.
    paced: bool,
}

impl Drop for Dot {
    fn drop(&mut self) {
        lock(&self.link.asked).quit = true;
        self.link.ask.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// How the app shows the dot, besides where its trail has it.
struct Look {
    kind: Type,
    pull: Option<[f32; 2]>,
    share: f32,
    limit: f32,
    pour: i32,
    px_per_dp: f32,
}

impl Look {
    /// The dot where `p` has it, as the liquid takes it, `over_s` after the last frame.
    fn shown(&self, p: &Placed, over_s: f32) -> Shown {
        let dot = goo::Dot {
            kind: self.kind,
            head: p.head,
            squash: p.squash,
            angle: p.angle,
            rim: p.rim,
            tail: p.tail,
            pull: self.pull,
            share: self.share,
            limit: self.limit,
        };
        let mut s = Shown {
            head: p.head,
            shape: match self.kind {
                Type::Box => 1,
                Type::Squircle => 2,
                Type::Mask => 3,
                _ => 0,
            },
            squash: p.squash,
            angle: p.angle,
            rim: dot.rim_on_screen(),
            pour: self.pour,
            moved: p.moved,
            over_s,
            ..Default::default()
        };
        for (to, part) in s.parts.iter_mut().zip(dot.parts()) {
            *to = part;
            s.part_n += 1;
        }
        s
    }
}

impl Dot {
    fn new(liquid: jlong) -> Option<Dot> {
        // (The engine's own settings for it until the app gives its.)
        let vals = fluid::with(liquid, |f| f.values())?;
        let link = Arc::<Link>::default();
        let theirs = link.clone();
        let thread = std::thread::Builder::new()
            .name("goo-liquid".into())
            .spawn(move || theirs.run(liquid))
            .ok()?;
        let mut pace = Pace::default();
        pace.restart(&vals);
        // (A swipe is one run, its rests in it: `gone` ends it.)
        pace.record.through_rests = true;
        let mut dot = GooDot::default();
        dot.quality = pace.dot_quality(&vals);
        Some(Dot {
            dot,
            feedback: Feedback::new(),
            pace,
            vals,
            read: Read::default(),
            body: None,
            ring: 0.0,
            events: Vec::with_capacity(32),
            link,
            thread: Some(thread),
            io: Io::default(),
            frames: Frames::default(),
        })
    }

    /// A new frame at `now`, ms: nothing shown in it yet.
    fn begin(&mut self, now: i64) {
        self.feedback.begin_frame(now);
        self.frames.begun = Some(now);
        self.body = None;
        self.events.clear();
        self.pace.follow(&self.vals);
        self.dot.quality = self.pace.dot_quality(&self.vals);
        let mut theirs = lock(&self.link.read);
        let flakes = std::mem::take(&mut theirs.flakes);
        self.read.clone_from(&theirs);
        drop(theirs);
        for (kind, size, way) in flakes {
            self.events.push(Event {
                kind,
                time_ms: now,
                size,
                way,
            });
        }
    }

    /// The dot on `trail` (the app's number for it `rides`), looking as `look` says: its liquid pushes
    /// the trail's body back, and is stepped as it is due.
    fn show(&mut self, trail: &mut Trail, rides: u64, look: &Look) {
        if self.body.is_some() {
            // (Another dot's: one liquid, one dot a frame.)
            return;
        }
        let now = self.feedback.frame_ms();
        let dt_s = self.feedback.dt_ms() / 1000.0;
        let rests = trail.rests();
        let (t, placed, physics) = trail.now();
        let mut want_push = false;
        if let Some(p) = physics.filter(|_| !rests) {
            want_push = self.dot.pushes(p) && p.squash > 0.0;
            let surface = engine::pushes::UNIT * look.px_per_dp;
            self.dot
                .push_back(t, p, placed, &self.read, surface, (now, dt_s));
        }
        let shown = look.shown(placed, t.step_ms() / 1000.0);
        self.feedback.bind(rides);
        self.feedback.dot_x = placed.head[0];
        self.ring = Feedback::snap_level(Some(&t.body));
        self.body = Some(t.body.clone());
        let finger = &self.feedback.finger;
        let at = Now {
            ms: now,
            id: self.feedback.frame_id(),
            ring: self.ring,
            finger: if finger.down() { finger.speed() } else { 0.0 },
            drifts: self.vals[S::DRIFT as usize] > 0.0,
            rings: finger.down() && engine::host::rings(&self.vals),
        };
        let mut a = lock(&self.link.asked);
        a.input.want_push = want_push;
        let ask = self.dot.frame(&shown, rides, &self.read, at, &mut a.input);
        a.px_per_dp = look.px_per_dp;
        let due = a.ask;
        a.ask = Ask {
            steps: (due.steps + ask.steps).min(MOST_STEPS),
            fresh: due.fresh || ask.fresh,
            forget: due.forget || ask.forget,
            ..if ask.steps > 0 { ask } else { due }
        };
        let wanted = a.ask.steps > 0;
        drop(a);
        if wanted {
            self.link.ask.notify_all();
        }
        if ask.fresh {
            // The flakes were the last swipe's.
            self.events.clear();
            self.first();
        }
    }

    /// Waits for a swipe's first step.
    fn first(&mut self) {
        let was = self.read.steps;
        let read = lock(&self.link.read);
        let waits = |r: &mut Read| r.steps == was;
        let waited = self.link.done.wait_timeout_while(read, FIRST_WAIT, waits);
        let (read, _) = waited.unwrap_or_else(|e| e.into_inner());
        self.read.clone_from(&read);
        self.read.flakes.clear();
    }

    /// The frame is drawn: what the dot did, to the player behind `sound`.
    fn end(&mut self, sound: jlong) {
        let r = &self.read;
        let live = self.dot.live(self.feedback.frame_ms());
        let k = if live { 1.0 } else { 0.0 };
        let (flow, side) = engine::play::flowing((k * r.flow[0], k * r.flow[1]));
        let churn = |x: f32| k * engine::play::churn(x);
        let (eddies, shear) = (churn(r.curl), churn(r.shear));
        let (energy, spin) = (k * r.energy, k * r.spin);
        self.feedback
            .end_frame(self.body.as_ref(), energy, flow, spin, side, eddies, shear);
        self.events.extend(self.feedback.take_events());
        let at = self.feedback.frame_ms();
        play::sound_goo(sound, self.feedback.signals(), at, &self.events);
        self.events.clear();
    }

    /// The menu is gone: its next frame is a new swipe's.
    fn gone(&mut self, sound: jlong) {
        self.feedback.sleep();
        self.feedback.take_events().for_each(drop);
        self.events.clear();
        self.dot.restart();
        self.pace.record.end();
        self.frames = Frames::default();
        (self.body, self.ring) = (None, 0.0);
        let mut a = lock(&self.link.asked);
        (a.ask, a.input.tick_n) = (Ask::default(), 0);
        drop(a);
        play::sound_gone(sound);
    }

    fn publish(&mut self) {
        let live = self.dot.live(self.feedback.frame_ms());
        let (r, q, f) = (&self.read, &self.dot.quality, &self.feedback);
        let plan = self.pace.governor().plan();
        let Some(s) = self.io.out() else { return };
        let k = if live { 1.0 } else { 0.0 };
        s[out::STATE] = self.dot.state() as f32;
        s[out::LIVE] = k;
        s[out::ENERGY] = k * r.energy;
        for a in 0..2 {
            s[out::FLOW + a] = k * r.flow[a];
            s[out::SLIP + a] = k * r.slip[a];
        }
        s[out::SPIN] = k * r.spin;
        s[out::RING] = self.ring;
        s[out::ITEMS] = f.finger_items();
        s[out::FINGER] = f.finger.vx();
        s[out::FINGER + 1] = f.finger.vy();
        s[out::DOWN] = if f.finger.down() { 1.0 } else { 0.0 };
        s[out::FPS] = plan.fps as f32;
        s[out::LIQUID_HZ] = q.liquid_hz as f32;
        s[out::CELLS] = q.liquid_cells as f32;
        s[out::SPARKLES] = q.sparkles;
        s[out::RIM_LOBES] = q.rim_lobes as f32;
        s[out::IDLE_FPS] = q.idle_fps as f32;
        s[out::RUNG] = self.pace.governor().rung() as f32;
        s[out::WORK_MS] = r.work_ms;
        s[out::STEPS] = r.steps as f32;
    }
}

fn with<R: Default>(h: jlong, f: impl FnOnce(&mut Dot) -> R) -> R {
    let Some(t) = obj::<Dot>(h) else {
        return R::default();
    };
    let r = f(t);
    t.publish();
    r
}

pub extern "system" fn dot_new(_env: JNIEnv, _c: JClass, liquid: jlong) -> jlong {
    Dot::new(liquid).map_or(0, new)
}

pub extern "system" fn dot_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Dot>(h)
}

pub extern "system" fn dot_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    with(h, |t| t.io.bind(&env, &buf)) as jboolean
}

/// The app's settings, the dot's and its liquid's from now on. False: not those settings.
pub extern "system" fn dot_values(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    liquid: jlong,
    vals: JFloatArray,
) -> jboolean {
    let Some(v) = values_of(&env, &vals) else {
        return 0;
    };
    fluid::with(liquid, |f| f.give(v.clone()));
    with(h, |t| {
        t.vals = v;
        t.pace.follow(&t.vals);
        true
    }) as jboolean
}

pub fn dot_power(h: jlong, mode: jint, screen_hz: jint) {
    with(h, |t| {
        t.pace.set_power(&t.vals, Mode::of(mode, 60), screen_hz)
    })
}

/// A frame that moves by itself ended: the app's thread worked `work_ms`, the liquid's beside it, and
/// it came `interval_ms` after the one before.
pub fn dot_work(h: jlong, work_ms: f32, interval_ms: f32) {
    with(h, |t| {
        let work = work_ms.max(t.read.work_ms);
        // (Its own time, not the interval told: what a rest lasted is in the record too.)
        if let Some(at) = t.frames.begun.take() {
            let gap = t.frames.told.replace(at);
            let gap = gap.map_or(f32::NAN, |last| (at - last) as f32);
            t.pace.record(&t.vals, work, gap);
        }
        if t.frames.paced {
            t.pace.pace(&t.vals, work, interval_ms);
        }
    })
}

pub fn dot_finger(h: jlong, at: jlong, x: f32, y: f32) {
    with(h, |t| t.feedback.finger.add(at, x, y))
}

pub fn dot_lift(h: jlong) {
    with(h, |t| t.feedback.finger.reset())
}

/// One item's step along the row, px.
pub fn dot_row(h: jlong, dx: f32, dy: f32) {
    with(h, |t| t.feedback.row_step(dx, dy))
}

pub fn dot_restart(h: jlong) {
    with(h, |t| {
        t.dot.restart();
        t.feedback.restart();
        t.pace.restart(&t.vals);
    })
}

pub extern "system" fn dot_begin(_env: JNIEnv, _c: JClass, h: jlong, now: jlong) {
    with(h, |t| t.begin(now))
}

#[allow(clippy::too_many_arguments)]
pub extern "system" fn dot_show(
    _env: JNIEnv,
    _c: JClass,
    h: jlong,
    trail: jlong,
    kind: jint,
    pull_x: f32,
    pull_y: f32,
    share: f32,
    limit: f32,
    pour: jint,
    px_per_dp: f32,
) -> jint {
    let (Some(trail), rides) = (obj::<Trail>(trail), trail as u64) else {
        return engine::frame::sleep::ASLEEP;
    };
    let look = Look {
        kind: Type::of(kind as f32).unwrap_or(Type::Circle),
        pull: (!pull_x.is_nan() && !pull_y.is_nan()).then_some([pull_x, pull_y]),
        share,
        limit,
        pour,
        px_per_dp: px_per_dp.max(1e-3),
    };
    let state = with(h, |t| {
        t.show(trail, rides, &look);
        t.dot.state()
    });
    trail.publish();
    state
}

pub extern "system" fn dot_end(_env: JNIEnv, _c: JClass, h: jlong, sound: jlong) {
    with(h, |t| t.end(sound))
}

pub extern "system" fn dot_gone(_env: JNIEnv, _c: JClass, h: jlong, sound: jlong) {
    with(h, |t| t.gone(sound))
}

/// How long until the next frame is due, ms; -1: none is. `moving`: something else on the screen still
/// moves by itself.
pub fn dot_next(h: jlong, moving: jboolean) -> f32 {
    let Some(t) = obj::<Dot>(h) else { return -1.0 };
    let (fps, screen) = (t.pace.governor().plan().fps, t.pace.screen_hz());
    let frame = if fps >= screen {
        0.0
    } else {
        1000.0 / fps as f32
    };
    let liquid = t.body.as_ref().and_then(|_| t.dot.next_ms(fps, screen));
    t.frames.paced =
        moving != 0 || liquid.is_some() && t.dot.state() == engine::frame::sleep::AWAKE;
    if moving != 0 {
        return frame;
    }
    liquid.unwrap_or(-1.0)
}

/// One snap's flow, then its energy ([`engine::dot::snap_curve`]), `n` numbers each.
pub extern "system" fn dot_snap_curve(
    env: JNIEnv,
    _c: JClass,
    vals: JFloatArray,
    n: jint,
    ms: f32,
) -> jfloatArray {
    let null = std::ptr::null_mut();
    let Some(v) = values_of(&env, &vals) else {
        return null;
    };
    let (mut flow, stir) = engine::dot::snap_curve(&v, n.clamp(0, 10_000) as usize, ms);
    flow.extend(stir);
    let Ok(a) = env.new_float_array(flow.len() as i32) else {
        return null;
    };
    match env.set_float_array_region(&a, 0, &flow) {
        Ok(()) => a.into_raw(),
        Err(_) => null,
    }
}

/// The record as CSV when there is something new to keep, else null ([`engine::record::Recorder`]).
pub extern "system" fn dot_record(env: JNIEnv, _c: JClass, h: jlong) -> jstring {
    let csv = obj::<Dot>(h).and_then(|t| t.pace.record.take_csv());
    csv.map_or(std::ptr::null_mut(), |s| string(&env, &s))
}

/// A readout in words, `which` as GelDot.java numbers them.
pub extern "system" fn dot_readout(env: JNIEnv, _c: JClass, h: jlong, which: jint) -> jstring {
    let Some(t) = obj::<Dot>(h) else {
        return std::ptr::null_mut();
    };
    let text = match which {
        0 => t.pace.line(&t.vals),
        1 => t.pace.record.line().to_string(),
        2 => t.pace.record.countdown(),
        _ => t.pace.record.summary(),
    };
    string(&env, &text)
}

/// The signals as the last frame's end gave them, for a readout.
pub extern "system" fn dot_signals(env: JNIEnv, _c: JClass, h: jlong, to: JFloatArray) {
    if let Some(t) = obj::<Dot>(h) {
        let n = env.get_array_length(&to).unwrap_or(0).max(0) as usize;
        let s = &t.feedback.signals()[..n.min(signal::N)];
        let _ = env.set_float_array_region(&to, 0, s);
    }
}
