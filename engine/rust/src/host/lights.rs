//! The light of a gas ([`crate::gpu::light`]), from its settings: one lamp behind the solid in it, whose
//! light leaves all round the solid's rim ([`settings::RIM`]), and the gas's own glow, as bright as it is
//! thick and fast ([`settings::GLOW`]). Each is off by itself at 0, and with both off nothing is worked
//! out. Beside them, the colours the gas has of its own and the glare of it all ([`settings::GAS_LOOK`]).

use super::settings::{last_stop, S, SETTINGS};
use crate::gpu::light::{Bloom, Colours, Glow, Lamp, Lights, PATCHES_AGAIN};

/// How fast a gas flows where its glow From speed is half way up, mm a second (most of that glow comes
/// from how fast it whirls, as light.wgsl has it).
const FAST_MM: f32 = 175.0;

/// Whether the light's setting `s` does anything with settings `v`: the lamp's and the glow's own do
/// nothing while that is off, nor do the patches' while the light is even.
pub fn acts(s: S, v: &[f32]) -> bool {
    let on = |s: S| v[s as usize] > 0.0;
    match s {
        S::RIM_LIGHT | S::GLOW_LIQUID => true,
        S::GAS_VARIETY | S::GAS_BLOOM => on(S::RIM_LIGHT) || on(S::GLOW_LIQUID),
        S::GAS_VARIETY_SIZE | S::GAS_VARIETY_DRIFT => on(S::GAS_VARIETY) && acts(S::GAS_VARIETY, v),
        S::GAS_BLOOM_SIZE => on(S::GAS_BLOOM) && acts(S::GAS_BLOOM, v),
        S::GLOW_DEPTH | S::GLOW_SPEED => on(S::GLOW_LIQUID),
        S::RIM_PATCH | S::RIM_DRIFT => on(S::RIM_LIGHT) && on(S::RIM_UNEVEN),
        _ => on(S::RIM_LIGHT),
    }
}

/// How far from the rim the light has faded to half, mm: endless at its last stop.
fn reach(v: &[f32]) -> f32 {
    let (mm, d) = (v[S::RIM_REACH as usize], &SETTINGS[S::RIM_REACH as usize]);
    if last_stop(d.name).is_some() && mm >= d.max {
        f32::INFINITY
    } else {
        mm
    }
}

/// One gas's light: how often its lamp's patches and its colours' have turned into others, and when that
/// was last moved on, s.
#[derive(Default)]
pub struct Drift {
    turned: f64,
    recoloured: f64,
    last: Option<f64>,
}

impl Drift {
    /// The light at time `t` (s) as settings `v` have it, round the solid `body` (none: there is no rim
    /// for a lamp to be behind) in a gas that lies in `rect` (design units, `mm` millimetres each) and has
    /// the linear `colours` of its own; none: all off.
    pub fn lights(
        &mut self,
        v: &[f32],
        t: f64,
        (rect, body, mm): ([f32; 4], Option<[f32; 3]>, f32),
        colours: &[[f32; 3]],
    ) -> Option<Lights> {
        let g = |s: S| v[s as usize];
        let gone = (t - self.last.replace(t).unwrap_or(t)).max(0.0);
        self.turned += gone * f64::from(g(S::RIM_DRIFT)) / 60.0;
        self.recoloured += gone * f64::from(g(S::GAS_VARIETY_DRIFT)) / 60.0;
        let again = |turned: f64| turned.rem_euclid(f64::from(PATCHES_AGAIN)) as f32;
        let length = |s: S| g(s) / mm.max(1e-6);
        let power = g(S::RIM_LIGHT) / 100.0;
        let lamp = body.filter(|_| power > 0.0).map(|_| Lamp {
            colour: super::hsv(g(S::RIM_HUE) / 360.0, g(S::RIM_VIVID) / 100.0)
                .map(|c| linear(c) * power),
            edge: length(S::RIM_EDGE),
            reach: reach(v) / mm.max(1e-6),
            through: length(S::RIM_THROUGH),
            scatter: g(S::RIM_SCATTER) / 100.0,
            relief: length(S::RIM_RELIEF),
            dust: g(S::RIM_DUST) / 100.0,
            uneven: g(S::RIM_UNEVEN) / 100.0,
            patch: length(S::RIM_PATCH),
            turned: again(self.turned),
        });
        let glow = (g(S::GLOW_LIQUID) > 0.0).then(|| Glow {
            strength: g(S::GLOW_LIQUID),
            depth: g(S::GLOW_DEPTH).clamp(0.0, 1.0),
            speed: g(S::GLOW_SPEED),
            fast: FAST_MM / mm.max(1e-6),
        });
        (lamp.is_some() || glow.is_some()).then_some(Lights {
            lamp,
            glow,
            colours: Colours {
                all: colours.iter().map(|c| bright(*c)).collect(),
                variety: (g(S::GAS_VARIETY) / 100.0).clamp(0.0, 1.0),
                patch: length(S::GAS_VARIETY_SIZE),
                turned: again(self.recoloured),
            },
            bloom: (g(S::GAS_BLOOM) > 0.0).then(|| Bloom {
                strength: g(S::GAS_BLOOM) / 100.0,
                size: length(S::GAS_BLOOM_SIZE),
            }),
            rect,
            body,
        })
    }
}

