//! The light behind the solid in a gas (Olex 2026-12-31: "a light source behind our vinyl that will
//! shoot light of different intensity in random patterns ... and it will naturally light up our gas").
//! It leaves the solid's rim in beams, which come, swell and die as the jets do ([`super::jets`]), of
//! chance strengths and widths of their own, and in a light all round it, even or in zones ([`Zones`])
//! as a natural light's behind it would be. What the gas does with that light is the solver's
//! (`gpu::light`): this says what the lamp gives, from the settings ([`settings::BACKLIGHT`]).

use super::jets::{self, dice, Control, Die, Jets, Random};
use super::settings::{S, SETTINGS};
use crate::gpu::light::{Lamp, BUMPS_AGAIN, RAYS};
use std::f32::consts::TAU;

/// How much of its life a beam takes to swell and to die away.
const SWELL: f32 = 0.4;
/// The solid's radius where the gas has none, a share of its grid's smaller side: the lamp itself.
const BARE: f32 = 0.05;
/// Places round the rim the zones are worked out at; between them they run straight.
const ZONE_PLACES: usize = 256;
/// How far the light's edge bulges out and dents in at Uneven rim light 100, a share of Falloff.
const BULGE_MOST: f32 = 0.8;

/// The beams as settings `set` ([`SETTINGS`]' order) have them, which the music leaves at `v` now;
/// none: the lamp is off.
fn beams(set: &[f32], v: &[f32]) -> Option<Control> {
    let g = |s: S| v[s as usize];
    let share = |s: S| g(s) / 100.0;
    (g(S::BACK_LIGHT) > 0.0).then(|| Control {
        count: set[S::BACK_BEAMS as usize].round() as usize,
        now: jets::now(S::BACK_BEAMS, set, v),
        strength: 0.0,
        gas: 1.0,
        width: g(S::BACK_WIDTH).max(SETTINGS[S::BACK_WIDTH as usize].min),
        faster: 0.0,
        strands: 1.0,
        haze: 0.0,
        life: Some(g(S::BACK_LIFE).max(SETTINGS[S::BACK_LIFE as usize].min)),
        rise: SWELL,
        fall: SWELL,
        waves: 0.0,
        travel: g(S::BACK_TRAVEL) / 60.0,
        lean: 0.0,
        sway: 0.0,
        sway_time: 1.0,
        sway_behind: 0.0,
        random: Random {
            place: share(S::BACK_RANDOM_PLACE),
            start: share(S::BACK_RANDOM_START),
            gas: share(S::BACK_RANDOM_LIGHT),
            width: share(S::BACK_RANDOM_WIDTH),
            ..Random::default()
        },
        seed: g(S::BACK_DICE) as u32,
        notes: None,
    })
}

/// Whether the lamp's setting `s` does anything with settings `v`: only its Brightness does while it
/// is off, and what is about its beams does not while there are none.
pub fn acts(s: S, v: &[f32]) -> bool {
    match s {
        S::BACK_LIGHT => true,
        _ if v[S::BACK_LIGHT as usize] <= 0.0 => false,
        S::BACK_HUE
        | S::BACK_VIVID
        | S::BACK_FALLOFF
        | S::BACK_REACH
        | S::BACK_INSIDE
        | S::BACK_RELIEF
        | S::BACK_DUST
        | S::BACK_BEAMS
        | S::BACK_BETWEEN => true,
        S::BACK_UNEVEN => v[S::BACK_BETWEEN as usize] > 0.0,
        S::BACK_UNEVEN_REACH => v[S::BACK_BETWEEN as usize] > 0.0 && falloff(v).is_finite(),
        S::BACK_BUMP_SIZE | S::BACK_BUMP_DETAIL | S::BACK_BUMP_SPEED => bulge(v) > 0.0,
        S::BACK_ZONES | S::BACK_ZONE_CHANGE => Zones::of(v).is_some(),
        S::BACK_DICE => v[S::BACK_BEAMS as usize] > 0.5 || bulge(v) > 0.0 || Zones::of(v).is_some(),
        _ => v[S::BACK_BEAMS as usize] > 0.5,
    }
}

