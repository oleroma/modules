//! The record of how an app's goo ran: every frame that moved by itself, with what it cost and what
//! the governor let it spend, always on. It costs a few additions a frame. What is kept is the latest
//! run of frames that lasted [`MIN_MS`] or more, its last [`WINDOW_MS`]: one swipe on the phone, one
//! stretch of moving on the PC. The same columns in every app, so the phone's numbers and the PC's
//! compare directly.

use crate::governor::{Governor, Mode};
use crate::work::{self, Count, Work};
use std::collections::VecDeque;
use std::fmt::Write;

/// A run shorter than this is dropped, ms.
pub const MIN_MS: f64 = 2_000.0;
/// So much of a run is kept, its end, ms.
pub const WINDOW_MS: f64 = 6_000.0;
/// Frames further apart than this, ms, are two runs, unless a run goes [`Recorder::through_rests`].
pub const PAUSE_MS: f32 = 250.0;
/// A run still going is handed over again so often, ms ([`Recorder::take_csv`]).
const AGAIN_MS: f64 = 1_000.0;
/// How long the readout counts before it is made anew, ms.
const COUNTED_MS: f64 = 500.0;

/// The columns of [`Recorder::take_csv`].
pub const HEADER: &str =
    "t_ms,gap_ms,frame_us,liquid_us,liquid_steps,sound_us,gov_rung,gov_fps,liquid_cells,liquid_hz";

/// One frame: when it came and how long after the one before (0 for a run's first), ms; what it
/// took, µs: the app's whole frame, the liquid's steps (and how many), the sound; and the governor's
/// rung with what it let the frame spend.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Row {
    at: f64,
    gap: f32,
    frame: f32,
    liquid: f32,
    steps: u64,
    sound: f32,
    rung: usize,
    fps: i32,
    cells: i32,
    hz: i32,
}

/// What a frame was let spend: the governor's, and the liquid's cells and steps a second as the
/// liquid has them.
#[derive(Clone, Copy, Debug)]
pub struct Spent<'a> {
    pub governor: &'a Governor,
    pub cells: i32,
    pub hz: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Recorder {
    /// A run goes on through rests, however long: only [`Recorder::end`] ends it.
    pub through_rests: bool,
    run: VecDeque<Row>,
    start: f64,
    /// The time of the last frame, each gap added up, ms.
    now: f64,
    /// The engine's totals at the last frame.
    work: Option<Work>,
    kept: Vec<Row>,
    /// Kept rows not handed over yet, and when some last were.
    fresh: bool,
    handed: f64,
    counted: Counted,
    line: String,
}

/// What the readout has counted since it was last made.
#[derive(Clone, Copy, Debug, Default)]
struct Counted {
    ms: f64,
    frames: u32,
    steps: u64,
    liquid: f32,
}

impl Recorder {
    /// A frame that moved by itself ended: its work took `work_ms` and it came `gap_ms` after the one
    /// before. What the liquid and the sound did is the engine's own totals'.
    pub fn frame(&mut self, work_ms: f32, gap_ms: f32, spent: Spent) {
        let now = work::now();
        let did = now.since(&self.work.replace(now).unwrap_or(now));
        self.add(work_ms, gap_ms, did, spent);
    }

    fn add(&mut self, work_ms: f32, gap_ms: f32, did: Work, spent: Spent) {
        let apart = gap_ms.is_nan() || gap_ms > PAUSE_MS;
        if apart && !(self.through_rests && gap_ms > PAUSE_MS) {
            self.end();
        }
        let gap = if self.run.is_empty() {
            0.0
        } else {
            gap_ms.max(0.0)
        };
        self.now += f64::from(gap);
        if self.run.is_empty() {
            self.start = self.now;
        }
        let us = |c| did.get(c) as f32 / 1e3;
        // (What the engine did in a pause isn't this frame's.)
        let did_us = |c| if apart { 0.0 } else { us(c) };
        let row = Row {
            at: self.now,
            gap,
            frame: work_ms * 1e3,
            liquid: did_us(Count::StepNs),
            steps: if apart { 0 } else { did.get(Count::Steps) },
            sound: did_us(Count::SoundNs),
            rung: spent.governor.rung(),
            fps: spent.governor.plan().fps,
            cells: spent.cells,
            hz: spent.hz,
        };
        self.count(&row);
        self.run.push_back(row);
        while self
            .run
            .front()
            .is_some_and(|r| self.now - r.at > WINDOW_MS)
        {
            self.run.pop_front();
        }
        if self.long() {
            self.fresh = true;
        }
    }

