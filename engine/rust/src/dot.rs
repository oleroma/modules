//! The goo dot, run: everything between how the app shows it and its liquid. Each frame the app says
//! where the dot is and what its body did ([`GooDot::frame`]); this works out how many steps its liquid
//! is due, what each reads, what the liquid does back to the body, what the sound gets, and whether
//! the next frame is due at once, at the idle rate or not at all.
//!
//! Plain state on the app's thread: the liquid is stepped on another ([`Ask`] goes there, [`Read`]
//! comes back), and nothing here waits for it. Port of swipely's `FluidSim`, `StepClock` and
//! `GooPass.sleepOf`, and the joining in its `MenuModel` and `FeedbackEngine`.

use crate::feedback::BodyDrive;
use crate::fluid::{FluidCore, FluidInput, FluidOutput};
use crate::frame::quality::{AnimQuality, SCREEN};
use crate::frame::sleep::{self, EngineSleep, ASLEEP, AWAKE, IDLE};
use crate::physics::GooPhysics;
use crate::slosh::Slosh;
use crate::trail::{GooTrail, Placed};

/// How many steps of the liquid are due each frame, and how long each is.
///
/// It steps at the liquid rate in steps of one length, and slower while it is calm and nothing pushes
/// it: half, then a quarter, never under [`CALM_HZ`](Self::CALM_HZ). Whatever moves it steps it at its
/// full rate that same frame, and for [`BUSY_MS`](Self::BUSY_MS) after. At the screen's own rate it
/// steps once a frame by the frame's time. It catches up at most one step; time past that is dropped.
#[derive(Clone, Debug, Default)]
pub struct StepClock {
    /// Time owed to the next step, s.
    owed: f32,
    /// When anything last moved the liquid, ms.
    busy_at: Option<i64>,
    /// This frame's steps (0 to 2), each one's length, s, and how many times its usual length that is.
    pub steps: usize,
    pub step_s: f32,
    pub slow: f32,
}

impl StepClock {
    /// The liquid's fastest flow, radii a second, under which it steps at half its rate, and a quarter.
    const CALM_TOP: f32 = 0.35;
    const STILL_TOP: f32 = 0.12;
    /// A calm liquid's slowest rate, steps a second (never above its own rate).
    pub const CALM_HZ: f32 = 20.0;
    pub const BUSY_MS: i64 = 250;
    /// A frame's time counts as at least 1 ms and at most 40: longer pauses aren't stepped through.
    const FRAME_MS: (i64, i64) = (1, 40);
    const LEAST_HZ: i32 = 10;
    /// A step is due this much early, s, so a frame's jitter doesn't skip it.
    const SLACK_S: f32 = 0.0015;

    /// The steps due at `now`, ms, `since` ms after the last frame: `fresh`, a new swipe's (one step,
    /// nothing owed); `busy`, something moves the liquid; `top` its fastest flow, radii a second; `hz`
    /// its rate (at [`SCREEN`] or more: every frame).
    pub fn tick(&mut self, now: i64, since: i64, fresh: bool, busy: bool, top: f32, hz: i32) {
        if busy {
            self.busy_at = Some(now);
        }
        let frame = since.clamp(Self::FRAME_MS.0, Self::FRAME_MS.1) as f32 / 1000.0;
        let every = hz >= SCREEN;
        let usual = if every {
            frame
        } else {
            1.0 / hz.max(Self::LEAST_HZ) as f32
        };
        self.slow = self.calm(now, top, usual);
        let period = usual * self.slow;
        (self.steps, self.step_s) = (0, period);
        if fresh {
            (self.steps, self.owed) = (1, 0.0);
            if every {
                self.step_s = 1.0 / SCREEN as f32;
            }
            return;
        }
        self.owed += frame;
        if every && self.slow == 1.0 {
            (self.steps, self.step_s) = (1, std::mem::take(&mut self.owed));
            return;
        }
        for _ in 0..2 {
            if self.owed < period - Self::SLACK_S {
                return;
            }
            self.owed -= period;
            self.steps += 1;
        }
        if self.owed > period {
            self.owed = 0.0;
        }
    }

