//! The host's pace: how many frames a second the app draws, kept up by the engine's governor
//! (`engine::governor`, the same on the phone and the PC) on what the device manages right now.
//! The app reads the system's power mode and the screen's rate (operating-system calls) and hands
//! them in ([`Host::set_power`]), then hands in each frame's work ([`Host::frame_time`]) and draws
//! at [`Host::fps`]. The governor drops the frame rate first, down to 24; only when even that
//! can't be held does it brake: the liquid's grid one level coarser for the rest of the session
//! ([`Host::braked`]), the liquid itself unchanged (the liquid's settings stay).

use super::perf::{self, Budget, Level};
use super::Host;
use crate::frame::quality::AnimQuality;
use crate::governor::{self, Base, Governor, Mode, Plan, Step};
use crate::record::{self, Recorder, Spent};

/// The grid level the ladder starts from: the governor's finest. Its brake is the level below,
/// which the host turns into a coarser cell by the same ratio.
const TOP: i32 = governor::CELLS[governor::CELLS.len() - 1];

/// Which frames take a step where there are fewer steps a second than frames: the liquid's and a gas's.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Falls {
    /// How far into the wait for the next step, s (below 0 when the last came a little early).
    waited: f32,
}

impl Falls {
    /// Whether the frame `dt` s after the last takes a step, at `steps` and `frames` a second. At or
    /// above the frame rate every frame does, however early or late it comes. Below it, the frame
    /// nearest to when the step falls due takes it, and what it was early or late counts towards the
    /// next, so the steps keep their rate.
    pub(super) fn due(&mut self, steps: f32, frames: f32, dt: f32) -> bool {
        if steps >= frames {
            self.waited = 0.0;
            return true;
        }
        let every = 1.0 / steps.max(1.0);
        self.waited += dt;
        if self.waited + 0.5 * dt < every {
            return false;
        }
        // (Frames slower than the steps leave none to catch up on.)
        self.waited = (self.waited - every).min(0.5 * every);
        true
    }
}

fn base() -> Base {
    Base {
        liquid_cells: TOP,
        liquid_hz: 60,
        sparkles: 1.0,
        rim_lobes: 4,
    }
}

/// The governor's start for a level's budget `b` (its frame rate and liquid steps; the grid from
/// the finest rung, braked from there).
fn base_of(b: &Budget) -> Base {
    Base {
        liquid_cells: TOP,
        liquid_hz: b.steps,
        sparkles: b.sparkles,
        rim_lobes: crate::frame::quality::rim_lobes_of(b.level.quality_mode()),
    }
}

/// The governor at work: the power mode and screen it was told, and the budget it was last set to.
#[derive(Clone, Debug)]
pub struct Pace {
    gov: Governor,
    /// The system's power mode and the screen's rate, as the app last handed them in.
    power: (Mode, i32),
    followed: Option<Budget>,
    /// How the frames went ([`Pace::frame`]).
    pub record: Recorder,
}

impl Default for Pace {
    /// Normal power on a 60 Hz screen, until the app says.
    fn default() -> Self {
        Pace {
            gov: Governor::new(Mode::Normal, 60, base()),
            power: (Mode::Normal, 60),
            followed: None,
            record: Recorder::default(),
        }
    }
}

impl Pace {
    /// A new governor for the power mode and screen it has: nothing learnt.
    pub fn restart(&mut self, vals: &[f32]) {
        let power = self.power;
        *self = Pace::default();
        self.set_power(vals, power.0, power.1);
    }

    /// The system's power mode and the screen's rate ([`Host::set_power`]), the settings `vals`.
    pub fn set_power(&mut self, vals: &[f32], mode: Mode, screen_hz: i32) {
        (self.power, self.followed) = ((mode, screen_hz), None);
        self.follow(vals);
    }

    /// A frame ended ([`Host::frame_time`]), the settings `vals`: [`Pace::record`] and [`Pace::pace`].
    pub fn frame(&mut self, vals: &[f32], work_ms: f32, interval_ms: f32) -> Step {
        self.record(vals, work_ms, interval_ms);
        self.pace(vals, work_ms, interval_ms)
    }

    /// For the governor: a frame that came by itself at the full rate.
    pub fn pace(&mut self, vals: &[f32], work_ms: f32, interval_ms: f32) -> Step {
        self.follow(vals);
        self.gov.frame(work_ms, interval_ms)
    }

    /// For the record: any frame, `gap_ms` after the one before.
    pub fn record(&mut self, vals: &[f32], work_ms: f32, gap_ms: f32) {
        self.follow(vals);
        let (cells, hz) = (self.dot_cells(vals), self.gov.plan().liquid_hz);
        let governor = &self.gov;
        let spent = Spent {
            governor,
            cells,
            hz,
        };
        self.record.frame(work_ms, gap_ms, spent);
    }