/// A linear colour as light: a dark one lifted to its hue at full brightness (near black stays dark).
fn bright(c: [f32; 3]) -> [f32; 3] {
    let most = c.iter().fold(0.05, |a: f32, b| a.max(*b));
    c.map(|x| (x / most).clamp(0.0, 1.0))
}

/// An sRGB channel as linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The light behind a gas as it was before 0.78.0, by name, and its defaults.
const BACK_BEFORE: [(&str, f32); 31] = [
    ("back_light", 0.0),
    ("back_light_follows", 0.0),
    ("back_light_by", 0.6),
    ("back_hue", 40.0),
    ("back_vivid", 25.0),
    ("back_reach", 3.0),
    ("back_inside", 70.0),
    ("back_relief", 6.0),
    ("back_dust", 2.0),
    ("back_dust_follows", 0.0),
    ("back_dust_by", 0.6),
    ("back_dice", 1.0),
    ("back_between", 8.0),
    ("back_between_follows", 0.0),
    ("back_between_by", 0.6),
    ("back_uneven", 0.0),
    ("back_zones", 3.0),
    ("back_zone_change", 2.0),
    ("back_falloff", 300.0),
    ("back_uneven_reach", 0.0),
    ("back_bump_size", 8.0),
    ("back_bump_detail", 25.0),
    ("back_bump_speed", 20.0),
    ("back_beams", 9.0),
    ("back_width", 22.0),
    ("back_life", 3.0),
    ("back_travel", 0.0),
    ("back_random_start", 100.0),
    ("back_random_light", 100.0),
    ("back_random_width", 70.0),
    ("back_random_place", 100.0),
];

/// Whether `name` is one of the light behind's ([`BACK_BEFORE`]).
pub(super) fn was(name: &str) -> bool {
    BACK_BEFORE.iter().any(|(n, _)| *n == name)
}

/// How bright a beam was over its life, its swelling and dying away counted, a share of its most.
const BEAM_MEAN: f32 = 0.6;
/// Half the way round Vinyl's record, mm: what Bright zones, a number to a turn, shared.
const RIM_MM: f32 = 93.0;