/// How far from the rim the light has faded to half, mm: endless at its last stop.
fn falloff(v: &[f32]) -> f32 {
    let mm = v[S::BACK_FALLOFF as usize];
    if mm < SETTINGS[S::BACK_FALLOFF as usize].max {
        mm
    } else {
        f32::INFINITY
    }
}

/// How unlike the rim light's edge is round the rim, 0..1.
fn bulge(v: &[f32]) -> f32 {
    if v[S::BACK_BETWEEN as usize] > 0.0 && falloff(v).is_finite() {
        v[S::BACK_UNEVEN_REACH as usize] / 100.0
    } else {
        0.0
    }
}

/// The rim light's zones: stronger and weaker, no two alike, melting into each other.
struct Zones {
    /// About how many there are round the rim.
    count: f32,
    /// How unlike they are in strength, 0..1.
    strength: f32,
    seed: u32,
}

impl Zones {
    /// As settings `v` have them; none: the light is even.
    fn of(v: &[f32]) -> Option<Zones> {
        let g = |s: S| v[s as usize];
        let zones = Zones {
            count: g(S::BACK_ZONES).round().max(1.0),
            strength: g(S::BACK_UNEVEN) / 100.0,
            seed: g(S::BACK_DICE) as u32,
        };
        (g(S::BACK_BETWEEN) > 0.0 && zones.strength > 0.0).then_some(zones)
    }

    /// Smooth chance round the rim, -1 to 1 at [`ZONE_PLACES`] places, after `changes` changes: waves
    /// round it, about [`Zones::count`] of them, of chance heights, each drifting its own way.
    fn chance(&self, changes: f64) -> Vec<f32> {
        let waves: Vec<[f32; 3]> = (1..=2 * self.count as usize)
            .map(|k| {
                let d = |i: i64| dice(self.seed, k, i, Die::Zone);
                let off = (k as f32 - self.count) / (0.35 * self.count + 0.4);
                let height = (-off * off).exp() * (1.0 + 0.5 * d(0));
                let turned = (f64::from(d(2)) * changes).rem_euclid(1.0) as f32;
                [k as f32, height, TAU * (0.5 * d(1) + turned)]
            })
            .collect();
        let usual = (waves.iter().map(|w| w[1] * w[1]).sum::<f32>() / 2.0).sqrt();
        (0..ZONE_PLACES)
            .map(|i| {
                let round = TAU * i as f32 / ZONE_PLACES as f32;
                let sum: f32 = waves
                    .iter()
                    .map(|w| w[1] * (w[0] * round + w[2]).cos())
                    .sum();
                (sum / usual.max(1e-6)).tanh()
            })
            .collect()
    }

    /// How many times as strong the light is at [`ZONE_PLACES`] places round the rim: from dark to three
    /// times, as strong in all as an even light.
    fn rim(&self, changes: f64) -> Vec<f32> {
        let g = self.chance(changes).into_iter().map(|s| 0.5 + 0.5 * s);
        g.map(|g| 1.0 + self.strength * (3.0 * g * g - 1.0))
            .collect()
    }
}

/// One gas's lamp: its beams' clocks, and its zones'.
#[derive(Default)]
pub struct Backlight {
    beams: Jets,
    /// How often the zones and the bumps have changed, and when that was last moved on, s.
    changes: f64,
    bumps: f64,
    last: Option<f64>,
}

