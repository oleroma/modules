//! The app tabs: each app's goo profile (`engine::host::profile`), the file it's saved to in this
//! repository, and what the app on this PC has set itself.

use std::path::{Path, PathBuf};

use engine::host::settings::{FeatureSize, S, SETTINGS, lab_only};
use engine::host::{Mode, perf, profile};
use engine::material::Layer;

/// The tabs: Goo lab's own settings, then one per app.
pub const TABS: [&str; 3] = ["Lab", "Oryx", "Swipely"];

/// The app a tab is (its repository's name), none for the lab's own.
pub fn app(tab: usize) -> Option<&'static str> {
    match tab {
        1 => Some("oryx-win"),
        2 => Some("swipely"),
        _ => None,
    }
}

/// The shape an app's goo has (the Shape setting): Oryx's input, swipely's round dot.
pub fn shape(app: &str) -> f32 {
    if app == "oryx-win" { 3.0 } else { 0.0 }
}

/// The profiles' folder in this repository (`engine/rust/src/host/profiles`), found above the
/// running exe or the working folder.
fn folder() -> Option<PathBuf> {
    // The installed Goo lab runs outside the repository: then the checkout it was built from.
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let starts = [
        std::env::current_exe().ok(),
        std::env::current_dir().ok(),
        Some(built),
    ];
    for start in starts.into_iter().flatten() {
        for dir in start.ancestors() {
            let p = dir.join("engine/rust/src/host/profiles");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    None
}

/// Where `app`'s profile is saved in this repository.
pub fn file(app: &str) -> Option<PathBuf> {
    folder().map(|f| f.join(format!("{app}.json")))
}

/// `app`'s profile as saved: the repository's file, else the one built into this engine.
pub fn load(app: &str) -> Vec<f32> {
    file(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| profile::read(&t).ok())
        .or_else(|| profile::values(app))
        .unwrap_or_else(|| SETTINGS.iter().map(|s| s.default).collect())
}

/// Saves `app`'s profile in this repository: it ships with the next engine release (or live
/// engine push), and the app's settings left at their defaults follow it.
pub fn save(app: &str, vals: &[f32]) -> Result<PathBuf, String> {
    let p = file(app).ok_or("can't find this repository's engine/rust/src/host/profiles")?;
    std::fs::write(&p, profile::write(app, vals)).map_err(|e| e.to_string())?;
    Ok(p)
}

/// What the app on this PC has set itself, away from its defaults: each such setting (by
/// index) and its value. `None` when it can't be read.
pub fn current(app: &str) -> Option<Vec<(usize, f32)>> {
    match app {
        "oryx-win" => oryx(&oryx_config()?),
        _ => None,
    }
}

/// Where the app's own setup is read from, to say so.
pub fn source(app: &str) -> String {
    match app {
        "oryx-win" => {
            oryx_config().map_or("Oryx's config.json".into(), |p| p.display().to_string())
        }
        _ => "not readable yet".into(),
    }
}

fn oryx_config() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Oryx").join("config.json"))
}

/// Oryx's gel body and skin settings as it saved them before its "engine" object: the old key, the
/// engine's setting and what the old value is times. Oryx still reads one while "engine" has none.
const ORYX_OLD: [(&str, S, f32); 7] = [
    ("gooOvershoot", S::GEL_ELASTICITY, 1.0),
    ("gooSquash", S::GEL_SOFTNESS, 1.0),
    ("gooStiffness", S::GEL_STIFFNESS, 1.0),
    ("gooDamping", S::GEL_DAMPING, 1.0),
    ("gooTension", S::GEL_TENSION, 1.0),
    ("gooLiquidPush", S::GEL_LIQUID_RIM, 1.0),
    ("gooSkinTight", S::SKIN_TIGHT, 0.01),
];

/// Oryx's own settings in its config.json, as Oryx reads them: those changed in Oryx, by the
/// engine's names in its "engine" object, else as older versions saved them ([`ORYX_OLD`], and
/// "gravity" for Wave speed), each held in its range. No file: nothing changed yet.
fn oryx(path: &Path) -> Option<Vec<(usize, f32)>> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        read => read.ok()?,
    };
    let file: serde_json::Value = serde_json::from_str(&text).ok()?;
    file.as_object()?;
    let num = |v: &serde_json::Value| v.as_f64().map(|x| x as f32);
    let engine = &file["engine"];
    let old = |i: usize| {
        let (key, _, times) = ORYX_OLD.iter().find(|(_, s, _)| *s as usize == i)?;
        Some(num(&file[*key])? * times)
    };
    let wave = |i: usize| {
        if i != S::WAVE as usize {
            return None;
        }
        let gravity = num(&engine["gravity"])?;
        let depth = num(&engine["depth"]).or_else(|| Some(profile::values("oryx-win")?[S::DEPTH as usize]))?;
        Some(Layer::wave_of(gravity, depth))
    };
    // Feature size (before engine 0.54), at the level Oryx runs at: what it set.
    let feature = |i: usize| {
        let has = |n: &str| num(&engine[n]);
        if ![S::FINGER_WIDTH, S::POUR_WIDTH, S::SPARKLE_SIZE].iter().any(|s| *s as usize == i) {
            return None;
        }
        let size = FeatureSize::saved(has)?;
        let mut vals = profile::values("oryx-win")?;
        for (v, d) in vals.iter_mut().zip(SETTINGS) {
            *v = has(d.name).map_or(*v, |x| x.clamp(d.min, d.max));
        }
        let cell = perf::budget(&vals, perf::Level::of(&vals, Mode::Normal)).detail;
        size.carry(has, cell, true, &mut vals);
        Some(vals[i])
    };
    let set = SETTINGS.iter().enumerate().filter(|(_, d)| !lab_only(d.name));
    Some(
        set.filter_map(|(i, d)| {
            let v = feature(i).or_else(|| num(&engine[d.name])).or_else(|| old(i)).or_else(|| wave(i))?;
            Some((i, v.clamp(d.min, d.max)))
        })
        .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oryx_reads_its_own_settings() {
        let dir = std::env::temp_dir().join("goo-lab-apps-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let read = |text: &str| -> Vec<(&str, f32)> {
            std::fs::write(&p, text).unwrap();
            let mut got: Vec<_> = oryx(&p).unwrap().iter().map(|&(i, v)| (SETTINGS[i].name, v)).collect();
            got.sort_by_key(|&(name, _)| name);
            got
        };
        // Review 2026-12-22, 32: Oryx keeps them under "engine", each held in its range.
        let now = r#"{"gooCompress": 50, "engine": {"wave": 12.5, "nu": 0.5, "shallow": 7, "gone": 1, "zoom": 3}, "theme": "dark"}"#;
        assert_eq!(read(now), [("nu", 0.5), ("shallow", 1.0), ("wave", 12.5)]);
        assert_eq!(read(r#"{"theme": "dark"}"#), [], "nothing set: it follows its defaults");
        // Older files, as Oryx still reads them: a new name stands over its old one.
        let older = r#"{"gooSkinTight": 50, "gooDamping": 90, "gooTension": 10, "engine": {"gel_damping": 120}}"#;
        assert_eq!(read(older), [("gel_damping", 120.0), ("gel_tension", 10.0), ("skin_tight", 0.5)]);
        let wave = Layer::wave_of(0.02, 2.0);
        assert_eq!(read(r#"{"engine": {"gravity": 0.02, "depth": 2}}"#), [("depth", 2.0), ("wave", wave)]);
        assert_eq!(read(r#"{"engine": {"gravity": 0.02, "wave": 9}}"#), [("wave", 9.0)]);
        // Depth not set: Oryx's own default.
        let depth = profile::values("oryx-win").unwrap()[S::DEPTH as usize];
        assert_eq!(read(r#"{"engine": {"gravity": 0.02}}"#), [("wave", Layer::wave_of(0.02, depth))]);
        // Feature size (one setting for several effects until 0.54), in px, 14 at Balanced's 1.82 px
        // cells and at a level of its own, and in cells.
        let size = profile::values("oryx-win").unwrap()[S::SPARKLE_SIZE as usize];
        let widths = |cells: f32| [("finger_width", cells), ("pour_width", cells)];
        assert_eq!(read(r#"{"engine": {"feature": 14}}"#)[..2], widths(7.7));
        let smooth = read(r#"{"engine": {"feature": 14, "power": 3}}"#);
        assert_eq!(smooth, [widths(10.8)[0], widths(10.8)[1], ("power", 3.0), ("sparkle_size", size)]);
        let half = read(r#"{"engine": {"feature_cells": 3.85, "pour_width": 20, "sparkle_size": 2}}"#);
        assert_eq!(half, [("finger_width", 3.9), ("pour_width", 20.0), ("sparkle_size", 1.0)]);
        std::fs::remove_file(&p).unwrap();
        assert_eq!(oryx(&p), Some(Vec::new()), "Oryx has saved nothing yet");
    }

    #[test]
    fn the_profiles_are_found_and_read() {
        assert!(file("oryx-win").is_some_and(|p| p.is_file()));
        assert_eq!(load("oryx-win"), profile::values("oryx-win").unwrap());
    }
}
