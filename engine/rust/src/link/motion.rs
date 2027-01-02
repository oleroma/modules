//! What else of the engine moves an app's frame: the tab's trail with its gel body
//! ([`crate::trail::GooTrail`]) and the frame-rate governor ([`crate::governor::Governor`]), as
//! the engine in use has them.

use super::tools::{level_name, put_mode, read_mode, read_vals, Values};
use super::{no_call, Part, Serve};
use crate::body::GelBody;
use crate::frame::quality::rim_lobes_of;
use crate::governor::{Base, Governor, Mode, Step};
use crate::host::settings::S;
use crate::host::{gel, perf};
use crate::pack::{self, fields, Fields, Pack};
use crate::physics::{GooPhysics, Settings};
use crate::trail::GooTrail;

/// The most lobes a body's rim rings in; a level may say fewer ([`Plan::lobes`]).
pub const RIM_LOBES: i32 = 4;

/// Where the trail is, in items, and how it's squashed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub head: f32,
    pub tail: f32,
    /// Which way it last went: below 0 back.
    pub way: f32,
    /// How much narrower it's drawn at each side as it lands, in radii.
    pub pinch: f32,
    /// Whether it still moves or rings.
    pub moving: bool,
    /// How far on from the item it goes to ([`Stride::to`]) the head and the tail are, in items.
    pub head_by: f32,
    pub tail_by: f32,
    /// Its rim's lobes (Rim wobble), shares of its radius: three along the way it goes and a
    /// quarter of a lobe round, and four ([`Pose::rim_at`]).
    pub rim3x: f32,
    pub rim3y: f32,
    pub rim4x: f32,
    pub rim4y: f32,
    /// Its size, per its own: breathing, and so much smaller that its lobes keep its area.
    pub size: f32,
}

fields!(Pose {
    f head, f tail, f way, f pinch, b moving, f head_by, f tail_by, f rim3x, f rim3y, f rim4x,
    f rim4y, f size,
});

impl Pose {
    /// How many times as far from its middle the edge lies in direction `angle` (radians from the
    /// row's own, clockwise down the screen), as its rim wobbles and it breathes: multiply each
    /// point of the outline by it. 1 at rest. For a round body; one of any shape is bent by
    /// [`Pose::bend`].
    pub fn rim_at(&self, angle: f32) -> f32 {
        let (s3, c3) = (3.0 * angle).sin_cos();
        let (s4, c4) = (4.0 * angle).sin_cos();
        let lobes = self.rim3x * c3 + self.rim3y * s3 + self.rim4x * c4 + self.rim4y * s4;
        // (Before its first step there is no size yet.)
        let size = if self.size > 0.0 { self.size } else { 1.0 };
        size * (1.0 + lobes)
    }

    /// Bends `outline` (points from the body's middle, closed, either way round) as its rim wobbles
    /// and it breathes. The lobes go by the way along the edge, not by the angle from the middle: on
    /// a wide body the angle sweeps past nearly all at once over the middle of a long side, which
    /// creased it there. On a circle it comes to [`Pose::rim_at`].
    pub fn bend(&self, outline: &mut [(f32, f32)]) {
        let n = outline.len();
        let next = |k: usize| outline[(k + 1) % n];
        let (mut way, mut area, mut start) = (0.0f32, 0.0f32, None);
        let mut ways = Vec::with_capacity(n);
        for (k, &(ax, ay)) in outline.iter().enumerate() {
            let (bx, by) = next(k);
            let len = (bx - ax).hypot(by - ay);
            ways.push(way);
            area += ax * by - bx * ay;
            // Where the edge crosses the row ahead of the middle, as far ahead as it does.
            if (ay < 0.0) != (by < 0.0) {
                let t = ay / (ay - by);
                let x = ax + (bx - ax) * t;
                if start.is_none_or(|(most, _)| x > most) {
                    start = Some((x, way + len * t));
                }
            }
            way += len;
        }
        let (Some((_, from)), true) = (start, way > 0.0) else {
            return;
        };
        let turn = std::f32::consts::TAU.copysign(area) / way;
        for (p, w) in outline.iter_mut().zip(ways) {
            let by = self.rim_at((w - from) * turn);
            *p = (p.0 * by, p.1 * by);
        }
    }
}