    fn long(&self) -> bool {
        !self.run.is_empty() && self.now - self.start >= MIN_MS
    }

    /// The run is over (the menu closed, the goo went still): kept if it was long enough.
    pub fn end(&mut self) {
        if self.long() {
            self.kept = self.run.iter().copied().collect();
            // (Its end is handed over at once.)
            self.handed = f64::NEG_INFINITY;
        }
        self.run.clear();
        self.counted = Counted::default();
        self.line.clear();
    }

    /// The rows now: the run going on once it is long enough, else the last that was.
    fn rows(&self) -> Vec<Row> {
        if self.long() {
            self.run.iter().copied().collect()
        } else {
            self.kept.clone()
        }
    }

    /// The record as CSV ([`HEADER`], times from its first frame), for the app to write to a file: once
    /// a run is over, and about once a second while a long one goes on. None when there is nothing new.
    pub fn take_csv(&mut self) -> Option<String> {
        if !self.fresh || self.now - self.handed < AGAIN_MS {
            return None;
        }
        (self.fresh, self.handed) = (false, self.now);
        let rows = self.rows();
        let first = rows.first()?.at;
        let mut csv = format!("{HEADER}\n");
        for r in &rows {
            let _ = writeln!(
                csv,
                "{:.1},{:.2},{:.0},{:.0},{},{:.0},{},{},{},{}",
                r.at - first,
                r.gap,
                r.frame,
                r.liquid,
                r.steps,
                r.sound,
                r.rung,
                r.fps,
                r.cells,
                r.hz
            );
        }
        Some(csv)
    }

    /// For a debug line: how long until this run is kept, then until it fills the window.
    pub fn countdown(&self) -> String {
        if self.run.is_empty() {
            return "Record –".into();
        }
        let t = self.now - self.start;
        if t < MIN_MS {
            format!("Record keep in {:.1} s", (MIN_MS - t) / 1e3)
        } else if t < WINDOW_MS {
            format!("Record ✓ full in {:.1} s", (WINDOW_MS - t) / 1e3)
        } else {
            format!("Record ✓ full, last {} s", WINDOW_MS / 1e3)
        }
    }

    /// The record in a few lines: each column's middle and its worst.
    pub fn summary(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return format!("No run of {} s or more recorded yet.", MIN_MS / 1e3);
        }
        let of = |name: &str, f: fn(&Row) -> f32| {
            let mut all: Vec<f32> = rows.iter().map(f).collect();
            all.sort_by(f32::total_cmp);
            let (mid, worst) = (all[all.len() / 2], all[all.len() - 1]);
            format!("\n{name}: median {mid:.1}, worst {worst:.1}")
        };
        format!("Last kept run: {} frames", rows.len())
            + &of("Frame gap, ms", |r| r.gap)
            + &of("Whole frame, µs", |r| r.frame)
            + &of("Liquid, µs", |r| r.liquid)
            + &of("Sound, µs", |r| r.sound)
    }

    fn count(&mut self, r: &Row) {
        if r.gap > PAUSE_MS {
            // (A rest has no frame rate.)
            self.counted = Counted::default();
            return;
        }
        let c = &mut self.counted;
        c.ms += f64::from(r.gap);
        c.frames += 1;
        c.steps += r.steps;
        c.liquid += r.liquid;
        if c.ms < COUNTED_MS {
            return;
        }
        let a_second = |n: f64| n * 1e3 / c.ms;
        let each = match c.steps {
            0 => String::new(),
            n => format!(" · {:.2} ms a step", c.liquid / 1e3 / n as f32),
        };
        self.line = format!(
            "{:.0} fps · {:.0} steps/s{each}",
            a_second(c.frames.into()),
            a_second(c.steps as f64)
        );
        *c = Counted::default();
    }

    /// For a debug line: the frames and steps a second and a step's time, made anew twice a second.
    /// Empty before the first.
    pub fn line(&self) -> &str {
        &self.line
    }
}

