//! How an app shows the engine's settings: a slider's stops and the number beside it, and the
//! settings that are one colour together, which an app shows as one row. So every app's settings
//! page steps and reads the same.

use super::argb;
use super::settings::{last_stop, log_scale, Setting, S, SETTINGS};

/// How many stops a smooth slider has, or one over the logarithm.
const SMOOTH: i32 = 1000;
/// The most decimals a number is written with.
const MOST_DECIMALS: i32 = 4;

/// A setting's slider: from `min` to `max`, by `step` (0: smooth), over the value or (`log`) its logarithm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider<'a> {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub log: bool,
    /// What its last stop is called, in place of the number.
    pub last: Option<&'a str>,
}

impl Slider<'static> {
    pub fn of(d: &Setting) -> Self {
        Slider {
            min: d.min,
            max: d.max,
            step: d.step,
            log: log_scale(d.name),
            last: last_stop(d.name),
        }
    }
}

impl Slider<'_> {
    /// It stops at each step, rather than anywhere.
    fn steps(&self) -> bool {
        self.step > 0.0 && !self.log
    }

    /// Its last stop: it goes from 0 to this.
    pub fn stops(&self) -> i32 {
        if !self.steps() {
            return SMOOTH;
        }
        let n = ((self.max - self.min) / self.step).round();
        n.clamp(1.0, 100_000.0) as i32
    }

    /// The stop nearest value `v`.
    pub fn stop(&self, v: f32) -> i32 {
        let t = if self.log {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        };
        // (A log slider's value below its least has no logarithm: the first stop.)
        let t = if t > 0.0 { t.min(1.0) } else { 0.0 };
        (t * self.stops() as f32).round() as i32
    }

    /// The value at stop `k`, on its step; the last stop is the most itself.
    pub fn value(&self, k: i32) -> f32 {
        if k >= self.stops() {
            return self.max;
        }
        let k = k.max(0) as f32;
        let t = k / self.stops() as f32;
        let v = if self.log {
            self.min * (self.max / self.min).powf(t)
        } else if self.steps() {
            self.min + k * self.step
        } else {
            self.min + t * (self.max - self.min)
        };
        v.clamp(self.min, self.max)
    }

    /// `v` as it is written beside it: as many decimals as its step has, three figures for a smooth
    /// one, and its last stop's name there.
    pub fn text(&self, v: f32) -> String {
        if let Some(last) = self.last.filter(|_| v >= self.max) {
            return last.to_string();
        }
        let decimals = if self.step >= 1.0 && !self.log {
            0
        } else if self.steps() {
            (-self.step.log10() - 1e-4).ceil() as i32
        } else if v == 0.0 {
            0
        } else {
            2 - v.abs().log10().floor() as i32
        };
        let text = format!("{v:.*}", decimals.clamp(0, MOST_DECIMALS) as usize);
        // (No "-0".)
        match text.strip_prefix('-') {
            Some(rest) if !rest.contains(|c: char| ('1'..='9').contains(&c)) => rest.to_string(),
            _ => text,
        }
    }
}

/// Settings that are one colour together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    /// What the app asks for it by, and its row's label.
    pub name: &'static str,
    pub label: &'static str,
    /// Its hue, degrees, and its vividness, brightness and opacity, each a share of its most. Without
    /// a setting of its own it is bright, and solid.
    pub hue: S,
    pub vivid: S,
    pub bright: Option<S>,
    pub opacity: Option<S>,
}

/// Every colour but the buckets' (Goo lab's own).
pub const COLOURS: [Colour; 3] = [
    Colour {
        name: "liquid",
        label: "Liquid colour",
        hue: S::LIQUID_HUE,
        vivid: S::LIQUID_SATURATION,
        bright: Some(S::LIQUID_BRIGHTNESS),
        opacity: Some(S::LIQUID_DYE),
    },
    Colour {
        name: "film",
        label: "Film colour",
        hue: S::FILM_HUE,
        vivid: S::FILM_SATURATION,
        bright: Some(S::FILM_BRIGHTNESS),
        opacity: Some(S::FILM_OPACITY),
    },
    Colour {
        name: "rim",
        label: "Rim light colour",
        hue: S::RIM_HUE,
        vivid: S::RIM_VIVID,
        bright: None,
        opacity: None,
    },
];

fn share(vals: &[f32], s: S) -> f32 {
    (vals[s as usize] / SETTINGS[s as usize].max).clamp(0.0, 1.0)
}