/// One step of the trail towards item `to`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stride {
    /// Any number: items before the first are below 0.
    pub to: i64,
    /// The clock, ms, from whenever the app likes.
    pub now: i64,
    /// How fast the finger moves along the row, items a second (NaN: a plain snap).
    pub speed: f32,
    pub lobes: i32,
    /// The liquid's push on the body since the last step: how fast it flows along the row and
    /// how it moves at the walls (radii a second), over `dt` s, an item `per_item` radii long.
    pub pushed: bool,
    pub along: f32,
    pub flat: f32,
    pub per_item: f32,
    pub dt: f32,
}

fields!(Stride {
    l to, l now, f speed, i lobes, b pushed, f along, f flat, f per_item, f dt,
});

/// What the governor lets a frame spend, from the level the settings and the power mode give.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan {
    /// Frames a second to draw at, and the work a frame may take, ms.
    pub fps: i32,
    pub budget_ms: f32,
    /// The grid's cells across a dot (5.2 ripples), the liquid's steps a second, the share of
    /// sparkles and the lobes a body's rim rings in (by the level: 2 at Battery, 3 at Balanced,
    /// 4 at Smooth).
    pub cells: i32,
    pub steps: i32,
    pub sparkles: f32,
    pub lobes: i32,
    /// Which rung of its ladder that is, from the top, and how the last frames' work averages, ms.
    pub rung: i32,
    pub work_ms: f32,
    /// The level's own frame rate, and the Cell size, px: a liquid's own as it is now, with
    /// Bigger cells when slow counted in.
    pub level_fps: i32,
    pub detail: f32,
    /// The rate to draw at right now: `fps`, or slower while the liquid only drifts
    /// ([`perf::draw_fps`]). Only a liquid's own plan knows ([`super::liquid::Shot::plan`]); the
    /// governor alone says `fps`.
    pub draw_fps: i32,
}

fields!(Plan {
    i fps, f budget_ms, i cells, i steps, f sparkles, i lobes, i rung, f work_ms, i level_fps,
    f detail, i draw_fps,
});

// ---------------------------------------------------------------------------------------------
// The engine's side.

#[derive(Default)]
pub(super) struct ServedTrail {
    trail: GooTrail,
    /// The gel body the settings make, and how much it stretches and flattens (Softness).
    body: Option<GooPhysics>,
    squash: f32,
    /// Where the trail's own numbers start since it was last forgotten: the first item it went to
    /// and when, which are its [`ServedTrail::HOME`] and 1 ms (to the trail itself an item below 0
    /// is none, and a clock at 0 not started).
    from: Option<(i64, i64)>,
    /// The liquid's push on the rim's lobes and size since the last step ([`Trail::push_rim`]).
    rim: [f32; 5],
}

impl Serve for ServedTrail {
    fn call(&mut self, verb: &str, input: &[u8], out: &mut Pack) -> Result<(), String> {
        let mut s = Stride::default();
        let (mut vals, mut reset) = (None, false);
        pack::read(input, |n, v| match n {
            "settings" => vals = Some(v.bytes()),
            "reset" => reset = true,
            "rim" => pack::copy_f32s(&mut self.rim, &v),
            _ => {
                s.take(n, &v);
            }
        })?;
        if let Some(vals) = vals {
            let vals = read_vals(vals)?;
            self.body = gel::physics(&vals, &Settings::default());
            self.squash = vals[S::GEL_SOFTNESS as usize] / 100.0;
        }
        if reset {
            self.trail.reset();
            (self.from, self.rim) = (None, [0.0; 5]);
        }
        match verb {
            "set" => Ok(()),
            "step" => {
                self.step(&s).put(out, "");
                Ok(())
            }
            _ => no_call(verb),
        }
    }
}