    /// How many times longer than `usual` a calm liquid's step is.
    fn calm(&self, now: i64, top: f32, usual: f32) -> f32 {
        let busy = self.busy_at.is_some_and(|at| now - at < Self::BUSY_MS);
        if busy || top > Self::CALM_TOP {
            return 1.0;
        }
        let slow = if top <= Self::STILL_TOP { 4.0 } else { 2.0f32 };
        slow.min(1.0 / (Self::CALM_HZ * usual)).max(1.0)
    }
}

/// The goo dot as the app shows it this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    /// Its middle and radius, px, and its shape (the liquid's: 0 round, 1 a rounded square, 2 a
    /// squircle, 3 the icons' mask).
    pub head: [f32; 3],
    pub shape: i32,
    pub squash: f32,
    pub angle: f32,
    /// Its rim's lobes in the screen's axes.
    pub rim: [f32; 4],
    /// What the liquid fills besides its head (its drop, its tail), each from a circle to a circle.
    pub parts: [[f32; 6]; 2],
    pub part_n: usize,
    /// The colour that pours in (ARGB; 0: the liquid's own).
    pub pour: i32,
    /// How far its body went, px, over so many seconds.
    pub moved: [f32; 2],
    pub over_s: f32,
}

/// What the liquid did, as its thread last said.
#[derive(Clone, Debug, Default)]
pub struct Read {
    /// How many steps it took, ever.
    pub steps: u64,
    /// There is a liquid to step, or there never will be one: while its graphics chip is being made
    /// ready there is none yet.
    pub ready: bool,
    /// How far it reaches, radii; how fast its dye still changes, a second; its fastest flow, radii a second.
    pub reach: f32,
    pub unrest: f32,
    pub top: f32,
    /// Its mean swirl and shear, a second.
    pub curl: f32,
    pub shear: f32,
    /// How it moves at the dot's wall, as the rim's shapes moving with it would.
    pub push: [f32; 6],
    /// Its surface: the stir (0..1), flow and slip at the wall (surface sizes a second), and spin.
    pub energy: f32,
    pub flow: [f32; 2],
    pub slip: [f32; 2],
    pub spin: f32,
    /// How long its thread worked for the last frame that stepped it, ms.
    pub work_ms: f32,
    /// Its flakes that flashed or hit the wall since this was last read: the event's kind, size, way.
    pub flakes: Vec<(i32, f32, f32)>,
}

impl Read {
    /// The most flakes kept until the app reads them.
    const FLAKES: usize = 2 * FluidCore::GLINT_EV;

    /// Takes what a step gave: the liquid's `out` and its surface.
    pub fn take(&mut self, out: &FluidOutput, surface: &Slosh) {
        use crate::feedback::event::{GLINT, WALL};
        self.steps += 1;
        (self.reach, self.unrest, self.top) = (out.reach, out.ink_unrest, out.top);
        (self.curl, self.shear, self.push) = (out.curl, out.shear, out.push);
        self.energy = surface.energy;
        self.flow = [surface.flow_x, surface.flow_y];
        self.slip = [surface.slip_x, surface.slip_y];
        self.spin = surface.spin();
        for (kind, ev, n) in [
            (GLINT, &out.glint_ev, out.glint_n),
            (WALL, &out.wall_ev, out.wall_n),
        ] {
            for e in ev.as_chunks::<2>().0.iter().take(n) {
                if self.flakes.len() < Self::FLAKES {
                    self.flakes.push((kind, e[1], e[0]));
                }
            }
        }
    }
}

/// The steps this frame asks the liquid's thread for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    pub steps: usize,
    /// Each one's length, s, and how many times its usual length that is.
    pub dt: f32,
    pub slow: f32,
    /// The dot starts anew, its liquid calm; where it was isn't where it came from.
    pub fresh: bool,
    pub forget: bool,
}

/// The pause before a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pause {
    None,
    /// Long enough to forget where the dot was: its jump is no motion.
    Gap,
    /// A new swipe.
    Fresh,
}

impl Pause {
    const GAP_MS: i64 = 60;
    const FRESH_MS: i64 = 600;

    fn of(since: i64) -> Pause {
        match since {
            ..0 => Pause::Fresh,
            _ if since > Self::FRESH_MS => Pause::Fresh,
            _ if since > Self::GAP_MS => Pause::Gap,
            _ => Pause::None,
        }
    }
}

