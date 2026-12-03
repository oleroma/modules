//! App profiles: each app's defaults for the goo's settings, set in Goo lab and shipped in the
//! engine. An app shows its own settings, in its own names and units; a setting the user never
//! changed takes its default from here, so a new engine (or a live engine push) brings new
//! defaults, while a setting the user changed stays as set until "Reset to defaults".
//!
//! A profile is a JSON file in `profiles/` (`{"settings": {"density": 1.37, ...}}`, the names of
//! [`SETTINGS`]); a setting it leaves out takes the list's own default. [`AppKey`] tables say
//! how each app's own settings read from it.

use super::settings::{lab_only, SETTINGS};
use crate::bank::json::Json;

/// The apps with a profile, by the name their repository has.
pub const APPS: [&str; 2] = ["oryx-win", "swipely"];

/// The profiles as shipped.
fn shipped(app: &str) -> Option<&'static str> {
    match app {
        "oryx-win" => Some(include_str!("profiles/oryx-win.json")),
        "swipely" => Some(include_str!("profiles/swipely.json")),
        _ => None,
    }
}

/// A profile's text read: every setting's value in [`SETTINGS`]' order, the list's default
/// where it names none (held in range). `Err` says what's wrong.
pub fn read(text: &str) -> Result<Vec<f32>, String> {
    let json = Json::parse(text).ok_or("isn't valid JSON")?;
    let Json::Obj(top) = json else {
        return Err("should be one { } object".into());
    };
    let mut vals: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
    let Some((_, Json::Obj(given))) = top.iter().find(|(k, _)| k == "settings") else {
        return Err("has no \"settings\" object".into());
    };
    for (name, v) in given {
        if lab_only(name) {
            continue;
        }
        if let (Some(k), Some(x)) = (SETTINGS.iter().position(|s| s.name == name), v.num()) {
            let s = &SETTINGS[k];
            let x = x as f32;
            if x.is_finite() {
                vals[k] = x.clamp(s.min, s.max);
            }
        }
    }
    Ok(vals)
}

/// An app's profile as shipped in this engine; `None` for an app with none.
pub fn values(app: &str) -> Option<Vec<f32>> {
    shipped(app).and_then(|t| read(t).ok())
}

/// A profile's text for `vals` (in [`SETTINGS`]' order): every setting but Goo lab's own, a line
/// each, as Goo lab saves it.
pub fn write(app: &str, vals: &[f32]) -> String {
    let s = format!("{{\n  \"app\": \"{app}\",\n  \"settings\": {{\n");
    let lines: Vec<String> = SETTINGS
        .iter()
        .zip(vals)
        .filter(|(d, _)| !lab_only(d.name))
        .map(|(d, v)| format!("    \"{}\": {}", d.name, fmt(*v)))
        .collect();
    s + &lines.join(",\n") + "\n  }\n}\n"
}

/// A number as short as it reads back the same.
fn fmt(v: f32) -> String {
    for p in 0..9 {
        let t = format!("{v:.p$}");
        if t.parse::<f32>().ok() == Some(v) {
            return t;
        }
    }
    format!("{v}")
}

/// How a setting made of several reads: from a profile value by name.
pub type Made = fn(&dyn Fn(&str) -> f32) -> f32;

/// One of an app's own settings and how it reads from a profile: the profile's value of
/// `setting` times `scale`, or `from` when it's made of several.
pub struct AppKey {
    pub key: &'static str,
    pub setting: &'static str,
    pub scale: f32,
    pub from: Option<Made>,
}

const fn k(key: &'static str, setting: &'static str, scale: f32) -> AppKey {
    AppKey {
        key,
        setting,
        scale,
        from: None,
    }
}

/// Oryx's settings (its config.json keys, Settings → Animation), each a whole number in its
/// units. Those not here (the gel body, the frame rate, saver mode) are Oryx's own.
pub const ORYX: &[AppKey] = &[
    k("gooDensity", "density", 100.0),
    k("gooViscosity", "viscosity", 1.0),
    k("gooFlowIndex", "flow", 100.0),
    k("gooCompress", "compress", 100.0),
    k("gooTemperature", "temperature", 1.0),
    k("gooSlip", "slip", 100.0),
    k("gooLiquidEddies", "eddies", 100.0),
    k("gooShake", "shake", 100.0),
    k("gooCarry", "carry", 100.0),
    k("gooMoveSwirls", "move_swirls", 100.0),
    k("gooTyping", "typing", 100.0),
    k("gooShallow", "shallow", 100.0),
    k("gooShallowDrag", "shallow_drag", 100.0),
    k("gooShallowSoftness", "shallow_soft", 100.0),
    k("gooShallowRise", "shallow_rise", 1000.0),
    k("gooSparkles", "sparkles", 100.0),
    k("gooSparkleNumber", "sparkle_count", 1.0),
    k("gooSparkleSize", "sparkle_size", 100.0),
    k("gooTwinkle", "twinkle", 100.0),
    k("gooInkPour", "ink_pour", 100.0),
    k("gooInkSpread", "ink_spread", 100.0),
    k("gooInkSaturation", "ink_saturation", 100.0),
    k("gooRate", "rate", 1.0),
    // Oryx's grid: a ripple in px (Cell size times Ripple's cells), and cells across the dot's
    // span of 5.2 ripples.
    AppKey {
        key: "gooRipple",
        setting: "",
        scale: 1.0,
        from: Some(|v| v("cell") * v("ripple")),
    },
    AppKey {
        key: "gooLiquidCells",
        setting: "",
        scale: 1.0,
        from: Some(|v| v("ripple") * 2.0 * crate::fluid::FluidCore::MIN_R),
    },
];

/// The table of `app`'s own settings.
pub fn keys(app: &str) -> &'static [AppKey] {
    match app {
        "oryx-win" => ORYX,
        _ => &[],
    }
}

/// What `key`, one of `app`'s own settings, is in the profile `vals`, in the app's units
/// (rounded: the apps keep whole numbers).
pub fn app_value(app: &str, key: &str, vals: &[f32]) -> Option<f32> {
    let a = keys(app).iter().find(|a| a.key == key)?;
    let get = |name: &str| {
        SETTINGS
            .iter()
            .position(|s| s.name == name)
            .map_or(0.0, |i| vals[i])
    };
    let v = match a.from {
        Some(f) => f(&get),
        None => get(a.setting) * a.scale,
    };
    Some(v.round())
}

/// A profile value from one of the app's own settings (`v` in its units), the inverse of
/// [`app_value`]: what Goo lab shows for an app's current setup. `None` for keys made of several.
pub fn from_app(app: &str, key: &str, v: f32) -> Option<(usize, f32)> {
    let a = keys(app)
        .iter()
        .find(|a| a.key == key && a.from.is_none())?;
    let i = SETTINGS.iter().position(|s| s.name == a.setting)?;
    Some((i, v / a.scale))
}