impl ServedTrail {
    /// The first item's number in the trail itself: as many as anyone goes back stay above 0.
    const HOME: i64 = 1000;

    fn step(&mut self, s: &Stride) -> Pose {
        if let Some(body) = self.body.as_ref().filter(|_| s.pushed) {
            let [a, b, c, d, e] = std::mem::take(&mut self.rim);
            let push = [a, b, c, d, e, s.flat];
            self.trail
                .liquid_push(body, s.along, s.per_item, Some(&push), 0.0, s.dt, s.lobes);
        }
        let (item, began) = *self.from.get_or_insert((s.to, s.now));
        let (to, now) = (s.to - item + Self::HOME, s.now - began + 1);
        let moving = self
            .trail
            .step(to as i32, now, self.body.as_ref(), s.speed, s.lobes);
        let flat = GelBody::limit(
            self.trail.body.flat(),
            GooTrail::FLAT_KNEE,
            GooTrail::FLAT_TOP,
        );
        let t = &self.trail;
        let (head_by, tail_by) = (t.head() - to as f32, t.tail() - to as f32);
        Pose {
            head: s.to as f32 + head_by,
            tail: s.to as f32 + tail_by,
            way: t.direction(),
            pinch: self.squash * GooTrail::FLATTEN * flat,
            moving,
            head_by,
            tail_by,
            rim3x: t.rim3x(),
            rim3y: t.rim3y(),
            rim4x: t.rim4x(),
            rim4y: t.rim4y(),
            size: t.bounce() * t.rim_size(),
        }
    }
}

#[derive(Default)]
pub(super) struct ServedGovernor {
    vals: Vec<f32>,
    mode: Option<Mode>,
    hz: i32,
    gov: Option<Governor>,
    /// What it was last set to.
    set: Option<(perf::Budget, i32, Base)>,
}

impl Serve for ServedGovernor {
    fn call(&mut self, verb: &str, input: &[u8], out: &mut Pack) -> Result<(), String> {
        let (mut vals, mut frame) = (None, None);
        pack::read(input, |n, v| match n {
            "settings" => vals = Some(v.bytes()),
            "mode" => self.mode = Some(read_mode(&v)),
            "hz" => self.hz = v.i64().unwrap_or(60) as i32,
            "frame" => frame = v.f32s().collect::<Vec<f32>>().try_into().ok(),
            _ => {}
        })?;
        if let Some(vals) = vals {
            self.vals = read_vals(vals)?;
        }
        match verb {
            "set" => Ok(()),
            "plan" => {
                self.plan(frame, out);
                Ok(())
            }
            _ => no_call(verb),
        }
    }
}

impl ServedGovernor {
    /// Judges the last frame, if one is told (its work and the time since the one before, ms), and
    /// says what the next may spend.
    fn plan(&mut self, frame: Option<[f32; 2]>, out: &mut Pack) {
        if self.vals.is_empty() {
            return;
        }
        let level = perf::Level::of(&self.vals, self.mode.unwrap_or(Mode::Normal));
        let budget = perf::budget(&self.vals, level);
        let base = Base {
            liquid_cells: budget.dot_cells(perf::DOT_R),
            liquid_hz: budget.steps,
            sparkles: budget.sparkles,
            rim_lobes: rim_lobes_of(level.quality_mode()),
        };
        let (mode, set) = (Mode::Custom(budget.fps), (budget, self.hz, base));
        let gov = self
            .gov
            .get_or_insert_with(|| Governor::new(mode, self.hz, base));
        gov.may_brake(self.vals[S::BRAKE as usize] > 0.5);
        if self.set != Some(set) {
            gov.set(mode, self.hz, base);
            self.set = Some(set);
        }
        let step = frame.map_or(Step::Stay, |[work, gap]| gov.frame(work, gap));
        let p = gov.plan();
        Plan {
            fps: p.fps,
            budget_ms: p.budget_ms(),
            cells: p.liquid_cells,
            steps: p.liquid_hz,
            sparkles: p.sparkles,
            lobes: p.rim_lobes,
            rung: gov.rung() as i32,
            work_ms: gov.averages().0,
            level_fps: budget.fps,
            detail: budget.detail,
            draw_fps: p.fps,
        }
        .put(out, "");
        let stepped = match step {
            Step::Stay => 0,
            Step::Down => -1,
            Step::Up => 1,
        };
        out.i("", "stepped", stepped);
        out.text("", "level", &level_name(level));
    }
}

