//! The settings and what they come to, and the look's shader, as the engine in use has them: a
//! setting added to the engine shows in the app with the engine file that brings it.

use super::{current, no_call, Part, Serve, VERSION};
use crate::governor::Mode;
pub use crate::host::rows::Slider;
use crate::host::settings::{self, S, SETTINGS};
use crate::host::{perf, profile, rows, saved, Host, Shape};
use crate::pack::{self, Pack, Val};
use crate::work::{self, Work};
use std::collections::HashMap;
use std::sync::Mutex;

// ---------------------------------------------------------------------------------------------
// The engine's side.

/// What the app calls with nothing to keep.
pub(super) struct Served;

impl Serve for Served {
    fn call(&mut self, verb: &str, input: &[u8], out: &mut Pack) -> Result<(), String> {
        match verb {
            "set" => {}
            "info" => out.text("", "version", VERSION),
            "tune.watch" => {
                let path = said(input, "path")?;
                if !path.is_empty() {
                    crate::tune::watch(std::path::Path::new(&path));
                }
            }
            "work" => {
                let w = work::now();
                for (c, name) in work::COUNTS {
                    out.i("", name, w.get(c) as i64);
                }
            }
            "tune.status" => out.text("", "status", &crate::tune::status()),
            "settings" => put_settings(&said(input, "app")?, out)?,
            "colour" => put_colour(input, out)?,
            "restore" => put_restored(input, out)?,
            "json" => out.text("", "json", &settings::json()),
            "budget" => put_budget(input, out)?,
            "shown" => {
                let vals = read_vals(input)?;
                for (k, d) in SETTINGS.iter().enumerate() {
                    out.b("", d.name, settings::shown(k, &vals));
                }
            }
            "notes" => put_notes(input, out)?,
            "look" => {
                out.text("", "wgsl", crate::look::WGSL);
                out.text("", "maps", crate::look::MAPS_WGSL);
                out.bs("", "empty", crate::look::MAPS_EMPTY.as_flattened());
                out.text("", "liquid", &crate::look::liquid_wgsl());
                out.i("", "liquid_floats", crate::look::LIQUID_FLOATS as i64);
                out.fs("", "maps_uniform", &crate::look::MAPS_EMPTY_UNIFORM);
                for n in crate::look::wgsl_uniforms() {
                    out.b("uniform.", n, true);
                }
            }
            _ => return no_call(verb),
        }
        Ok(())
    }
}

fn said(input: &[u8], name: &str) -> Result<String, String> {
    let mut said = String::new();
    pack::read(input, |n, v| {
        if n == name {
            said = v.text();
        }
    })?;
    Ok(said)
}

/// Each setting packed under its name, with `app`'s own default.
fn put_settings(app: &str, out: &mut Pack) -> Result<(), String> {
    let own = profile::values(app).ok_or("no such app")?;
    for (d, default) in SETTINGS.iter().zip(own) {
        let mut p = Pack::new();
        p.text("", "group", d.group);
        p.text("", "label", d.label);
        p.text("", "about", d.about);
        p.f("", "default", default);
        p.f("", "min", d.min);
        p.f("", "max", d.max);
        p.f("", "step", d.step);
        p.b("", "log", settings::log_scale(d.name));
        p.b(
            "",
            "liquid",
            settings::liquid_uses(d.name) && !settings::lab_only(d.name),
        );
        for o in settings::options(d.name).unwrap_or_default() {
            p.text("", "option", o);
        }
        if let Some(l) = settings::last_stop(d.name) {
            p.text("", "last", l);
        }
        if let Some(c) = rows::COLOURS
            .iter()
            .find(|c| c.parts().any(|s| SETTINGS[s as usize].name == d.name))
        {
            p.text("", "colour", c.name);
        }
        out.bs("", d.name, p.bytes());
    }
    Ok(())
}

/// A colour of several settings ([`rows::Colour`]): as they stand, and, given another, what they are then.
fn put_colour(input: &[u8], out: &mut Pack) -> Result<(), String> {
    let (mut vals, mut own) = (Ok(Vec::new()), Ok(Vec::new()));
    let (mut name, mut to) = (String::new(), None);
    pack::read(input, |n, v| match n {
        "settings" => vals = read_vals(v.bytes()),
        "own" => own = read_vals(v.bytes()),
        "colour" => name = v.text(),
        "to" => to = v.i64(),
        _ => {}
    })?;
    let (mut vals, own) = (vals?, own?);
    let c = rows::Colour::named(&name).ok_or("no such colour")?;
    if vals.is_empty() || own.is_empty() {
        return Err("no settings given".into());
    }
    if let Some(to) = to {
        c.set(&mut vals, &own, to as u32 as i32);
        for s in c.parts() {
            out.f("vals.", SETTINGS[s as usize].name, vals[s as usize]);
        }
    }
    out.i("", "argb", i64::from(c.of(&vals) as u32));
    Ok(())
}

