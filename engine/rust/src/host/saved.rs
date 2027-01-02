//! An app's saved settings brought up to the engine in use: those an older engine had under another
//! name, or that several settings do the work of now, come out as today's, so what the user set looks
//! and moves as it did. The app saves settings by name and knows nothing of which were renamed.

use super::perf::{self, Level};
use super::profile;
use super::settings::{FeatureSize, S, SETTINGS};
use crate::governor::Mode;
use crate::material::Layer;

/// Gravity, until Wave speed replaced it (0.48).
const GRAVITY: &str = "gravity";
/// Feature size, in px until 0.53 and in cells until 0.54 ([`FeatureSize`]).
const FEATURE: [&str; 2] = ["feature", "feature_cells"];

/// What a saved set of settings comes to ([`restore`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restored {
    /// Every setting's value, in [`SETTINGS`]' order.
    pub vals: Vec<f32>,
    /// What the old ones became: for the app to save...
    pub became: Vec<(S, f32)>,
    /// ...and the old ones' names, to forget once it did. A name this engine doesn't know at all
    /// isn't among them: a newer engine's, which may come back.
    pub gone: Vec<String>,
}

impl Restored {
    /// As JSON: `{"vals":[…],"became":{"wave":…},"gone":["gravity"]}`.
    pub fn json(&self) -> String {
        let vals: Vec<_> = self.vals.iter().map(f32::to_string).collect();
        let became = |(s, v): &(S, f32)| format!("\"{}\":{v}", SETTINGS[*s as usize].name);
        let became: Vec<_> = self.became.iter().map(became).collect();
        // (Each a name this module knows: nothing in it to escape.)
        let gone: Vec<_> = self.gone.iter().map(|n| format!("\"{n}\"")).collect();
        format!(
            "{{\"vals\":[{}],\"became\":{{{}}},\"gone\":[{}]}}",
            vals.join(","),
            became.join(","),
            gone.join(",")
        )
    }
}

/// Whether `name` is one an older engine's gas had (an engine without the graphics chip has no gas).
fn of_a_gas(_name: &str) -> bool {
    #[cfg(feature = "gpu")]
    return super::gas::was(_name);
    #[cfg(not(feature = "gpu"))]
    false
}

fn place(name: &str) -> Option<usize> {
    SETTINGS.iter().position(|d| d.name == name)
}

/// The settings `app` saved, by name, as they are in this engine; one not saved is the app's own
/// ([`profile::values`]). `None`: no such app.
pub fn restore(app: &str, saved: &[(String, f32)]) -> Option<Restored> {
    let mut vals = profile::values(app)?;
    let of = |name: &str| saved.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    let mut gone = Vec::new();
    for (name, v) in saved {
        if let Some(k) = place(name) {
            vals[k] = v.clamp(SETTINGS[k].min, SETTINGS[k].max);
        } else if name == GRAVITY || FEATURE.contains(&&name[..]) || of_a_gas(name) {
            gone.push(name.clone());
        }
    }
    let before = vals.clone();
    if let (Some(gravity), None) = (of(GRAVITY), of("wave")) {
        let d = &SETTINGS[S::WAVE as usize];
        let wave = Layer::wave_of(gravity, vals[S::DEPTH as usize]);
        vals[S::WAVE as usize] = wave.clamp(d.min, d.max);
    }
    if let Some(size) = FeatureSize::saved(of) {
        let cell = perf::budget(&vals, Level::of(&vals, Mode::Normal)).detail;
        // (Swipely's liquid is a dot, whose sparkles never went by it.)
        size.carry(of, cell, app != "swipely", &mut vals);
    }
    #[cfg(feature = "gpu")]
    {
        let now = vals.clone();
        for (s, v) in super::gas::carried(|n| of(n).or_else(|| place(n).map(|k| now[k]))) {
            vals[s as usize] = v;
        }
    }
    // (Not what does nothing in this app: it keeps no such setting.)
    let idle = profile::idle(app);
    let became = (0..vals.len())
        .filter(|&k| vals[k] != before[k] && !idle.contains(&SETTINGS[k].name))
        .filter_map(|k| S::of(k).map(|s| (s, vals[k])))
        .collect();
    Some(Restored { vals, became, gone })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::json::Json;

    fn restored(app: &str, saved: &[(&str, f32)]) -> Restored {
        let saved: Vec<_> = saved.iter().map(|&(n, v)| (n.to_string(), v)).collect();
        restore(app, &saved).expect("an app")
    }
    fn became(r: &Restored) -> Vec<(&'static str, f32)> {
        let name = |s: S| SETTINGS[s as usize].name;
        r.became.iter().map(|&(s, v)| (name(s), v)).collect()
    }

    #[test]
    fn saved_settings_are_as_saved_and_the_rest_the_apps() {
        let r = restored("oryx-win", &[("depth", 2.0), ("of_a_newer_engine", 3.0)]);
        let mut own = profile::values("oryx-win").unwrap();
        own[S::DEPTH as usize] = 2.0;
        assert_eq!(r.vals, own);
        assert!(r.became.is_empty() && r.gone.is_empty(), "{r:?}");
        assert!(restore("none such", &[]).is_none());
    }

    #[test]
    fn gravity_is_the_wave_speed_it_gave_at_the_saved_depth() {
        let r = restored("oryx-win", &[("gravity", 0.2), ("depth", 2.0)]);
        assert_eq!(became(&r), [("wave", Layer::wave_of(0.2, 2.0))]);
        assert_eq!(r.gone, ["gravity"]);
        let json = Json::parse(&r.json()).expect("JSON");
        let wave = json.get("became").and_then(|b| b.get("wave")?.num());
        assert_eq!(wave.map(|v| v as f32), Some(Layer::wave_of(0.2, 2.0)));
        // Wave speed set since stays.
        let r = restored("oryx-win", &[("gravity", 0.2), ("wave", 90.0)]);
        assert_eq!(r.vals[S::WAVE as usize], 90.0);
        assert!(r.became.is_empty());
        assert_eq!(r.gone, ["gravity"]);
    }

    #[test]
    fn feature_size_is_the_settings_it_became_at_the_saved_levels_cells() {
        // Smooth, its cells 2 px: 8 px is 4 cells.
        let saved = [("power", 3.0), ("smooth_detail", 2.0), ("feature", 8.0)];
        let r = restored("swipely", &saved);
        assert_eq!(became(&r), [("pour_width", 4.0)], "no Finger width there");
        assert_eq!(r.gone, ["feature"]);
        // In a shape the sparkles were as many times their Size.
        let names: Vec<_> = became(&restored("oryx-win", &saved))
            .iter()
            .map(|b| b.0)
            .collect();
        assert!(names.contains(&"sparkle_size"), "{names:?}");
    }

    #[test]
    fn what_an_old_one_became_restores_to_the_same() {
        let old = [
            ("gravity", 0.2),
            ("feature_cells", 9.0),
            ("music_power", 50.0),
            ("back_light", 100.0),
        ];
        let r = restored("oryx-win", &old);
        assert_eq!(r.gone.len(), if cfg!(feature = "gpu") { 4 } else { 2 });
        let again = restored("oryx-win", &became(&r));
        assert_eq!(again.vals, r.vals);
        assert!(again.became.is_empty() && again.gone.is_empty());
    }
}