impl Colour {
    pub fn named(name: &str) -> Option<&'static Colour> {
        COLOURS.iter().find(|c| c.name == name)
    }

    /// The colour setting `s` is part of.
    pub fn with(s: S) -> Option<&'static Colour> {
        COLOURS.iter().find(|c| c.parts().any(|p| p == s))
    }

    pub fn parts(&self) -> impl Iterator<Item = S> {
        [Some(self.hue), Some(self.vivid), self.bright, self.opacity]
            .into_iter()
            .flatten()
    }

    /// It with the settings `vals`, ARGB (sRGB).
    pub fn of(&self, vals: &[f32]) -> i32 {
        let bright = self.bright.map_or(1.0, |s| share(vals, s));
        let alpha = self.opacity.map_or(1.0, |s| share(vals, s));
        let hue = (vals[self.hue as usize] / 360.0).rem_euclid(1.0);
        let c = super::hsv(hue, share(vals, self.vivid));
        argb(c.map(|c| c * bright), alpha)
    }

    /// Sets it in `vals` to `argb`. The app's own colour (as in `own`, its defaults) is its own
    /// settings again, to the digit. A grey keeps the hue there is, and one with no brightness of its
    /// own takes the bright colour of its hue.
    pub fn set(&self, vals: &mut [f32], own: &[f32], argb: i32) {
        if argb == self.of(own) {
            for s in self.parts() {
                vals[s as usize] = own[s as usize];
            }
            return;
        }
        let [a, r, g, b] = (argb as u32).to_be_bytes().map(|c| f32::from(c) / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let spread = most - least;
        let mut put = |s: S, share: f32| vals[s as usize] = share * SETTINGS[s as usize].max;
        if spread > 0.0 {
            let sixth = if most == r {
                (g - b) / spread
            } else if most == g {
                2.0 + (b - r) / spread
            } else {
                4.0 + (r - g) / spread
            };
            put(self.hue, (sixth / 6.0).rem_euclid(1.0));
        }
        put(self.vivid, if most > 0.0 { spread / most } else { 0.0 });
        if let Some(s) = self.bright {
            put(s, most);
        }
        if let Some(s) = self.opacity {
            put(s, a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::profile;
    use super::*;

    const LOG: Slider = Slider {
        min: 0.01,
        max: 100.0,
        step: 0.0,
        log: true,
        last: None,
    };
    const fn even(min: f32, max: f32, step: f32) -> Slider<'static> {
        let (log, last) = (false, None);
        Slider {
            min,
            max,
            step,
            log,
            last,
        }
    }

    #[test]
    fn a_slider_stops_on_its_steps() {
        let s = even(-1.0, 1.0, 0.05);
        assert_eq!((s.stops(), s.stop(-1.0), s.stop(1.0)), (40, 0, 40));
        assert_eq!(s.text(s.value(s.stop(0.33))), "0.35");
        assert_eq!(even(0.0, 1.0, 0.0).stops(), 1000);
        assert_eq!((LOG.stop(1.0), LOG.stop(0.0), LOG.stop(-3.0)), (500, 0, 0));
        assert!((LOG.value(500) - 1.0).abs() < 1e-4);
        assert_eq!((LOG.value(-4), LOG.value(2000)), (0.01, 100.0));
        // A step that doesn't end at the most: the last stop is still the most.
        let s = even(0.0, 1.0, 0.3);
        assert_eq!((s.stops(), s.value(3)), (3, 1.0));
    }

    /// Each setting of the engine: every stop is a value of its own, and comes back as its stop.
    #[test]
    fn every_settings_stops_go_there_and_back() {
        for d in SETTINGS {
            let s = Slider::of(d);
            for k in [0, 1, s.stops() / 2, s.stops()] {
                assert_eq!(s.stop(s.value(k)), k.min(s.stops()), "{} at {k}", d.name);
            }
            assert!((s.value(s.stops()) - d.max).abs() <= 1e-6 * d.max.abs());
            assert!(!s.text(d.default).is_empty());
        }
    }

    #[test]
    fn a_number_is_written_as_its_step_is() {
        let t = |step, v| even(0.0, 1000.0, step).text(v);
        assert_eq!([t(5.0, 340.0), t(0.5, 2.5)], ["340", "2.5"]);
        assert_eq!([t(0.01, 0.3), t(0.025, 0.1)], ["0.30", "0.10"]);
        let log = [0.0082, 1.25, 340.0, 0.0].map(|v| LOG.text(v));
        assert_eq!(log, ["0.0082", "1.25", "340", "0"]);
        assert_eq!(even(-1.0, 1.0, 0.1).text(-0.01), "0.0");
        let named = Slider {
            last: Some("Off"),
            ..even(0.0, 9.0, 1.0)
        };
        assert_eq!([named.text(9.0), named.text(8.0)], ["Off", "8"]);
    }

    #[test]
    fn a_colour_is_what_it_was_set_to() {
        let own = profile::values("swipely").unwrap();
        for c in &COLOURS {
            for argb in [0x80FF_0000u32, 0xFF12_3456, 0x01FE_DCBA, 0xFF80_8080, 0] {
                let mut vals = own.clone();
                c.set(&mut vals, &own, argb as i32);
                let is = (c.of(&vals) as u32).to_be_bytes();
                let want = argb.to_be_bytes();
                if c.bright.is_some() {
                    for k in 0..4 {
                        assert!(
                            is[k].abs_diff(want[k]) <= 1,
                            "{}: {is:x?} {want:x?}",
                            c.name
                        );
                    }
                } else {
                    assert_eq!(is[0], 255);
                }
            }
            // Its own again, to the digit; a grey keeps the hue.
            let mut vals = own.clone();
            c.set(&mut vals, &own, 0xFF80_8080u32 as i32);
            assert_eq!(vals[c.hue as usize], own[c.hue as usize]);
            assert_eq!(vals[c.vivid as usize], 0.0);
            c.set(&mut vals, &own, c.of(&own));
            assert_eq!(vals, own);
        }
        assert_eq!(Colour::with(S::FILM_OPACITY), Colour::named("film"));
        assert!(Colour::named("none").is_none() && Colour::with(S::DEPTH).is_none());
    }
}