/// An app's saved settings as this engine has them ([`saved::restore`]).
fn put_restored(input: &[u8], out: &mut Pack) -> Result<(), String> {
    let (mut app, mut all) = (String::new(), Vec::new());
    let mut told = Ok(());
    pack::read(input, |n, v| match n {
        "app" => app = v.text(),
        "saved" => {
            told = numbers(v.bytes())
                .map(|s| all = s.into_iter().map(|(n, v)| (n.to_string(), v)).collect());
        }
        _ => {}
    })?;
    told?;
    let r = saved::restore(&app, &all).ok_or("no such app")?;
    for (d, v) in SETTINGS.iter().zip(&r.vals) {
        out.f("vals.", d.name, *v);
    }
    for (s, v) in &r.became {
        out.f("became.", SETTINGS[*s as usize].name, *v);
    }
    for n in &r.gone {
        out.b("gone.", n, true);
    }
    Ok(())
}

/// What the level the settings pick spends ([`perf::budget`]).
fn put_budget(input: &[u8], out: &mut Pack) -> Result<(), String> {
    let (mut vals, mut mode) = (Ok(Vec::new()), Mode::Normal);
    pack::read(input, |n, v| match n {
        "settings" => vals = read_vals(v.bytes()),
        "mode" => mode = read_mode(&v),
        _ => {}
    })?;
    let vals = vals?;
    if vals.is_empty() {
        return Err("no settings given".into());
    }
    let b = perf::budget(&vals, perf::Level::of(&vals, mode));
    out.i("", "fps", i64::from(b.fps));
    out.i("", "steps", i64::from(b.steps));
    out.f("", "detail", b.detail);
    Ok(())
}

/// What each setting comes to in a box of a size, on the graphics chip, where that isn't the
/// number set ([`Host::note`]).
fn put_notes(input: &[u8], out: &mut Pack) -> Result<(), String> {
    let mut host = Host::default();
    host.gpu = true;
    let mut told = Ok(());
    let mut half = Vec::new();
    pack::read(input, |n, v| match n {
        "settings" => told = read_vals(v.bytes()).map(|vals| host.vals = vals),
        "mode" => host.set_power(read_mode(&v), 60),
        "size" => half = v.f32s().map(|side| side / 2.0).collect(),
        _ => {}
    })?;
    told?;
    let [hx, hy] = half[..] else {
        return Err("a box has two sides".into());
    };
    let (cx, cy, rc) = (hx, hy, 0.0);
    let shape = Shape { cx, cy, hx, hy, rc };
    for (k, d) in SETTINGS.iter().enumerate() {
        if let Some(note) = S::of(k).and_then(|s| host.note(s, &shape)) {
            out.text("", d.name, &note);
        }
    }
    Ok(())
}

/// The settings' values ([`Values::put`]) in this engine's order: one the app didn't give, as
/// made; one this engine doesn't have, left out.
pub(super) fn read_vals(packed: &[u8]) -> Result<Vec<f32>, String> {
    let given = numbers(packed)?;
    Ok(SETTINGS
        .iter()
        .map(|d| given.get(d.name).copied().unwrap_or(d.default))
        .collect())
}

fn numbers(packed: &[u8]) -> Result<HashMap<&str, f32>, String> {
    let mut all = HashMap::new();
    pack::read(packed, |n, v| {
        if let Some(x) = v.f32() {
            all.insert(n, x);
        }
    })?;
    Ok(all)
}

/// The system's power mode as numbers: battery, normal, performance, or an own frame cap.
pub(super) fn put_mode(mode: Mode, p: &mut Pack) {
    let (m, cap) = match mode {
        Mode::Battery => (0, 0),
        Mode::Normal => (1, 0),
        Mode::Performance => (2, 0),
        Mode::Custom(cap) => (3, cap),
    };
    p.is("", "mode", &[m, cap]);
}

pub(super) fn read_mode(v: &Val) -> Mode {
    let mut n = v.i32s();
    Mode::of(n.next().unwrap_or(1), n.next().unwrap_or(0))
}