impl Backlight {
    /// The lamp at time `t` (s) as settings `set` have it, which the music leaves at `v`, behind the solid `body` in a gas that lies in
    /// `rect` (design units, `mm` millimetres each) and is of the linear colour `gas`; none: off.
    pub fn lamp(
        &mut self,
        (set, v): (&[f32], &[f32]),
        t: f64,
        (rect, body, mm): ([f32; 4], Option<[f32; 3]>, f32),
        gas: [f32; 3],
    ) -> Option<Lamp> {
        let c = beams(set, v)?;
        self.beams.advance(&c, t);
        let g = |s: S| v[s as usize];
        let gone = (t - self.last.replace(t).unwrap_or(t)).max(0.0);
        self.changes += gone * f64::from(g(S::BACK_ZONE_CHANGE)) / 60.0;
        self.bumps += gone * f64::from(g(S::BACK_BUMP_SPEED)) / 60.0;
        let zones = Zones::of(v).map(|z| z.rim(self.changes));
        let zone = |ray: usize| {
            zones.as_ref().map_or(1.0, |z| {
                let at = (ray * ZONE_PLACES) as f32 / RAYS as f32;
                let (a, b) = (z[at as usize], z[(at as usize + 1) % ZONE_PLACES]);
                a + (b - a) * at.fract()
            })
        };
        let even = g(S::BACK_BETWEEN) / 100.0;
        let beams = self.beams.rim(&c, &[]);
        let rim = beams.iter().enumerate();
        let rim = rim.map(|(ray, r)| [r[0], even * zone(ray)]);
        let power = g(S::BACK_LIGHT) / 100.0;
        let hue = super::hsv(g(S::BACK_HUE) / 360.0, g(S::BACK_VIVID) / 100.0);
        let [x, y, w, h] = rect;
        let bare = [x + w / 2.0, y + h / 2.0, BARE * w.min(h)];
        Some(Lamp {
            rim: rim.collect(),
            colour: hue.map(|c| linear(c) * power),
            gas,
            falloff: falloff(v) / mm.max(1e-6),
            bulge: BULGE_MOST * bulge(v),
            bump: g(S::BACK_BUMP_SIZE) / mm.max(1e-6),
            detail: g(S::BACK_BUMP_DETAIL) / 100.0,
            bumps: self.bumps.rem_euclid(f64::from(BUMPS_AGAIN)) as f32,
            seed: g(S::BACK_DICE) as u32,
            reach: g(S::BACK_REACH) / mm.max(1e-6),
            inside: g(S::BACK_INSIDE) / 100.0,
            relief: g(S::BACK_RELIEF) / mm.max(1e-6),
            dust: g(S::BACK_DUST) / 100.0,
            rect,
            body: body.unwrap_or(bare),
        })
    }
}

