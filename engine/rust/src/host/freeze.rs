//! A gas that freezes while its solid rests (a record paused) and thaws when it goes on: it turns
//! thicker and thicker until its swirls hang where they are, as in thick cold honey. It can still be
//! stirred: it parts before a solid that moves, goes round it and closes behind it, and stops with it.
//!
//! Two things hold a frozen flow: its viscosity ν drags neighbours along, and the drag ν / reach²
//! holds it to where it is (Brinkman's law, a thick fluid in a fine mesh). What the solid drags along
//! dies away over the reach. (Viscosity alone would carry it further the thicker the gas is.) The thicker
//! gas is held harder still, so its reach gets shorter ([`reach`]). What makes room for the solid flows
//! round it, further off the wider the solid is, however thick the gas.

use super::settings::{S, SETTINGS};
use crate::gpu::{Effects, Step};

/// A flow held at a rate k has e^-this of its speed left after this / k seconds: at rest.
const AT_REST: f32 = 8.0;
/// How long a frozen gas is stepped on at least once it is left alone, s: for its last flow to die in
/// what shaders read.
const SETTLES: f32 = 0.1;
/// How thick a layer of the frozen gas the solid drags along, mm, up to viscosity `REACH_NU`, mm² a second.
/// Above it each thousand times thicker makes the layer ten times thinner. (With the same layer for all, the
/// slider did nothing more from 10,000 up: the gas was already held as hard as shows.)
const REACH: f32 = 3.0;
const REACH_NU: f32 = 1e5;
/// How fast a gas is held where its thickening just begins to show, a second.
const SHOWS: f32 = 0.3;

/// How frozen a gas is, and how long it has been left alone so.
#[derive(Clone, Debug, Default)]
pub struct Freeze {
    /// Whether its solid is paused.
    pub paused: bool,
    /// 0 a gas as ever .. 1 frozen through.
    frozen: f32,
    last: Option<f64>,
    /// How long the last move on was, s.
    dt: f32,
    /// What it was last stepped with, and how long it has been the same, s.
    was: Option<Touch>,
    alone: f32,
}

/// What an app changes to touch a frozen gas: its source, its grid and its solid.
#[derive(Clone, Debug, PartialEq)]
struct Touch {
    uniforms: Vec<u8>,
    rect: [f32; 4],
    cells: u32,
    body: Option<[f32; 3]>,
}

/// What freezing makes of a gas now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frozen {
    /// 0..1.
    pub share: f32,
    /// How thick it is, design units² a second.
    viscosity: f32,
    /// How far a push reaches, design units.
    reach: f32,
    /// How fast waves run at most in a gas that can be squeezed, design units a second.
    fastest: f32,
}

/// How thick a layer a gas frozen to viscosity `nu` (mm² a second) lets the solid drag along, mm.
fn reach(nu: f32) -> f32 {
    REACH * (REACH_NU / nu.max(REACH_NU)).cbrt()
}

impl Freeze {
    /// Moves on to time `t` (s) with settings `v`, on a screen of `mm` millimetres a design unit:
    /// how frozen the gas is, `None` not at all.
    pub fn advance(&mut self, v: &[f32], mm: f32, t: f64) -> Option<Frozen> {
        let g = |s: S| v[s as usize];
        let dt = self.last.map_or(0.0, |last| (t - last).max(0.0) as f32);
        self.dt = dt;
        self.last = Some(t);
        self.frozen = if self.paused && g(S::FREEZE) > 0.5 {
            (self.frozen + dt / g(S::FREEZE_TIME).max(1e-3)).min(1.0)
        } else {
            (self.frozen - dt / g(S::FREEZE_THAW).max(1e-3)).max(0.0)
        };
        if self.frozen <= 0.0 {
            return None;
        }
        // So many times thicker each moment, from where the thickness just begins to show: the swirls
        // slow down all the while, and don't run on until they stop dead.
        let reach = reach(g(S::FREEZE_NU));
        let thin = SHOWS * reach * reach;
        let thick = g(S::FREEZE_NU).max(thin);
        let nu = g(S::NU).max(0.0) + thin * ((thick / thin).powf(self.frozen) - 1.0);
        let mm = mm.max(1e-6);
        Some(Frozen {
            share: self.frozen,
            viscosity: nu / (mm * mm),
            reach: reach / mm,
            fastest: SETTINGS[S::WAVE as usize].max / mm,
        })
    }

