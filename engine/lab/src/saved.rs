//! The lab's settings, knobs and text, kept between runs in one JSON file: on Windows
//! `%APPDATA%\Goo lab\settings.json`, elsewhere `~/.config/goo-lab/settings.json`.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

#[derive(Default)]
pub struct Saved {
    /// Setting name and value.
    pub settings: Vec<(String, f32)>,
    /// Engine knobs set away from built-in: part, name, value.
    pub knobs: Vec<(String, String, f32)>,
    pub text: Option<String>,
    /// The tab shown, and each app tab's settings (app, then setting name and value).
    pub tab: usize,
    pub apps: Vec<(String, Vec<(String, f32)>)>,
    /// The scene shown (true: Gas) and the gas's settings (label and value).
    pub gas_shown: bool,
    pub gas: Vec<(String, f32)>,
}

fn path() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(d).join("Goo lab").join("settings.json"));
    }
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".config")
            .join("goo-lab")
            .join("settings.json")
    })
}

/// What was saved, or nothing (no file, or one that doesn't read).
pub fn load() -> Saved {
    let Some(v) = path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return Saved::default();
    };
    let num = |v: &Value| v.as_f64().map(|f| f as f32);
    let settings = v["settings"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.clone(), num(v)?)))
                .collect()
        })
        .unwrap_or_default();
    let mut knobs = Vec::new();
    if let Some(parts) = v["tune"].as_object() {
        for (part, m) in parts {
            for (name, v) in m.as_object().into_iter().flatten() {
                if let Some(x) = num(v) {
                    knobs.push((part.clone(), name.clone(), x));
                }
            }
        }
    }
    let apps = v["apps"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(app, vals)| {
                    let vals = vals
                        .as_object()
                        .map(|m| {
                            m.iter()
                                .filter_map(|(k, v)| Some((k.clone(), num(v)?)))
                                .collect()
                        })
                        .unwrap_or_default();
                    (app.clone(), vals)
                })
                .collect()
        })
        .unwrap_or_default();
    let tab = v["tab"].as_u64().unwrap_or(0) as usize;
    let gas = v["gas"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.clone(), num(v)?)))
                .collect()
        })
        .unwrap_or_default();
    let gas_shown = v["scene"].as_str() == Some("Gas");
    Saved {
        settings,
        knobs,
        text: v["text"].as_str().map(str::to_string),
        tab,
        apps,
        gas_shown,
        gas,
    }
}

pub fn store(s: &Saved) -> Result<(), String> {
    let p = path().ok_or("no home folder")?;
    let mut tune = Map::new();
    for (part, name, v) in &s.knobs {
        tune.entry(part.clone()).or_insert_with(|| json!({}))[name] = json!(v);
    }
    let settings: Map<String, Value> = s
        .settings
        .iter()
        .map(|(k, v)| (k.clone(), json!(v)))
        .collect();
    let apps: Map<String, Value> = s
        .apps
        .iter()
        .map(|(app, vals)| {
            (
                app.clone(),
                Value::Object(vals.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
            )
        })
        .collect();
    let gas: Map<String, Value> = s.gas.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let scene = if s.gas_shown { "Gas" } else { "Liquid" };
    let v = json!({ "settings": settings, "tune": tune, "text": s.text, "tab": s.tab, "apps": apps, "scene": scene, "gas": gas });
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}