/// A budget's level, for the app's log and settings page.
pub(super) fn level_name(l: perf::Level) -> String {
    format!("{l:?}")
}

impl Pack {
    /// The settings' values, as "settings".
    pub(super) fn settings(&mut self, vals: &Values) {
        let mut p = Pack::new();
        vals.put(&mut p);
        self.bs("", "settings", p.bytes());
    }
}

// ---------------------------------------------------------------------------------------------
// The app's side.

/// One of the engine's settings, as the engine in use has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    pub group: String,
    pub label: String,
    pub about: String,
    /// The app's own default (its profile's).
    pub default: f32,
    pub min: f32,
    pub max: f32,
    /// The slider's step (0: smooth).
    pub step: f32,
    /// Its slider runs over the value's logarithm.
    pub log: bool,
    /// The app's liquid uses it: not one of Goo lab's own, nor only a gas's.
    pub liquid: bool,
    /// Its values' names, when it is a choice (its value is the place in the list).
    pub options: Vec<String>,
    /// What its slider's last stop is called, to write in place of the number there.
    pub last: Option<String>,
    /// The colour it is part of ([`Values::colour`]): an app shows one row for its settings together.
    pub colour: Option<String>,
}

impl Setting {
    /// Its slider's stops, and how its value is written.
    pub fn slider(&self) -> Slider<'_> {
        Slider {
            min: self.min,
            max: self.max,
            step: self.step,
            log: self.log,
            last: self.last.as_deref(),
        }
    }
}

/// The settings list of one engine, for one app.
#[derive(Debug, Default)]
pub struct List {
    pub settings: Vec<Setting>,
    places: HashMap<String, usize>,
}

/// Every setting's value, with the list it goes by. Read and set by name: after a swap an app may
/// still hold values that go by the engine before's list.
#[derive(Clone, Debug)]
pub struct Values {
    list: &'static List,
    vals: Vec<f32>,
}

impl PartialEq for Values {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.list, other.list) && self.vals == other.vals
    }
}

impl Values {
    /// `app`'s own defaults, in the engine in use.
    pub fn of(app: &'static str) -> Values {
        let list = list(app);
        Values {
            list,
            vals: list.settings.iter().map(|s| s.default).collect(),
        }
    }

    pub fn settings(&self) -> &'static [Setting] {
        &self.list.settings
    }

    /// Setting `name`'s value; `None` when this engine has no such setting.
    pub fn get(&self, name: &str) -> Option<f32> {
        self.list.places.get(name).map(|&k| self.vals[k])
    }

    /// Sets setting `name`, held to its range; false when this engine has no such setting.
    pub fn set(&mut self, name: &str, v: f32) -> bool {
        let Some(&k) = self.list.places.get(name) else {
            return false;
        };
        let d = &self.list.settings[k];
        self.vals[k] = v.clamp(d.min, d.max);
        true
    }

    pub(super) fn put(&self, p: &mut Pack) {
        for (d, v) in self.list.settings.iter().zip(&self.vals) {
            p.f("", &d.name, *v);
        }
    }

    /// Colour `name` ([`Setting::colour`]: "liquid", "film", "rim"), ARGB, its alpha its opacity. None:
    /// this engine has no such colour.
    pub fn colour(&self, name: &str) -> Option<u32> {
        self.list
            .settings
            .iter()
            .find(|s| s.colour.as_deref() == Some(name))?;
        let mut argb = None;
        let put = |p: &mut Pack| self.put_colour(p, name);
        ask("colour", put, |n, v| {
            if n == "argb" {
                argb = v.i64().map(|c| c as u32);
            }
        });
        argb
    }

    /// Sets its settings so that it is `argb`; the app's own colour is its own settings again. False:
    /// this engine has no such colour.
    pub fn set_colour(&mut self, name: &str, argb: u32) -> bool {
        if self.colour(name).is_none() {
            return false;
        }
        let mut new = Vec::new();
        let put = |p: &mut Pack| {
            self.put_colour(p, name);
            p.i("", "to", i64::from(argb));
        };
        ask("colour", put, |n, v| {
            if let (Some(n), Some(v)) = (n.strip_prefix("vals."), v.f32()) {
                new.push((n.to_string(), v));
            }
        });
        new.iter().for_each(|(n, v)| _ = self.set(n, *v));
        !new.is_empty()
    }

    fn put_colour(&self, p: &mut Pack, name: &str) {
        p.settings(self);
        let mut own = Pack::new();
        for d in &self.list.settings {
            own.f("", &d.name, d.default);
        }
        p.bs("", "own", own.bytes());
        p.text("", "colour", name);
    }

    /// Whether each setting does anything as they stand (one that needs another on is hidden
    /// while that is off), in [`Values::settings`]' order.
    pub fn shown(&self) -> Vec<bool> {
        let mut shown = vec![false; self.vals.len()];
        ask(
            "shown",
            |p| self.put(p),
            |n, v| {
                if let Some(&k) = self.list.places.get(n) {
                    shown[k] = v.bool().unwrap_or(false);
                }
            },
        );
        shown
    }

    /// What a setting comes to in a liquid `w` by `h` px where that isn't the number set, by its
    /// name, for the app to show beside it ([`Host::note`]); `mode` is the system's power mode.
    pub fn notes(&self, mode: Mode, (w, h): (f32, f32)) -> Vec<(String, String)> {
        let mut notes = Vec::new();
        ask(
            "notes",
            |p| {
                p.settings(self);
                put_mode(mode, p);
                p.fs("", "size", &[w, h]);
            },
            |n, v| notes.push((n.to_string(), v.text())),
        );
        notes
    }
}