    /// The governor in a line, for a readout ([`record::governor_line`]).
    pub fn line(&self, vals: &[f32]) -> String {
        let spent = Spent {
            governor: &self.gov,
            cells: self.dot_cells(vals),
            hz: self.gov.plan().liquid_hz,
        };
        record::governor_line(self.power.0, spent)
    }

    /// The grid's cells across a dot of [`perf::DOT_R`] now, the brake counted in.
    pub fn dot_cells(&self, vals: &[f32]) -> i32 {
        let cells = self.budget(vals).dot_cells(perf::DOT_R) as f32 / self.brake_ratio();
        cells.round() as i32
    }

    /// Sets the governor to the level's budget when it changed (Power or the level's settings).
    pub fn follow(&mut self, vals: &[f32]) {
        let b = self.budget(vals);
        if self.followed != Some(b) {
            self.followed = Some(b);
            self.gov.set(Mode::Custom(b.fps), self.power.1, base_of(&b));
        }
        self.gov.may_brake(vals[super::S::BRAKE as usize] > 0.5);
    }

    /// The level the engine runs at with the settings `vals`, and what it may spend.
    pub fn level(&self, vals: &[f32]) -> Level {
        Level::of(vals, self.power.0)
    }

    pub fn budget(&self, vals: &[f32]) -> Budget {
        perf::budget(vals, self.level(vals))
    }

    pub fn governor(&self) -> &Governor {
        &self.gov
    }

    pub fn screen_hz(&self) -> i32 {
        self.power.1
    }

    /// How much coarser the brake makes a cell: 1 without it.
    pub fn brake_ratio(&self) -> f32 {
        let cells = self.gov.plan().liquid_cells;
        if cells < TOP {
            TOP as f32 / cells.max(1) as f32
        } else {
            1.0
        }
    }

    /// What a goo dot's frame may spend now: the level's, its grid (for a dot of [`perf::DOT_R`])
    /// braked when the governor does, its liquid stepped every frame where it is due that often.
    pub fn dot_quality(&self, vals: &[f32]) -> AnimQuality {
        let b = self.budget(vals);
        let mut q = b.quality(self.dot_cells(vals));
        if b.steps >= self.gov.plan().fps {
            q.liquid_hz = crate::frame::quality::SCREEN;
        }
        q
    }
}

impl Host {
    /// The system's power mode (battery saver: `Mode::Battery`, normal, performance, or a frame
    /// cap of the app's own) and the screen's refresh rate, Hz: what the frame rate aims at
    /// (30, 60 up to the screen's, 120; never below 24). What the governor learnt is kept.
    /// The level the engine runs at follows it ([`Host::level`]: Power, or with Follow system
    /// this mode), and the level's frame rate is the top of the governor's ladder.
    pub fn set_power(&mut self, mode: Mode, screen_hz: i32) {
        self.pace.set_power(&self.vals, mode, screen_hz);
    }

    /// A frame ended: its work took `work_ms` (the app's own and the engine's) and it came
    /// `interval_ms` after the one before. Whether the frame rate stepped down, up or stayed.
    pub fn frame_time(&mut self, work_ms: f32, interval_ms: f32) -> Step {
        self.pace.frame(&self.vals, work_ms, interval_ms)
    }

    /// The frame rate to draw at now, frames a second.
    pub fn fps(&self) -> i32 {
        self.pace.gov.plan().fps
    }

    /// How the frames told went ([`Host::frame_time`]), and the governor in a line, for a readout.
    pub fn record(&mut self) -> &mut Recorder {
        &mut self.pace.record
    }

    pub fn pace_line(&self) -> String {
        self.pace.line(&self.vals)
    }

    /// The grid's cells across a dot of [`perf::DOT_R`] now ([`Pace::dot_cells`]).
    pub fn dot_cells_now(&self) -> i32 {
        self.pace.dot_cells(&self.vals)
    }

    /// Whether the brake is on: the liquid's grid one level coarser, for good.
    pub fn braked(&self) -> bool {
        self.pace.gov.braked
    }

    /// The governor's plan and its state, for a readout.
    pub fn pace(&self) -> (&Governor, Plan) {
        (&self.pace.gov, self.pace.gov.plan())
    }

    /// The governor holds the first rung (bit-exact reference runs, a debug switch).
    pub fn hold_pace(&mut self, fixed: bool) {
        self.pace.gov.fixed = fixed;
    }
}
