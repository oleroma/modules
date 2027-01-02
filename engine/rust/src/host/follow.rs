//! Settings that follow the music: each that may ([`FOLLOWS`]) has its own control of what it follows
//! ([`Source`]) and by how much, the same everywhere (Olex 2027-01-01: "each parameter that can be
//! driven by music loudness, mid high and lows ... should have that near them"). How loud each is now
//! comes from the gas's ear ([`super::music::Ear::beats`]).

use super::settings::{last_stop, Follows, BY_DEVICE, FOLLOWS, S, SETTINGS};

/// What in the music a setting follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Loudness,
    Lows,
    Mids,
    Highs,
}

impl Source {
    pub const ALL: [Source; 4] = [Source::Loudness, Source::Lows, Source::Mids, Source::Highs];
    /// The choices as a page shows them: nothing, then each of [`Source::ALL`].
    pub const NAMES: &'static [&'static str] = &["None", "Loudness", "Lows", "Mids", "Highs"];

    /// The one a setting's value `v` stands for.
    fn of(v: f32) -> Option<Source> {
        let k = (v.round().max(0.0) as usize).checked_sub(1)?;
        Source::ALL.get(k).copied()
    }
}

/// How hard each of [`Source::ALL`] beats now, 0 (silence) to 1 (a full beat).
pub type Beats = [f32; 4];

/// What `f`'s setting follows with settings `v`; none when nothing would move it: one at 0 stays there,
/// and one at a last stop that stands for more than its number stays at that.
fn source(f: &Follows, v: &[f32]) -> Option<Source> {
    let (x, d) = (v[f.setting as usize], &SETTINGS[f.setting as usize]);
    let held = x == 0.0 || (last_stop(d.name).is_some() && x >= d.max);
    Source::of(v[f.source as usize]).filter(|_| !held)
}

/// How many times itself a setting is that moves `by` at a beat of `beat`.
fn times(by: f32, beat: f32) -> f32 {
    if by >= 0.0 {
        1.0 + by * beat
    } else {
        1.0 / (1.0 - by * beat)
    }
}

/// Settings `v` as the music's `beats` leave them now. One may go past its slider's end, never below
/// its start.
pub fn driven(v: &[f32], beats: &Beats) -> Vec<f32> {
    let mut now = v.to_vec();
    for f in &FOLLOWS {
        let Some(from) = source(f, v) else { continue };
        let (k, d) = (f.setting as usize, &SETTINGS[f.setting as usize]);
        let x = v[k] * times(v[f.by as usize], beats[from as usize]);
        let x = if d.min < 0.0 { x } else { x.max(d.min) };
        now[k] = if last_stop(d.name).is_some() {
            x.min(d.max - d.step)
        } else {
            x
        };
    }
    now
}

/// Moves settings `v` as the device's `volume` (0..1) does: up from where they are at 0, and only while it
/// may (Olex 2027-01-02: "sliders that can increase strength of the jets based on device volume").
pub fn by_device(v: &mut [f32], volume: f32) {
    if v[S::DEVICE_VOLUME as usize] < 0.5 {
        return;
    }
    for (s, by) in BY_DEVICE {
        v[s as usize] *= 1.0 + v[by as usize] / 100.0 * volume;
    }
}

/// Whether any setting follows the music with settings `v`.
pub fn any(v: &[f32]) -> bool {
    FOLLOWS.iter().any(|f| source(f, v).is_some())
}

/// Whether `f`'s own controls do anything with settings `v`, its setting doing something: what it
/// follows does unless nothing would move it, and by how much once it follows something.
pub fn acts(f: &Follows, s: S, v: &[f32]) -> bool {
    if s == f.by {
        return source(f, v).is_some();
    }
    // (As if it followed something.)
    let mut asked = v.to_vec();
    asked[f.source as usize] = 1.0;
    source(f, &asked).is_some()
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

    const LOWS: f32 = 2.0;
    const BEAT: Beats = [0.0, 1.0, 0.0, 0.0];

    #[test]
    fn a_setting_moves_with_what_it_follows_and_no_other_does() {
        let v = set(&[(S::JET_POWER_FOLLOWS, LOWS), (S::JET_POWER_BY, 0.6)]);
        let now = driven(&v, &BEAT);
        assert_eq!(now[S::JET_POWER as usize], 50.0 * 1.6);
        let moved = now.iter().zip(&v).filter(|(a, b)| a != b).count();
        assert_eq!(moved, 1);
        assert_eq!(driven(&v, &[1.0, 0.0, 1.0, 1.0]), v, "the lows are silent");
        assert_eq!(
            driven(&set(&[]), &[1.0; 4]),
            set(&[]),
            "nothing follows yet"
        );
        assert!(any(&v) && !any(&set(&[])));
    }

    #[test]
    fn the_devices_volume_moves_the_jets_only_when_asked_and_never_stops_them() {
        let at = |on: f32, volume: f32| {
            let mut v = set(&[
                (S::DEVICE_VOLUME, on),
                (S::DEVICE_POWER, 200.0),
                (S::DEVICE_WIDTH, 50.0),
                (S::DEVICE_GAS, 0.0),
            ]);
            by_device(&mut v, volume);
            [S::JET_POWER, S::JET_GAS, S::JET_WIDTH].map(|s| v[s as usize])
        };
        let set = at(0.0, 0.0);
        assert_eq!(at(0.0, 1.0), set, "off");
        assert_eq!(at(1.0, 0.0), set, "silent");
        let [power, gas, width] = set;
        assert_eq!(at(1.0, 0.5), [2.0 * power, gas, 1.25 * width]);
        assert_eq!(at(1.0, 1.0), [3.0 * power, gas, 1.5 * width]);
    }

    #[test]
    fn below_nought_it_divides_and_nought_stays() {
        let v = set(&[(S::JET_POWER_FOLLOWS, LOWS), (S::JET_POWER_BY, -1.0)]);
        assert_eq!(driven(&v, &BEAT)[S::JET_POWER as usize], 25.0);
        let v = set(&[(S::SWIRL, 0.0), (S::SWIRL_FOLLOWS, LOWS)]);
        assert_eq!(driven(&v, &BEAT), v);
    }

    #[test]
    fn what_never_ends_stays_so_and_what_ends_never_becomes_endless() {
        let ever = SETTINGS[S::JET_LIFE as usize].max;
        let life = |s: f32| {
            let v = set(&[
                (S::JET_LIFE, s),
                (S::JET_LIFE_FOLLOWS, LOWS),
                (S::JET_LIFE_BY, 3.0),
            ]);
            driven(&v, &BEAT)[S::JET_LIFE as usize]
        };
        assert_eq!(life(ever), ever);
        assert!(life(0.9 * ever) < ever);
    }

    #[test]
    fn the_choices_are_the_sources() {
        assert_eq!(Source::NAMES.len(), Source::ALL.len() + 1);
        assert_eq!(Source::of(0.0), None);
        assert_eq!(Source::of(1.0), Some(Source::Loudness));
        assert_eq!(Source::of(4.0), Some(Source::Highs));
        assert_eq!(Source::of(9.0), None);
    }
}
