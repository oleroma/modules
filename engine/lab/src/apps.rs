//! The app tabs: each app's goo profile (`engine::host::profile`), the file it's saved to in this
//! repository, and what the app on this PC has set itself.

use std::path::{Path, PathBuf};

use engine::host::profile;
use engine::host::settings::{SETTINGS, lab_only};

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

/// Oryx's own settings in its config.json: the engine's settings by name, those set in Oryx, in
/// its "engine" object. (The older goo… keys beside it are left over: Oryx reads them no more.)
fn oryx(path: &Path) -> Option<Vec<(usize, f32)>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    v.as_object()?;
    let Some(own) = v["engine"].as_object() else {
        return Some(Vec::new());
    };
    Some(
        SETTINGS
            .iter()
            .enumerate()
            .filter(|(_, d)| !lab_only(d.name))
            .filter_map(|(i, d)| Some((i, own.get(d.name)?.as_f64()? as f32)))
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
        // Review 2026-12-22, 32: Oryx keeps them under "engine", and its older keys stay behind.
        std::fs::write(
            &p,
            r#"{"gooCompress": 50, "engine": {"wave": 12.5, "nu": 0.5, "gone": 1, "zoom": 3}, "theme": "dark"}"#,
        )
        .unwrap();
        let mut got: Vec<(&str, f32)> = oryx(&p).unwrap().iter().map(|&(i, v)| (SETTINGS[i].name, v)).collect();
        got.sort_by_key(|&(name, _)| name);
        assert_eq!(got, [("nu", 0.5), ("wave", 12.5)]);
        std::fs::write(&p, r#"{"theme": "dark"}"#).unwrap();
        assert_eq!(oryx(&p), Some(Vec::new()), "nothing set: it follows its defaults");
    }

    #[test]
    fn the_profiles_are_found_and_read() {
        assert!(file("oryx-win").is_some_and(|p| p.is_file()));
        assert_eq!(load("oryx-win"), profile::values("oryx-win").unwrap());
    }
}