/// What a frame needs besides the dot itself.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// The frame's time, ms, and its number.
    pub ms: i64,
    pub id: i64,
    /// How hard the dot's body rings ([`GelBody::level`](crate::body::GelBody::level)).
    pub ring: f32,
    /// The finger's speed, px a second (0: none).
    pub finger: f32,
    /// The settings let the liquid drift at rest.
    pub drifts: bool,
    /// Rings spread on its surface round the finger ([`crate::host::rings`]), a still one's too.
    pub rings: bool,
}

/// The goo dot, from frame to frame.
#[derive(Clone, Debug, Default)]
pub struct GooDot {
    clock: StepClock,
    drive: BodyDrive,
    sleep: EngineSleep,
    /// What the level it runs at may spend.
    pub quality: AnimQuality,
    /// The last frame its liquid was asked for, ms, and the dot as it was.
    last: Option<i64>,
    seen: Option<Shown>,
    /// The dot as the sleep last saw it pushed.
    rested: Option<Shown>,
    /// When the liquid last stepped, as read, ms, and how many steps it had taken.
    stepped: Option<i64>,
    steps: u64,
    /// The trail it rides on, by a number of the app's.
    rides: u64,
    state: i32,
}

/// The liquid's reading this old, ms, no longer says how it moves.
const LIVE_MS: i64 = 100;
/// The body faster than this share of a radius a second pushes the liquid.
const BODY_PUSH: f32 = 0.05;
/// The dot moved by more radii than this in a frame jumped.
const JUMP: f32 = 1.2;
/// The liquid reaching this much past its least, radii, still flows.
const REACH_SLACK: f32 = 0.02;

impl GooDot {
    /// Starts afresh: the next frame is a new swipe's.
    pub fn restart(&mut self) {
        *self = GooDot {
            quality: self.quality.clone(),
            ..Default::default()
        };
    }

    /// How it runs as of the last frame: [`AWAKE`], [`IDLE`] (only its liquid drifts) or [`ASLEEP`].
    pub fn state(&self) -> i32 {
        self.state
    }

    /// Whether the liquid stepped lately, at `now` ms: then what it did last still holds.
    pub fn live(&self, now: i64) -> bool {
        self.stepped
            .is_some_and(|at| (0..=LIVE_MS).contains(&(now - at)))
    }

    /// The liquid pushes back on the dot's body, on `trail`, over `dt_s`: as it flows by the dot and
    /// moves at its wall. `surface`: the surface liquid's size on the screen, px.
    pub fn push_back(
        &self,
        trail: &mut GooTrail,
        physics: &GooPhysics,
        placed: &Placed,
        read: &Read,
        surface: f32,
        at: (i64, f32),
    ) {
        let (now, dt_s) = at;
        if !self.pushes(physics) || placed.per_item <= 0.0 || !self.live(now) {
            return;
        }
        let (s, c) = placed.angle.sin_cos();
        let along = (read.slip[0] * c + read.slip[1] * s) * surface / placed.head[2].max(1.0);
        trail.liquid_push(
            physics,
            along,
            placed.per_item,
            Some(&read.push),
            placed.angle,
            dt_s,
            self.quality.rim_lobes,
        );
    }

    /// Whether the liquid pushes the body of `physics` back.
    pub fn pushes(&self, physics: &GooPhysics) -> bool {
        physics.liquid_rim > 0.0 && self.quality.liquid_rim
    }

    /// One frame: the dot as `shown` on trail `rides`, and what its liquid last did. The steps due; the
    /// dot and the body's ticks go into `i`, which keeps the ticks no step has read yet.
    pub fn frame(
        &mut self,
        shown: &Shown,
        rides: u64,
        read: &Read,
        now: Now,
        i: &mut FluidInput,
    ) -> Ask {
        if read.steps != self.steps {
            (self.steps, self.stepped) = (read.steps, Some(now.ms));
        }
        if rides != self.rides {
            // (What another level's body did isn't this liquid's.)
            self.drive.reset();
        }
        let [mx, my] = shown.moved;
        self.drive.move_by(mx, my, shown.over_s, now.id);
        self.state = self.rest(shown, read, now);
        if self.state == ASLEEP {
            self.sleep.skip(now.id);
            return Ask::default();
        }
        if self.sleep.resumes(now.id) {
            // (The frames it slept through were no pause in the swipe.)
            self.last = Some(now.ms - 8);
        }
        let pause = self.last.map_or(Pause::Fresh, |at| Pause::of(now.ms - at));
        let since = self.last.map_or(0, |at| now.ms - at);
        self.last = Some(now.ms);
        let (fresh, forget) = (pause == Pause::Fresh, pause != Pause::None);
        if forget || rides != self.rides {
            self.drive.drop_ticks();
            i.tick_n = 0;
        }
        let busy = fresh || self.busy(shown, rides, read);
        let hz = self.quality.liquid_hz;
        self.clock.tick(now.ms, since, fresh, busy, read.top, hz);
        (self.seen, self.rides) = (Some(*shown), rides);
        self.hand_over(shown, i);
        Ask {
            steps: self.clock.steps,
            dt: self.clock.step_s,
            slow: self.clock.slow,
            fresh,
            forget,
        }
    }