/// An app's saved settings as the engine in use has them ([`restore`]).
#[derive(Clone, Debug)]
pub struct Restored {
    /// What to run with.
    pub vals: Values,
    /// What settings of an older engine became, for the app to save in their place, and those's
    /// names, to forget once it did. Both empty when nothing old was saved.
    pub became: Vec<(String, f32)>,
    pub gone: Vec<String>,
}

/// The settings `app` saved, by name and as they are saved, in the engine in use: renamed and split
/// ones carried over, one not saved as the app's own ([`Values::of`]). A saved name that is in
/// none of what this gives is one the engine doesn't know: the app keeps it, a newer engine's.
pub fn restore(app: &'static str, saved: &[(String, f32)]) -> Restored {
    let mut r = Restored {
        vals: Values::of(app),
        became: Vec::new(),
        gone: Vec::new(),
    };
    ask(
        "restore",
        |p| {
            p.text("", "app", app);
            let mut s = Pack::new();
            for (name, v) in saved {
                s.f("", name, *v);
            }
            p.bs("", "saved", s.bytes());
        },
        |n, v| {
            let x = v.f32().unwrap_or(0.0);
            match n.split_once('.') {
                Some(("vals", name)) => {
                    r.vals.set(name, x);
                }
                Some(("became", name)) => r.became.push((name.into(), x)),
                Some(("gone", name)) => r.gone.push(name.into()),
                _ => {}
            }
        },
    );
    r
}

/// The look's shader, as the engine in use has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// The engine it's from ([`super::liquid::Shot::generation`] says the same of what's drawn).
    pub generation: u32,
    /// The look and its maps ([`crate::look::WGSL`], [`crate::look::MAPS_WGSL`]).
    pub wgsl: String,
    pub maps: String,
    /// The look with all it takes, for [`super::goo`] ([`crate::look::liquid_wgsl`]), and the floats
    /// of the liquid's own block there. Empty from an engine older than 0.81.
    pub liquid: String,
    pub liquid_floats: usize,
    /// What each map holds before the liquid drew it (RGBA): how many maps there are.
    pub empty: Vec<[u8; 4]>,
    /// The maps' own uniform block (`MAPS`) then.
    pub maps_uniform: Vec<f32>,
    /// The uniforms' names in the block's order, four floats each.
    pub uniforms: Vec<String>,
}

impl Look {
    /// The look and the maps it reads put into an app's shader ([`crate::look::splice`]).
    pub fn splice(&self, app: &str) -> String {
        crate::look::splice(app, &[self.maps.as_str(), &self.wgsl].join("\n"))
    }

    /// The same, for an app that draws the liquid whole ([`super::goo`]): its shader calls
    /// `liquidAt(p)` and declares nothing for the look.
    pub fn splice_liquid(&self, app: &str) -> String {
        crate::look::splice(app, &self.liquid)
    }
}

static TOOLS: Mutex<Part> = Mutex::new(Part::new("tools"));

fn ask(verb: &str, put: impl FnOnce(&mut Pack), read: impl FnMut(&str, Val)) -> u32 {
    let Ok(mut t) = TOOLS.lock() else { return 0 };
    t.tell(put);
    t.ask(verb, read);
    t.generation()
}

