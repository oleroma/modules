//! The light behind the solid in a gas (Olex 2026-12-31: "a light source behind our vinyl that will
//! shoot light of different intensity in random patterns ... and it will naturally light up our gas").
//! It leaves the solid's rim in beams, which come, swell and die as the jets do ([`super::jets`]), of
//! chance strengths and widths of their own. What the gas does with that light is the solver's
//! (`gpu::light`): this says what the lamp gives, from the settings ([`settings::BACKLIGHT`]).

use super::jets::{Control, Jets, Random};
use super::settings::{S, SETTINGS};
use crate::gpu::light::Lamp;

/// How much of its life a beam takes to swell and to die away.
const SWELL: f32 = 0.4;
/// The solid's radius where the gas has none, a share of its grid's smaller side: the lamp itself.
const BARE: f32 = 0.05;

/// The beams as settings `v` ([`SETTINGS`]' order) have them; none: the lamp is off.
fn beams(v: &[f32]) -> Option<Control> {
    let g = |s: S| v[s as usize];
    let share = |s: S| g(s) / 100.0;
    (g(S::BACK_LIGHT) > 0.0).then(|| Control {
        count: g(S::BACK_BEAMS).round() as usize,
        strength: 0.0,
        gas: 1.0,
        width: g(S::BACK_WIDTH).max(SETTINGS[S::BACK_WIDTH as usize].min),
        strands: 1.0,
        haze: share(S::BACK_BETWEEN),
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
        music: None,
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
        | S::BACK_REACH
        | S::BACK_INSIDE
        | S::BACK_DUST
        | S::BACK_BEAMS
        | S::BACK_BETWEEN => true,
        _ => v[S::BACK_BEAMS as usize] > 0.5,
    }
}

/// One gas's lamp: its beams' clocks.
#[derive(Default)]
pub struct Backlight {
    beams: Jets,
}

impl Backlight {
    /// The lamp at time `t` (s) as settings `v` have it, behind the solid `body` in a gas that lies in
    /// `rect` (design units, `mm` millimetres each) and is of the linear colour `gas`; none: off.
    pub fn lamp(
        &mut self,
        v: &[f32],
        t: f64,
        (rect, body, mm): ([f32; 4], Option<[f32; 3]>, f32),
        gas: [f32; 3],
    ) -> Option<Lamp> {
        let c = beams(v)?;
        self.beams.advance(&c, t);
        let g = |s: S| v[s as usize];
        let power = g(S::BACK_LIGHT) / 100.0;
        let hue = super::hsv(g(S::BACK_HUE) / 360.0, g(S::BACK_VIVID) / 100.0);
        let [x, y, w, h] = rect;
        let bare = [x + w / 2.0, y + h / 2.0, BARE * w.min(h)];
        Some(Lamp {
            rim: self.beams.rim(&c, &[]).iter().map(|r| r[0]).collect(),
            colour: hue.map(|c| linear(c) * power),
            gas,
            reach: g(S::BACK_REACH) / mm.max(1e-6),
            inside: g(S::BACK_INSIDE) / 100.0,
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
    use crate::gpu::light::RAYS;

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
        assert!(Backlight::default().lamp(&v, 0.0, AT, [1.0; 3]).is_none());
        assert!(acts(S::BACK_LIGHT, &v) && !acts(S::BACK_REACH, &v));
        let v = set(&[(S::BACK_LIGHT, 100.0), (S::BACK_BEAMS, 0.0)]);
        assert!(acts(S::BACK_REACH, &v) && !acts(S::BACK_WIDTH, &v));
    }

    #[test]
    fn the_beams_are_uneven_and_change() {
        let v = set(&[(S::BACK_LIGHT, 100.0), (S::BACK_REACH, 30.0)]);
        let mut b = Backlight::default();
        let rims: Vec<Vec<f32>> = (0..120)
            .filter_map(|k| b.lamp(&v, f64::from(k) / 30.0, AT, [1.0; 3]))
            .inspect(|l| assert_eq!((l.rim.len(), l.reach), (RAYS, 150.0)))
            .map(|l| l.rim)
            .collect();
        let most = |r: &[f32]| r.iter().copied().fold(0.0, f32::max);
        let least = |r: &[f32]| r.iter().copied().fold(f32::MAX, f32::min);
        assert!(rims.iter().any(|r| most(r) > 4.0 * least(r)));
        let moved = rims[0].iter().zip(&rims[119]).map(|(a, b)| (a - b).abs());
        assert!(moved.fold(0.0, f32::max) > 0.2);
    }
}