    /// Whether anything but its own flow moves the liquid: then it steps at its full rate.
    fn busy(&self, d: &Shown, rides: u64, read: &Read) -> bool {
        let r = d.head[2].max(1.0);
        let Some(seen) = &self.seen else { return true };
        let gone = (d.head[0] - seen.head[0]).hypot(d.head[1] - seen.head[1]);
        let fast = self.drive.vel_x().abs() + self.drive.vel_y().abs() > BODY_PUSH * r;
        d.part_n > 0
            || d.squash != 0.0
            || d.rim != [0.0; 4]
            || d.pour != seen.pour
            || rides != self.rides
            || gone > JUMP * r
            || fast
            || self.drive.pending() > 0
            || read.reach > FluidCore::MIN_R + REACH_SLACK
    }

    /// The dot as it is now into the liquid's input.
    fn hand_over(&mut self, d: &Shown, i: &mut FluidInput) {
        [i.cx, i.cy, i.r] = d.head;
        (i.shape, i.squash, i.angle, i.rim) = (d.shape, d.squash, d.angle, d.rim);
        i.part_n = d.part_n;
        for (to, from) in i.parts.as_chunks_mut::<6>().0.iter_mut().zip(&d.parts) {
            *to = *from;
        }
        i.ink_color = d.pour;
        i.sparkles = self.quality.sparkles;
        i.cells = self.quality.liquid_cells;
        (i.body_vx, i.body_vy) = (self.drive.vel_x(), self.drive.vel_y());
        let had = i.tick_n;
        i.tick_n = self.drive.take(&mut i.tick_ax, &mut i.tick_ay, had);
        // (The finger is never on the dot: it drags it.)
        (i.finger_x, i.finger_y) = (f32::NAN, f32::NAN);
    }

    /// Whether it is awake, idle or asleep this frame.
    fn rest(&mut self, d: &Shown, read: &Read, now: Now) -> i32 {
        let [x, y, r] = d.head;
        let r = r.max(1.0);
        let fast = self.drive.vel_x().abs() + self.drive.vel_y().abs() > BODY_PUSH * r;
        let mut pushed = !read.ready || now.finger > 0.5 * r || fast || self.drive.pending() > 0;
        pushed |= match &self.rested {
            None => true,
            Some(s) => {
                let spread = |d: &Shown| {
                    let parts = d.parts.iter().take(d.part_n);
                    let round = 2.0 * (d.head[0] + d.head[1]);
                    parts.map(|p| p.iter().sum::<f32>() - round).sum::<f32>()
                };
                (d.squash - s.squash).abs() > 0.01
                    || d.part_n != s.part_n
                    || d.pour != s.pour
                    || (spread(d) - spread(s)).abs() > sleep::MOVED * r
            }
        };
        pushed |= now.rings || self.sleep.moved(x, y, r);
        if pushed {
            self.rested = Some(*d);
        }
        let flow = read.flow[0].abs() + read.flow[1].abs();
        let body = 2.0 * now.ring * now.ring;
        let energy = sleep::energy(body, read.energy, flow, read.top, now.drifts)
            + read.unrest / sleep::INK_REST;
        self.sleep.frame(now.id, now.ms, pushed, energy, now.drifts)
    }

