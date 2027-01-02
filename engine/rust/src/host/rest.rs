//! Whether a gas still has to be stepped and drawn: an app whose solid rests stops drawing once nothing
//! of its gas moves any more ([`super::gas::Gases::needs`]).

use crate::gpu::Step;

/// Less gas than this everywhere doesn't show: under half a step of 8-bit colour.
pub const SHOWS: f32 = 1e-3;
/// How long a gas is stepped on at least after the last change, s: what shaders read, the light that
/// goes on inside it and what is read back from the card each come a few frames late.
const SETTLES: f32 = 0.5;

/// What an app changes to touch a gas at rest: its source, its grid and its solid.
#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    uniforms: Vec<u8>,
    rect: [f32; 4],
    ring: Option<[f32; 2]>,
    cells: u32,
    body: Option<[f32; 3]>,
}

impl Touch {
    pub fn of(s: &Step) -> Touch {
        Touch {
            uniforms: s.uniforms.clone(),
            rect: s.rect,
            ring: s.ring,
            cells: s.cells,
            body: s.body,
        }
    }
}

/// How long a gas has been left alone.
#[derive(Clone, Debug, Default)]
pub struct Rest {
    /// What it was last stepped with.
    was: Option<Touch>,
    /// Something else of it was changed since (a setting, its picture).
    changed: bool,
    /// How long nothing has touched it and nothing of it has moved by itself, s, by its steps' times.
    alone: f32,
    last: Option<f64>,
}

impl Rest {
    /// Something of the gas changed besides what it is stepped with.
    pub fn change(&mut self) {
        self.changed = true;
    }

    /// Whether `now` isn't what the gas was last stepped with.
    pub fn touched(&self, now: &Touch) -> bool {
        self.was.as_ref() != Some(now)
    }

    /// The gas was stepped with `now` at time `t` (s); `moves`: something of it still changes by itself.
    pub fn stepped(&mut self, now: Touch, t: f64, moves: bool) {
        let dt = self.last.map_or(0.0, |last| (t - last).max(0.0) as f32);
        self.last = Some(t);
        let left = !moves && !self.changed && !self.touched(&now);
        self.alone = if left { self.alone + dt } else { 0.0 };
        self.changed = false;
        self.was = Some(now);
    }

    /// Whether the gas, asked for with `now`, has to be stepped and drawn.
    pub fn wakes(&self, now: &Touch) -> bool {
        self.changed || self.alone < SETTLES || self.touched(now)
    }
}