    /// Whether frozen gas `f`, asked for step `s` after [`Freeze::advance`], has come to rest and
    /// nothing touches it: a step would change nothing.
    pub fn rests(&mut self, f: Option<Frozen>, s: &Step) -> bool {
        let now = Touch {
            uniforms: s.uniforms.clone(),
            rect: s.rect,
            cells: s.cells,
            body: s.body,
        };
        let same = self.was.as_ref() == Some(&now);
        self.was = Some(now);
        let Some(f) = f.filter(|f| same && f.share >= 1.0) else {
            self.alone = 0.0;
            return false;
        };
        self.alone += self.dt;
        self.alone > SETTLES + AT_REST / f.held()
    }
}

impl Frozen {
    /// How fast it is brought to rest, a second.
    fn held(&self) -> f32 {
        self.viscosity / (self.reach * self.reach).max(1e-6)
    }

    /// Step `s` and effects `e` of the gas so frozen: thick, held, and what changes it by itself
    /// (it thins away, spreads, curls, rises, settles) slowing to nothing.
    pub fn hold(&self, s: &mut Step, e: &mut Effects) {
        let free = 1.0 - self.share;
        s.drag += self.held();
        // What blurs or thins the swirls goes first, so they are still sharp once they stand.
        let blurs = free.powi(3);
        s.fade *= blurs;
        s.swirl *= free;
        e.viscosity = self.viscosity;
        e.flow_index = 1.0 + (e.flow_index - 1.0) * free;
        for x in [
            &mut e.lift,
            &mut e.cling,
            &mut e.turbulence,
            &mut e.backscatter,
        ] {
            *x *= free;
        }
        e.spread *= blurs;
        e.colour = e.colour.map(|mix| mix * blurs);
        // Honey keeps its volume: what the solid pushes aside flows round it and closes behind it.
        // (A gas that can be squeezed evens out first, as its waves run faster and faster.)
        if self.share >= 1.0 {
            (e.wave, e.squeeze) = (0.0, 0.0);
        } else if e.wave > 0.0 {
            e.wave += (self.fastest - e.wave).max(0.0) * self.share;
        }
        e.follows = true;
    }
}

/// Whether setting `s`, one of [`super::settings::FREEZE`], does anything with the settings `vals`.
pub fn acts(s: S, vals: &[f32]) -> bool {
    s == S::FREEZE || vals[S::FREEZE as usize] > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Vec<f32> {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        v[S::FREEZE as usize] = 1.0;
        v[S::FREEZE_TIME as usize] = 0.5;
        v[S::FREEZE_THAW as usize] = 1.0;
        v
    }

    #[test]
    fn it_freezes_and_thaws_in_its_times_and_only_when_asked() {
        let mut f = Freeze {
            paused: true,
            ..Freeze::default()
        };
        assert_eq!(f.advance(&on(), 0.2, 10.0), None);
        let half = f.advance(&on(), 0.2, 10.25).expect("freezing");
        assert!((half.share - 0.5).abs() < 1e-5);
        let full = f.advance(&on(), 0.2, 11.0).expect("frozen");
        assert_eq!(full.share, 1.0);
        assert!(full.viscosity > 30.0 * half.viscosity);
        f.paused = false;
        assert!((f.advance(&on(), 0.2, 11.5).expect("thawing").share - 0.5).abs() < 1e-5);
        assert_eq!(f.advance(&on(), 0.2, 12.5), None);
        f.paused = true;
        let mut off = on();
        off[S::FREEZE as usize] = 0.0;
        assert_eq!(f.advance(&off, 0.2, 20.0), None);
    }

    #[test]
    fn it_rests_once_left_alone_and_wakes_when_its_solid_moves() {
        let mut f = Freeze {
            paused: true,
            ..Freeze::default()
        };
        f.advance(&on(), 0.2, 0.0);
        let frozen = f.advance(&on(), 0.2, 1.0);
        let mut s = Step {
            uniforms: Vec::new(),
            rect: [0.0, 0.0, 100.0, 100.0],
            ring: None,
            cells: 50,
            swirl: 0.0,
            fade: 0.0,
            drag: 0.0,
            body: Some([50.0, 50.0, 10.0]),
        };
        assert!(!f.rests(frozen, &s));
        assert!((1..60).any(|k| {
            f.advance(&on(), 0.2, 1.0 + f64::from(k) / 60.0);
            f.rests(frozen, &s)
        }));
        s.body = Some([51.0, 50.0, 10.0]);
        assert!(!f.rests(frozen, &s));
        assert!(!f.rests(None, &s));
    }
}
