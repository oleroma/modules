//! The app tabs: each app's goo profile (`engine::host::profile`), the file it's saved to in this
//! repository, and what the app on this PC has set itself.

use std::path::{Path, PathBuf};

use engine::host::profile;
use engine::host::settings::SETTINGS;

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

/// Oryx's own settings in its config.json, as profile values (keys made of several, like its
/// ripple in px, are left out).
fn oryx(path: &Path) -> Option<Vec<(usize, f32)>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let obj = v.as_object()?;
    Some(
        obj.iter()
            .filter_map(|(k, v)| profile::from_app("oryx-win", k, v.as_f64()? as f32))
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
        // Its Density is no setting here any more; its Compressibility reads as Wave speed.
        std::fs::write(
            &p,
            r#"{"gooDensity": 150, "gooCompress": 50, "gooRipple": 20, "theme": "dark"}"#,
        )
        .unwrap();
        let got = oryx(&p).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(SETTINGS[got[0].0].name, "wave");
        assert!((got[0].1 - 6.64 * 2f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn the_profiles_are_found_and_read() {
        assert!(file("oryx-win").is_some_and(|p| p.is_file()));
        assert_eq!(load("oryx-win"), profile::values("oryx-win").unwrap());
    }
}