// ---------------------------------------------------------------------------------------------
// The app's side.

/// The trail of a tab going from item to item.
pub struct Trail {
    part: Part,
    settings: Option<Values>,
    pub pose: Pose,
}

impl Default for Trail {
    fn default() -> Self {
        Trail {
            part: Part::new("trail"),
            settings: None,
            pose: Pose::default(),
        }
    }
}

impl Trail {
    /// The settings its gel body is made of (the Gel body group, and the liquid's Viscosity,
    /// Gravity and Skin › Tightness).
    pub fn set(&mut self, vals: &Values) {
        if self.settings.as_ref() != Some(vals) {
            self.part.keep("settings", |p| p.settings(vals));
            self.settings = Some(vals.clone());
        }
    }

    /// Forgets the motion: the next step puts it straight where it belongs.
    pub fn reset(&mut self) {
        self.part.tell(|p| p.b("", "reset", true));
    }

    /// The liquid's push on its rim's lobes and size, for the next step that is `pushed`
    /// ([`super::liquid::Seen::rim`]): left out, the lobes ring from the tab's own moving alone.
    pub fn push_rim(&mut self, rim: &[f32; 5]) {
        self.part.tell(|p| p.fs("", "rim", rim));
    }

    /// Moves on as `s` says.
    pub fn step(&mut self, s: &Stride) {
        self.part.tell(|p| s.put(p, ""));
        let pose = &mut self.pose;
        self.part.ask("step", |n, v| {
            pose.take(n, &v);
        });
    }
}

/// The frame-rate governor.
pub struct Pace {
    part: Part,
    settings: Option<(Values, Mode, i32)>,
    plan: Plan,
    /// The Performance level the settings and the power mode give.
    pub level: String,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            part: Part::new("governor"),
            settings: None,
            plan: Plan {
                fps: 60,
                budget_ms: 14.0,
                steps: 60,
                lobes: RIM_LOBES,
                ..Plan::default()
            },
            level: String::new(),
        }
    }
}

impl Pace {
    /// The settings, the system's power mode and the screen's rate, Hz, as they are now.
    pub fn set(&mut self, vals: &Values, mode: Mode, hz: i32) {
        let now = (vals.clone(), mode, hz);
        if self.settings.as_ref() == Some(&now) && !self.part.stale() {
            return;
        }
        self.part.keep("settings", |p| p.settings(vals));
        self.part.keep("mode", |p| put_mode(mode, p));
        self.part.keep("hz", |p| p.i("", "hz", i64::from(hz)));
        self.settings = Some(now);
        self.ask();
    }

    /// A frame ended: its work took `work_ms` and it came `gap_ms` after the one before.
    /// Whether the plan stepped down, up or stayed.
    pub fn frame(&mut self, work_ms: f32, gap_ms: f32) -> Step {
        self.part.tell(|p| p.fs("", "frame", &[work_ms, gap_ms]));
        self.ask()
    }

    pub fn plan(&self) -> Plan {
        self.plan
    }

    fn ask(&mut self) -> Step {
        let (plan, level) = (&mut self.plan, &mut self.level);
        let mut step = Step::Stay;
        self.part.ask("plan", |n, v| match n {
            "level" => *level = v.text(),
            "stepped" => {
                step = match v.i64().unwrap_or(0) {
                    0 => Step::Stay,
                    1 => Step::Up,
                    _ => Step::Down,
                }
            }
            _ => {
                plan.take(n, &v);
            }
        });
        step
    }
}