/// The look's shader of the engine in use.
pub fn look() -> Look {
    let mut l = Look::default();
    l.generation = ask(
        "look",
        |_| {},
        |n, v| match n {
            "wgsl" => l.wgsl = v.text(),
            "maps" => l.maps = v.text(),
            "liquid" => l.liquid = v.text(),
            "liquid_floats" => l.liquid_floats = v.i64().unwrap_or(0).max(0) as usize,
            "empty" => l.empty = v.bytes().as_chunks::<4>().0.to_vec(),
            "maps_uniform" => l.maps_uniform = v.f32s().collect(),
            _ => l
                .uniforms
                .extend(n.strip_prefix("uniform.").map(str::to_string)),
        },
    );
    l
}

/// The settings list as JSON ([`settings::json`]), of the engine in use.
pub fn settings_json() -> String {
    let mut s = String::new();
    ask("json", |_| {}, |_, v| s = v.text());
    s
}

/// What a performance level spends: the most frames and steps a second, and Cell size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spends {
    pub fps: i32,
    pub steps: i32,
    pub detail: f32,
}

/// What the level spends that `set` (settings by name, the rest as made) and the system's power
/// mode pick, in the engine in use.
pub fn budget(set: &[(&str, f32)], mode: Mode) -> Spends {
    let mut b = Spends::default();
    ask(
        "budget",
        |p| {
            let mut s = Pack::new();
            for (name, v) in set {
                s.f("", name, *v);
            }
            p.bs("", "settings", s.bytes());
            put_mode(mode, p);
        },
        |n, v| match n {
            "fps" => b.fps = v.i64().unwrap_or(0) as i32,
            "steps" => b.steps = v.i64().unwrap_or(0) as i32,
            "detail" => b.detail = v.f32().unwrap_or(0.0),
            _ => {}
        },
    );
    b
}

/// How much the engine in use has worked since it was loaded ([`crate::work`]): all counts at none
/// when it is a file too old to count.
pub fn work() -> Work {
    let mut w = Work::default();
    ask("work", |_| {}, |n, v| w.set(n, v.i64().unwrap_or(0) as u64));
    w
}

/// What live tuning is doing (`crate::tune::status`), in the engine in use.
pub fn tune_status() -> String {
    let mut s = String::new();
    ask("tune.status", |_| {}, |_, v| s = v.text());
    s
}

/// `app`'s settings list in the engine in use: made once for each engine and kept, as whatever
/// was set by it may still go by it.
fn list(app: &'static str) -> &'static List {
    static LISTS: Mutex<Vec<(u32, &'static str, &'static List)>> = Mutex::new(Vec::new());
    let kept = |g: u32| {
        let all = LISTS.lock().ok()?;
        all.iter().find(|l| l.0 == g && l.1 == app).map(|l| l.2)
    };
    if let Some(l) = kept(current().0) {
        return l;
    }
    let mut made = Vec::new();
    let generation = ask(
        "settings",
        |p| p.text("", "app", app),
        |n, v| {
            made.push(read_setting(n, v.bytes()));
        },
    );
    let places = made
        .iter()
        .enumerate()
        .map(|(k, s)| (s.name.clone(), k))
        .collect();
    let list: &'static List = Box::leak(Box::new(List {
        settings: made,
        places,
    }));
    if let Ok(mut all) = LISTS.lock() {
        all.push((generation, app, list));
    }
    list
}

fn read_setting(name: &str, packed: &[u8]) -> Setting {
    let mut s = Setting {
        name: name.to_string(),
        group: String::new(),
        label: String::new(),
        about: String::new(),
        default: 0.0,
        min: 0.0,
        max: 0.0,
        step: 0.0,
        log: false,
        liquid: true,
        options: Vec::new(),
        last: None,
        colour: None,
    };
    let _ = pack::read(packed, |n, v| {
        let f = v.f32().unwrap_or(0.0);
        let on = v.bool().unwrap_or(false);
        match n {
            "group" => s.group = v.text(),
            "label" => s.label = v.text(),
            "about" => s.about = v.text(),
            "default" => s.default = f,
            "min" => s.min = f,
            "max" => s.max = f,
            "step" => s.step = f,
            "log" => s.log = on,
            "liquid" => s.liquid = on,
            "option" => s.options.push(v.text()),
            "last" => s.last = Some(v.text()),
            "colour" => s.colour = Some(v.text()),
            _ => {}
        }
    });
    s
}
