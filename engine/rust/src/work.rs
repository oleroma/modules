//! How hard the engine works: totals counted since it was loaded, to see what an app's effects ask of
//! a phone's battery.
//!
//! The engine only adds up. An app reads the totals ([`now`]) whenever it wants to and takes the
//! difference between two readings ([`Work::since`]): from the screen going off to it coming on, or
//! the last minute. Counting costs a few additions a step and wakes nothing.
//!
//! The graphics chip's time is measured on every [`TIMED_EVERY`]th step only, and
//! [`Work::gpu_s`] reckons the rest from those.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// One step in so many is timed on the graphics chip.
pub const TIMED_EVERY: u64 = 8;

const NS_PER_S: f64 = 1e9;

/// What is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// Steps of a liquid or gas taken on the graphics chip.
    Steps,
    /// Steps a liquid at rest was asked for and didn't need.
    Rests,
    /// Cells stepped, all the steps' grids together.
    Cells,
    /// Time the app's threads spent handing those steps to the graphics chip, ns.
    StepNs,
    /// Steps timed on the graphics chip, and how long it took over them, ns.
    Timed,
    TimedNs,
    /// Sound mixed, frames ([`crate::sound::SR`] a second): silence too, for as long as the app's
    /// sound output is open.
    SoundFrames,
    /// Time spent mixing it, ns.
    SoundNs,
}

/// Every count with its name, in the order the Android bridge gives them. New ones go at the end:
/// an app may be older than the engine it runs.
pub const COUNTS: [(Count, &str); 8] = [
    (Count::Steps, "steps"),
    (Count::Rests, "rests"),
    (Count::Cells, "cells"),
    (Count::StepNs, "step_ns"),
    (Count::Timed, "timed"),
    (Count::TimedNs, "timed_ns"),
    (Count::SoundFrames, "sound_frames"),
    (Count::SoundNs, "sound_ns"),
];

const N: usize = COUNTS.len();
static TOTALS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

/// The totals at one moment, or what was added between two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work([u64; N]);

/// The totals so far, of the engine this is called in. An app that may run an engine file asks
/// [`crate::link::tools::work`] instead.
pub fn now() -> Work {
    Work(std::array::from_fn(|k| TOTALS[k].load(Ordering::Relaxed)))
}

pub(crate) fn add(c: Count, n: u64) {
    TOTALS[c as usize].fetch_add(n, Ordering::Relaxed);
}

impl Work {
    pub fn get(&self, c: Count) -> u64 {
        self.0[c as usize]
    }

    pub(crate) fn set(&mut self, name: &str, v: u64) {
        if let Some(k) = COUNTS.iter().position(|(_, n)| *n == name) {
            self.0[k] = v;
        }
    }

    /// What was added since `before`. An engine swapped in since then counts from none: all it
    /// has counted.
    pub fn since(&self, before: &Work) -> Work {
        let swapped = (0..N).any(|k| self.0[k] < before.0[k]);
        if swapped {
            return *self;
        }
        Work(std::array::from_fn(|k| self.0[k] - before.0[k]))
    }

    /// How long the graphics chip took over a step, ms, on average; `None` when none was timed
    /// (few steps, or a chip that gives no times).
    pub fn gpu_ms_a_step(&self) -> Option<f64> {
        let timed = self.get(Count::Timed);
        (timed > 0).then(|| self.get(Count::TimedNs) as f64 / timed as f64 / 1e6)
    }

    /// How long the graphics chip took over all the steps, s, reckoned from those timed.
    pub fn gpu_s(&self) -> Option<f64> {
        Some(self.gpu_ms_a_step()? * self.get(Count::Steps) as f64 / 1e3)
    }

    /// How long the app's threads took handing over the steps and mixing sound, s.
    pub fn cpu_s(&self) -> f64 {
        (self.get(Count::StepNs) + self.get(Count::SoundNs)) as f64 / NS_PER_S
    }

    /// How long the app's sound output was open, s.
    pub fn sound_s(&self) -> f64 {
        self.get(Count::SoundFrames) as f64 / f64::from(crate::sound::SR)
    }
}

thread_local! {
    static TIMING: Cell<bool> = const { Cell::new(false) };
}

/// Adds the time until it goes to `count`. One made while another is timing on the same thread
/// adds nothing: that time is counted already.
pub(crate) struct Timing {
    count: Count,
    from: Option<Instant>,
}

impl Timing {
    pub fn of(count: Count) -> Timing {
        // (A web page has no `Instant`: the playground counts, and times nothing.)
        let timed = !cfg!(target_arch = "wasm32") && !TIMING.replace(true);
        Timing {
            count,
            from: timed.then(Instant::now),
        }
    }
}

impl Drop for Timing {
    fn drop(&mut self) {
        if let Some(from) = self.from {
            add(self.count, from.elapsed().as_nanos() as u64);
            TIMING.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(pairs: &[(&str, u64)]) -> Work {
        let mut w = Work::default();
        for (name, v) in pairs {
            w.set(name, *v);
        }
        w
    }

    #[test]
    fn every_count_is_where_its_name_says() {
        for (k, (c, name)) in COUNTS.iter().enumerate() {
            assert_eq!(*c as usize, k, "{name}");
        }
    }

    #[test]
    fn the_difference_of_two_readings_is_what_went_on_between_them() {
        let before = work(&[("steps", 100), ("timed", 10), ("timed_ns", 90_000_000)]);
        let after = work(&[
            ("steps", 700),
            ("timed", 85),
            ("timed_ns", 240_000_000),
            ("sound_frames", 96_000),
            ("sound_ns", 500_000_000),
            ("step_ns", 1_500_000_000),
        ]);
        let w = after.since(&before);
        assert_eq!(w.get(Count::Steps), 600);
        assert_eq!(w.gpu_ms_a_step(), Some(2.0));
        assert!((w.gpu_s().unwrap() - 1.2).abs() < 1e-9);
        assert_eq!(w.sound_s(), 2.0);
        assert_eq!(w.cpu_s(), 2.0);
        assert_eq!(after.since(&after).gpu_s(), None, "nothing timed");
    }

    #[test]
    fn an_engine_swapped_in_counts_from_none() {
        let before = work(&[("steps", 100)]);
        let after = work(&[("steps", 30)]);
        assert_eq!(after.since(&before), after);
    }

    #[test]
    fn time_within_timed_time_counts_once() {
        let outer = Timing::of(Count::StepNs);
        assert!(Timing::of(Count::StepNs).from.is_none());
        drop(outer);
        assert!(Timing::of(Count::StepNs).from.is_some());
    }
}