/// What was saved of the light behind a gas before 0.78.0, when it was beams and a rim light beside them,
/// as today's settings: as bright in all, the beams' light given to the whole rim. `saved` gives an old
/// setting's value where it was saved. Empty when that light was off.
pub(super) fn carried(saved: impl Fn(&str) -> Option<f32>) -> Vec<(S, f32)> {
    // (Off, or never touched: today's own start goes.)
    if saved("back_light").unwrap_or(0.0) <= 0.0 {
        return Vec::new();
    }
    let was = |name: &str| {
        let default = BACK_BEFORE.iter().find(|(n, _)| *n == name);
        saved(name).unwrap_or(default.map_or(0.0, |(_, v)| *v))
    };
    let beams = was("back_beams").round() * was("back_width") / 360.0 * BEAM_MEAN;
    let (bumps, zones) = (was("back_uneven_reach"), was("back_uneven"));
    let (patch, drift) = if bumps > 0.0 {
        (was("back_bump_size"), was("back_bump_speed"))
    } else {
        (RIM_MM / was("back_zones").max(1.0), was("back_zone_change"))
    };
    let (follows, by) = if was("back_light_follows") > 0.0 {
        (was("back_light_follows"), was("back_light_by"))
    } else {
        (was("back_between_follows"), was("back_between_by"))
    };
    vec![
        (
            S::RIM_LIGHT,
            was("back_light") * (was("back_between") / 100.0 + beams),
        ),
        (S::RIM_LIGHT_FOLLOWS, follows),
        (S::RIM_LIGHT_BY, by),
        (S::RIM_HUE, was("back_hue")),
        (S::RIM_VIVID, was("back_vivid")),
        (S::RIM_REACH, was("back_falloff")),
        (S::RIM_THROUGH, was("back_reach")),
        (S::RIM_SCATTER, was("back_inside")),
        (S::RIM_RELIEF, was("back_relief")),
        (S::RIM_DUST, was("back_dust")),
        (S::RIM_UNEVEN, bumps.max(zones)),
        (S::RIM_PATCH, patch),
        (S::RIM_DRIFT, drift),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pairs: &[(S, f32)]) -> Vec<f32> {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        v[S::GLOW_LIQUID as usize] = 0.0;
        for (s, x) in pairs {
            v[*s as usize] = *x;
        }
        v
    }

    const AT: ([f32; 4], Option<[f32; 3]>, f32) =
        ([0.0, 0.0, 400.0, 800.0], Some([200.0, 400.0, 180.0]), 0.2);

    fn lights(pairs: &[(S, f32)], t: f64) -> Option<Lights> {
        let (v, mut d) = (set(pairs), Drift::default());
        d.lights(&v, 0.0, AT, &[[1.0; 3]]);
        d.lights(&v, t, AT, &[[1.0; 3]])
    }

    #[test]
    fn the_lamp_and_the_glow_are_each_off_at_nought() {
        assert!(lights(&[], 0.0).is_none());
        let lamp = lights(&[(S::RIM_LIGHT, 100.0)], 0.0).expect("lit");
        assert!(lamp.lamp.is_some() && lamp.glow.is_none());
        let glow = lights(&[(S::GLOW_LIQUID, 1.0)], 0.0).expect("glows");
        assert!(glow.lamp.is_none() && glow.glow.is_some());
    }

    #[test]
    fn only_what_does_something_shows() {
        let acts = |pairs: &[(S, f32)], s| acts(s, &set(pairs));
        assert!(acts(&[], S::RIM_LIGHT) && acts(&[], S::GLOW_LIQUID));
        assert!(!acts(&[], S::RIM_REACH) && !acts(&[], S::GLOW_SPEED));
        let lit = [(S::RIM_LIGHT, 100.0)];
        assert!(acts(&lit, S::RIM_REACH) && !acts(&lit, S::RIM_PATCH));
        assert!(!acts(&lit, S::GLOW_DEPTH));
        let uneven = [(S::RIM_LIGHT, 100.0), (S::RIM_UNEVEN, 50.0)];
        assert!(acts(&uneven, S::RIM_PATCH) && acts(&uneven, S::RIM_DRIFT));
    }

    #[test]
    fn lengths_are_in_mm_and_patches_drift_in_our_time() {
        let set = [
            (S::RIM_LIGHT, 100.0),
            (S::RIM_REACH, 10.0),
            (S::RIM_DRIFT, 30.0),
        ];
        let lamp = lights(&set, 4.0).and_then(|l| l.lamp).expect("lit");
        assert_eq!((lamp.reach, lamp.turned), (50.0, 2.0));
        let set = [(S::RIM_LIGHT, 100.0), (S::RIM_REACH, 300.0)];
        let lamp = lights(&set, 4.0).and_then(|l| l.lamp).expect("lit");
        assert_eq!(lamp.reach, f32::INFINITY);
    }

    #[test]
    fn the_light_saved_before_is_as_bright_now() {
        let carry = |saved: &[(&str, f32)]| {
            carried(|name| saved.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))
        };
        let of = |set: &[(S, f32)], s: S| set.iter().find(|(k, _)| *k == s).expect("set").1;
        assert!(carry(&[("jet_count", 16.0)]).is_empty());
        assert!(carry(&[("back_light", 0.0), ("back_hue", 200.0)]).is_empty());
        let alone = [
            ("back_light", 400.0),
            ("back_beams", 0.0),
            ("back_between", 50.0),
            ("back_falloff", 12.0),
            ("back_uneven_reach", 90.0),
            ("back_bump_size", 20.0),
            ("back_between_follows", 2.0),
        ];
        let set = carry(&alone);
        assert_eq!(of(&set, S::RIM_LIGHT), 200.0);
        assert_eq!(of(&set, S::RIM_LIGHT_FOLLOWS), 2.0);
        assert_eq!(
            (of(&set, S::RIM_REACH), of(&set, S::RIM_THROUGH)),
            (12.0, 3.0)
        );
        assert_eq!(
            (of(&set, S::RIM_UNEVEN), of(&set, S::RIM_PATCH)),
            (90.0, 20.0)
        );
        // Beams at 9 of 22 degrees covered 0.55 of the rim.
        let set = carry(&[("back_light", 100.0)]);
        assert!((of(&set, S::RIM_LIGHT) - 41.0).abs() < 0.1);
    }
}