    /// How long until the frame after this one, ms (0: as soon as the screen takes it), at `fps` frames
    /// a second of the screen's `screen_hz`; `None`: nothing moves, so none is due.
    pub fn next_ms(&self, fps: i32, screen_hz: i32) -> Option<f32> {
        let period = |fps: i32, top: i32| if fps >= top { 0.0 } else { 1000.0 / fps as f32 };
        let frame = period(fps.max(1), screen_hz);
        match self.state {
            AWAKE => Some(frame),
            IDLE => Some(frame.max(period(self.quality.idle_fps.max(10), SCREEN))),
            _ => None,
        }
    }
}

/// One snap of the dot, alone, as the settings `vals` (the engine's, in their order) make its surface
/// liquid answer: how fast it flows (0..1 of its most) and how stirred it is (0..1), each `n` times
/// over `ms`, for a settings page's graph. The dot springs 2.4 surface sizes, about as its snap does.
pub fn snap_curve(vals: &[f32], n: usize, ms: f32) -> (Vec<f32>, Vec<f32>) {
    const HZ: f32 = 120.0;
    const FAR: f32 = 2.4;
    const SPRING: f32 = 25.0;
    let (mut flow, mut stir) = (vec![0.0; n], vec![0.0; n]);
    let mut host = crate::host::Host::default();
    if vals.len() != host.vals.len() || n == 0 {
        return (flow, stir);
    }
    host.vals.copy_from_slice(vals);
    let steps = ((ms / 1000.0 * HZ) as usize).clamp(1, 100_000);
    let mut drive = BodyDrive::new();
    let mut i = FluidInput {
        r: 1.0,
        ..Default::default()
    };
    let (mut pos, mut vel, mut k) = (0.0f32, 0.0f32, 0);
    for step in 0..=steps {
        // (A step at rest first.)
        let mut gone = 0.0;
        if step > 0 {
            vel += (SPRING * SPRING * (FAR - pos) - 2.0 * SPRING * vel) / HZ;
            gone = vel / HZ;
            pos += gone;
        }
        drive.move_by(0.0, gone, 1.0 / HZ, step as i64);
        let (mut ax, mut ay) = ([0.0; FluidInput::TICKS], [0.0; FluidInput::TICKS]);
        let n_ticks = drive.take(&mut ax, &mut ay, 0);
        let ticks: Vec<_> = ax.into_iter().zip(ay).take(n_ticks).collect();
        let body = crate::pushes::Body {
            vx: drive.vel_x(),
            vy: drive.vel_y(),
            ticks: &ticks,
        };
        host.push(1.0 / HZ, 1.0, Some(body), None, &mut i);
        let s = host.slosh();
        while k < step * n / steps {
            flow[k] = crate::play::flowing((s.flow_x, s.flow_y)).0;
            stir[k] = s.energy;
            k += 1;
        }
    }
    (flow, stir)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: [f32; 3] = [100.0, 100.0, 20.0];

    struct Run {
        dot: GooDot,
        read: Read,
        input: FluidInput,
        ms: i64,
        id: i64,
        rings: bool,
    }

    impl Run {
        fn new() -> Run {
            let read = Read {
                ready: true,
                reach: FluidCore::MIN_R,
                ..Default::default()
            };
            Run {
                dot: GooDot::default(),
                read,
                input: FluidInput::default(),
                ms: 5_000,
                id: 1,
                rings: false,
            }
        }

        /// A frame `after` ms, its liquid stepped since the last one.
        fn frame(&mut self, after: i64, shown: &Shown) -> Ask {
            self.ms += after;
            self.id += 1;
            let now = Now {
                ms: self.ms,
                id: self.id,
                ring: 0.0,
                finger: 0.0,
                drifts: false,
                rings: self.rings,
            };
            let ask = self.dot.frame(shown, 1, &self.read, now, &mut self.input);
            self.read.steps += ask.steps as u64;
            if ask.steps > 0 {
                self.input.tick_n = 0;
            }
            ask
        }
    }

    fn still() -> Shown {
        Shown {
            head: HEAD,
            over_s: 0.008,
            ..Default::default()
        }
    }

    #[test]
    fn rings_under_a_still_finger_keep_it_awake() {
        let mut r = Run::new();
        r.rings = true;
        for _ in 0..300 {
            r.frame(16, &still());
        }
        assert_eq!(r.dot.state(), AWAKE);
        assert_eq!(r.dot.next_ms(60, 60), Some(0.0));
        r.rings = false;
        for _ in 0..300 {
            r.frame(16, &still());
        }
        assert_eq!(r.dot.next_ms(60, 60), None, "asleep once it lifts");
    }

    #[test]
    fn a_swipes_first_frame_starts_the_liquid_and_a_pause_only_forgets() {
        let mut run = Run::new();
        let first = run.frame(0, &still());
        assert!(first.fresh && first.steps == 1, "{first:?}");
        assert!(!run.frame(8, &still()).forget);
        let gap = run.frame(100, &still());
        assert!(gap.forget && !gap.fresh, "{gap:?}");
        let elsewhere = Shown {
            head: [300.0, 100.0, 20.0],
            ..still()
        };
        assert!(run.frame(700, &elsewhere).fresh);
    }

    #[test]
    fn it_steps_at_its_rate_while_pushed_and_slower_once_calm() {
        let mut run = Run::new();
        run.dot.quality.liquid_hz = 60;
        run.frame(0, &still());
        let mut moving = still();
        let count = |run: &mut Run, moving: &mut Shown, by: f32| {
            (0..125)
                .map(|_| {
                    moving.head[0] += by;
                    moving.moved = [by, 0.0];
                    run.frame(8, moving).steps
                })
                .sum::<usize>()
        };
        let pushed = count(&mut run, &mut moving, 1.0);
        assert!((59..=61).contains(&pushed), "{pushed}");
        // Flowing slowly by itself it is never quite at rest, and steps at 20 a second.
        run.read.top = 0.1;
        count(&mut run, &mut moving, 0.0);
        let calm = count(&mut run, &mut moving, 0.0);
        assert!((19..=21).contains(&calm), "{calm}");
        assert_eq!(run.dot.state(), AWAKE);
    }

    #[test]
    fn it_sleeps_once_nothing_moves_and_wakes_as_the_swipe_goes_on() {
        let mut run = Run::new();
        for _ in 0..60 {
            run.frame(8, &still());
        }
        assert_eq!(run.dot.state(), ASLEEP);
        assert_eq!(run.dot.next_ms(120, 120), None);
        for _ in 0..200 {
            assert_eq!(run.frame(8, &still()).steps, 0);
        }
        // An ink pours: the same liquid goes on, however long it slept.
        let ink = Shown {
            pour: -1,
            ..still()
        };
        let ask = run.frame(8, &ink);
        assert!(!ask.fresh && !ask.forget, "{ask:?}");
        assert_eq!(run.dot.next_ms(60, 120), Some(1000.0 / 60.0));
    }

    #[test]
    fn what_the_body_did_waits_for_a_step() {
        let mut run = Run::new();
        run.dot.quality.liquid_hz = 30;
        run.frame(0, &still());
        let mut d = still();
        let mut kept = 0;
        for k in 0..6 {
            // (Speeding up all the way.)
            let by = k as f32;
            d.head[0] += by;
            d.moved = [by, 0.0];
            d.over_s = 0.017;
            let ask = run.frame(17, &d);
            if ask.steps == 0 {
                kept = kept.max(run.input.tick_n);
            }
        }
        assert!(kept > 0, "no tick kept for the next step");
        assert!(run.input.body_vx > 0.0);
    }

    #[test]
    fn flakes_are_kept_for_the_sound_until_read() {
        let mut out = FluidOutput::default();
        out.glint_ev[..2].copy_from_slice(&[0.5, 0.9]);
        out.glint_n = 1;
        let mut read = Read::default();
        for _ in 0..20 {
            read.take(&out, &Slosh::new(1));
        }
        assert_eq!(read.flakes[0], (crate::feedback::event::GLINT, 0.9, 0.5));
        assert_eq!(read.flakes.len(), Read::FLAKES);
    }

    #[test]
    fn a_snap_stirs_the_liquid_and_it_calms_down() {
        let vals = crate::host::profile::values("swipely").unwrap();
        let (flow, stir) = snap_curve(&vals, 60, 6_000.0);
        let most = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);
        assert!(most(&flow) > 0.1 && most(&flow) <= 1.0, "{flow:?}");
        assert!(most(&stir) > 0.1, "{stir:?}");
        assert!(flow[59] < 0.5 * most(&flow), "{flow:?}");
        assert!(stir[59] < 0.5 * most(&stir), "{stir:?}");
        assert_eq!(snap_curve(&[], 3, 100.0).0, [0.0; 3]);
    }
}