/// For a debug line: the system's power mode (S saver, N normal, P performance), the governor's
/// frame rate and rung, the liquid's cells, and the frames' work against their budget, ms.
pub fn governor_line(mode: Mode, spent: Spent) -> String {
    let m = match mode {
        Mode::Battery => 'S',
        Mode::Normal => 'N',
        Mode::Performance => 'P',
        Mode::Custom(_) => 'C',
    };
    let (g, p) = (spent.governor, spent.governor.plan());
    format!(
        "Gov{m} {}fps r{} c{} {:.1}/{:.1}",
        p.fps,
        g.rung(),
        spent.cells,
        g.averages().0,
        p.budget_ms()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::governor::Base;

    fn governor() -> Governor {
        let base = Base {
            liquid_cells: 40,
            liquid_hz: 60,
            sparkles: 1.0,
            rim_lobes: 3,
        };
        Governor::new(Mode::Normal, 60, base)
    }

    /// `n` frames 20 ms apart, 2 ms of work each, in which the liquid took one step of 0.5 ms.
    fn run(r: &mut Recorder, n: usize, gap: f32) {
        let g = governor();
        for k in 0..n {
            let mut did = Work::default();
            did.set("steps", 1);
            did.set("step_ns", 500_000);
            let spent = Spent {
                governor: &g,
                cells: 40,
                hz: 60,
            };
            r.add(2.0, if k == 0 { gap } else { 20.0 }, did, spent);
        }
    }

    #[test]
    fn the_latest_long_run_is_kept_and_a_short_one_dropped() {
        let mut r = Recorder::default();
        assert!(r.summary().starts_with("No run"));
        run(&mut r, 100, f32::NAN);
        assert!(r.take_csv().is_none(), "1.98 s");
        assert_eq!(r.countdown(), "Record keep in 0.0 s");
        run(&mut r, 1, 20.0);
        let csv = r.take_csv().expect("2 s");
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!((lines[0], lines.len()), (HEADER, 102));
        assert_eq!(lines[2], "20.0,20.00,2000,500,1,0,0,60,40,60");
        assert!(r.take_csv().is_none(), "nothing new");
        // Still going: again a second later, then its end at once.
        run(&mut r, 10, 20.0);
        assert!(r.take_csv().is_none());
        run(&mut r, 40, 20.0);
        assert_eq!(r.take_csv().expect("a second on").lines().count(), 152);
        run(&mut r, 2, 20.0);
        r.end();
        assert_eq!(r.take_csv().expect("its end").lines().count(), 154);
        assert_eq!(r.countdown(), "Record –");
        // A short one leaves it as it was.
        run(&mut r, 50, 500.0);
        r.end();
        assert!(r.take_csv().is_none());
        assert!(r
            .summary()
            .starts_with("Last kept run: 153 frames\nFrame gap, ms: median 20.0"));
    }

    #[test]
    fn a_long_run_keeps_its_last_six_seconds() {
        let mut r = Recorder::default();
        run(&mut r, 1000, f32::NAN);
        let csv = r.take_csv().unwrap();
        assert_eq!(csv.lines().count(), 1 + 301);
        assert!(csv.lines().nth(1).unwrap().starts_with("0.0,"));
        assert_eq!(r.countdown(), "Record ✓ full, last 6 s");
        // A pause starts another.
        run(&mut r, 1, 20.0);
        run(&mut r, 3, 300.0);
        assert_eq!(r.countdown(), "Record keep in 2.0 s");
        assert_eq!(r.take_csv().expect("the one before").lines().count(), 302);
    }

    #[test]
    fn a_swipe_keeps_its_rests_when_the_app_says_where_it_ends() {
        let mut r = Recorder {
            through_rests: true,
            ..Default::default()
        };
        // A second, a rest of a second and a half, and half a second more.
        run(&mut r, 50, f32::NAN);
        run(&mut r, 25, 1500.0);
        r.end();
        let csv = r.take_csv().expect("3 s with its rest");
        assert_eq!(csv.lines().count(), 1 + 75);
        assert!(csv
            .lines()
            .nth(51)
            .unwrap()
            .starts_with("2480.0,1500.00,2000,0,0,"));
        run(&mut r, 25, f32::NAN);
        r.end();
        assert!(r.take_csv().is_none(), "another swipe, half a second");
    }

    #[test]
    fn the_readout_says_what_a_second_had() {
        let mut r = Recorder::default();
        run(&mut r, 20, f32::NAN);
        assert_eq!(r.line(), "");
        run(&mut r, 60, 20.0);
        assert_eq!(r.line(), "50 fps · 50 steps/s · 0.50 ms a step");
        let g = governor();
        let spent = Spent {
            governor: &g,
            cells: 40,
            hz: 60,
        };
        let line = governor_line(Mode::Battery, spent);
        assert!(line.starts_with("GovS 60fps r0 c40 0.0/"), "{line}");
    }
}