/// An sRGB channel as linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pairs: &[(S, f32)]) -> Vec<f32> {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        for (s, x) in pairs {
            v[*s as usize] = *x;
        }
        v
    }

    const AT: ([f32; 4], Option<[f32; 3]>, f32) =
        ([0.0, 0.0, 400.0, 800.0], Some([200.0, 400.0, 180.0]), 0.2);

    #[test]
    fn the_lamp_is_off_until_it_has_some_brightness() {
        let v = set(&[]);
        assert!(Backlight::default()
            .lamp((&v, &v), 0.0, AT, [1.0; 3])
            .is_none());
        assert!(acts(S::BACK_LIGHT, &v) && !acts(S::BACK_REACH, &v));
        let v = set(&[(S::BACK_LIGHT, 100.0), (S::BACK_BEAMS, 0.0)]);
        assert!(acts(S::BACK_REACH, &v) && !acts(S::BACK_WIDTH, &v));
    }

    #[test]
    fn the_beams_are_uneven_and_change() {
        let v = set(&[(S::BACK_LIGHT, 100.0), (S::BACK_REACH, 30.0)]);
        let mut b = Backlight::default();
        let rims: Vec<Vec<f32>> = (0..120)
            .filter_map(|k| b.lamp((&v, &v), f64::from(k) / 30.0, AT, [1.0; 3]))
            .inspect(|l| assert_eq!((l.rim.len(), l.reach), (RAYS, 150.0)))
            .map(|l| l.rim.iter().map(|r| r[0] + r[1]).collect())
            .collect();
        let most = |r: &[f32]| r.iter().copied().fold(0.0, f32::max);
        let least = |r: &[f32]| r.iter().copied().fold(f32::MAX, f32::min);
        assert!(rims.iter().any(|r| most(r) > 4.0 * least(r)));
        let moved = rims[0].iter().zip(&rims[119]).map(|(a, b)| (a - b).abs());
        assert!(moved.fold(0.0, f32::max) > 0.2);
    }

    /// The rim light's strengths round the rim after `t` seconds, no beams.
    fn rim(t: f64, pairs: &[(S, f32)]) -> Vec<f32> {
        let l = lamp(t, pairs);
        assert!(l.rim.iter().all(|r| r[0] == 0.0));
        l.rim.iter().map(|r| r[1]).collect()
    }
    fn lamp(t: f64, pairs: &[(S, f32)]) -> Lamp {
        let alone = [
            (S::BACK_LIGHT, 100.0),
            (S::BACK_BEAMS, 0.0),
            (S::BACK_BETWEEN, 100.0),
        ];
        let v = set(&[&alone, pairs].concat());
        let mut b = Backlight::default();
        b.lamp((&v, &v), 0.0, AT, [1.0; 3]);
        b.lamp((&v, &v), t, AT, [1.0; 3]).expect("on")
    }
    fn ends(v: &[f32]) -> (f32, f32) {
        let f = |a: (f32, f32), b: &f32| (a.0.min(*b), a.1.max(*b));
        v.iter().fold((f32::MAX, f32::MIN), f)
    }

    #[test]
    fn the_rim_light_is_even_until_asked_otherwise() {
        assert_eq!(ends(&rim(3.0, &[])), (1.0, 1.0));
        assert_eq!(lamp(3.0, &[]).bulge, 0.0);
        // Its edge bulges only where a Falloff makes one.
        let bulging = (S::BACK_UNEVEN_REACH, 100.0);
        assert_eq!(lamp(3.0, &[bulging]).bulge, 0.0);
        let l = lamp(3.0, &[bulging, (S::BACK_FALLOFF, 10.0)]);
        assert_eq!((l.bulge, l.bumps, l.bump), (BULGE_MOST, 1.0, 40.0));
    }

    #[test]
    fn zones_are_uneven_smooth_and_as_bright_in_all() {
        let mut all = 0.0;
        for seed in 1..=20 {
            for count in [1.0, 3.0, 8.0] {
                let light = rim(
                    0.0,
                    &[
                        (S::BACK_UNEVEN, 100.0),
                        (S::BACK_ZONES, count),
                        (S::BACK_DICE, seed as f32),
                    ],
                );
                let (least, most) = ends(&light);
                assert!(
                    least >= 0.0 && most <= 3.0 && most > least + 1.0,
                    "{least} {most}"
                );
                // (Round the end too.)
                let step = (0..RAYS).map(|i| (light[i] - light[(i + 1) % RAYS]).abs());
                let step = step.fold(0.0, f32::max);
                assert!(step < 0.25, "{step}");
                all += light.iter().sum::<f32>() / RAYS as f32 / 60.0;
            }
        }
        assert!(
            (0.8..1.2).contains(&all),
            "{all} times as bright as an even light"
        );
    }

    #[test]
    fn zones_drift_as_fast_as_asked() {
        let moved = |change: f32| {
            let v = [(S::BACK_UNEVEN, 100.0), (S::BACK_ZONE_CHANGE, change)];
            let (a, b) = (rim(0.0, &v), rim(5.0, &v));
            a.iter()
                .zip(&b)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max)
        };
        assert_eq!(moved(0.0), 0.0);
        assert!(moved(2.0) > 0.05 && moved(10.0) > moved(2.0));
    }
}
