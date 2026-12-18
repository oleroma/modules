//! Goo lab: the shared engine's liquid (engine-playground's `Goo`) in a native Rune window, drawn
//! by the shared look's WGSL on the graphics card at an effect slot, its liquid on the graphics chip
//! (`engine::gpu::liquid`). Every setting is on a slider. Left drag moves the shape as Oryx's window is
//! dragged (it never pours), the right button pours a stream that follows the mouse while it's
//! held, and text typed in the panel sits in the shape, the water over it held shallow.
// No console window beside the lab on Windows (it only showed the graphics card line).
#![windows_subsystem = "windows"]

mod apps;
mod gas;
mod gfx;
mod saved;
mod words;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use engine::tune::KNOBS;
use playground::goo::{Goo, Stream};
use playground::settings::{self, S, SETTINGS};
use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, Drag, El, Phase, PointerButton, TextEdit, Tx, col, row, text};
use std::collections::HashMap;
use std::rc::Rc;

use rune_kit::{
    Button, ButtonVariant, Checkbox, Collapsible, Kit, NumberField, NumberFieldState,
    SegmentedControl, Select, SelectAppearance, Slider, TextInput, root,
};

/// What the window and the compositor share.
pub struct Lab {
    pub goo: Mutex<Goo>,
    /// The Gas scene, and whether it is shown in place of the liquid.
    pub gas: Mutex<gas::GasScene>,
    pub showing_gas: AtomicBool,
    /// The liquid runs on the graphics chip (engine::gpu::liquid) instead of the processor.
    /// The text in the shape.
    pub words: Mutex<String>,
    pub paused: AtomicBool,
    pub stats: Mutex<Stats>,
}

/// Counted by the compositor, read twice a second for the readout.
#[derive(Default)]
pub struct Stats {
    pub frames: u32,
    pub steps: u64,
    /// Time spent moving the liquid on, seconds.
    pub busy: f64,
    /// The ripple in use (px) and the liquid's grid, cells across and down.
    pub ripple: f32,
    pub cell: f32,
    /// The liquid is on the graphics chip, and the cell its Detail asks for, px (`cell` is
    /// coarser when the chip's most cells cap it).
    pub chip: bool,
    pub cell_asked: f32,
    /// The ripple the grid asks for, px: more than `ripple` when the shape caps it.
    pub asked: f32,
    pub grid: (i32, i32),
    /// The gas's grid and steps (`engine::gpu::Fluid::status`), and why it didn't compile.
    pub gas: String,
    pub note: String,
}

/// Groups open when the lab starts.
const OPEN: [&str; 8] = [
    "Shape",
    "Text",
    "Shallows",
    "Jets",
    "Gas",
    "Glow",
    "Base liquid",
    "Bucket 1",
];

pub struct State {
    lab: Arc<Lab>,
    vals: Vec<f32>,
    /// The tab shown (`apps::TABS`), each tab's settings (the one shown in `vals`), each app's
    /// profile as saved, and what each app on this PC has set itself.
    tab: usize,
    tabs: Vec<Vec<f32>>,
    profiles: Vec<Vec<f32>>,
    current: Vec<Option<Vec<(usize, f32)>>>,
    /// Engine knobs set away from their built-in values (by index in `KNOBS`).
    knobs: Vec<Option<f32>>,
    words: TextEdit,
    /// The settings search: only the settings and knobs whose name, group or words match.
    search: TextEdit,
    /// Each slider's value box, by the slider's key.
    fields: HashMap<String, NumberFieldState>,
    open: Vec<String>,
    /// The left button: pointer travel already handed to the shape.
    dragged: (f32, f32),
    /// The right button's stream: where it was, its speed, when.
    ink: Option<(f32, f32, f32, f32, Instant)>,
    /// The surface pattern's list is open.
    picking: Option<usize>,
    /// The settings' category shown on the right (its tab in the top row).
    category: String,
    readout: String,
    status: String,
    last: (Instant, u32, u64, f64),
    dirty: bool,
}

impl State {
    /// The text changed: the caret pushes the liquid (out as a character is added, in as one
    /// goes), and the shape takes the new text now.
    fn typed(&mut self) {
        let text = self.words.text.clone();
        let mut w = self.lab.words.lock().unwrap();
        let added = text.chars().count() >= w.chars().count();
        let mut g = self.lab.goo.lock().unwrap();
        let [x, y, hx, _, _] = g.shown_box();
        let at = (x + words::caret(&text, g.get(S::TEXT_SIZE), hx), y);
        g.typed(at, added);
        *w = text;
    }

    fn new(lab: Arc<Lab>) -> State {
        let saved = saved::load();
        let mut goo = lab.goo.lock().unwrap();
        for (i, d) in SETTINGS.iter().enumerate() {
            if let Some(v) = saved
                .settings
                .iter()
                .find(|(n, _)| n == d.name)
                .map(|(_, v)| *v)
            {
                goo.vals[i] = v.clamp(d.min, d.max);
            }
        }
        let lab_vals = goo.vals.clone();
        drop(goo);
        // Each app tab: its profile as saved, with the changes not saved yet.
        let profiles: Vec<Vec<f32>> = (0..apps::TABS.len())
            .map(|t| apps::app(t).map_or_else(|| lab_vals.clone(), apps::load))
            .collect();
        let mut tabs = profiles.clone();
        tabs[0] = lab_vals.clone();
        for (t, vals) in tabs.iter_mut().enumerate().skip(1) {
            let app = apps::app(t).unwrap();
            if let Some((_, edits)) = saved.apps.iter().find(|(a, _)| a == app) {
                for (i, d) in SETTINGS.iter().enumerate() {
                    if let Some((_, v)) = edits.iter().find(|(n, _)| n == d.name) {
                        vals[i] = v.clamp(d.min, d.max);
                    }
                }
            }
        }
        let current = (0..apps::TABS.len())
            .map(|t| apps::app(t).and_then(apps::current))
            .collect();
        let vals = lab_vals;
        let knobs: Vec<Option<f32>> = KNOBS
            .iter()
            .map(|k| {
                saved
                    .knobs
                    .iter()
                    .find(|(p, n, _)| p == k.part && n == k.name)
                    .map(|(_, _, v)| v.clamp(k.min, k.max))
            })
            .collect();
        engine::tune::set(&knobs);
        let words = saved.text.unwrap_or_else(|| "oryx".into());
        *lab.words.lock().unwrap() = words.clone();
        let mut fields = HashMap::new();
        for (d, v) in SETTINGS.iter().zip(&vals) {
            fields.insert(format!("s-{}", d.name), boxed(*v, fine_of(d)));
        }
        for (k, v) in KNOBS.iter().zip(&knobs) {
            fields.insert(
                format!("k-{}-{}", k.part, k.name),
                boxed(v.unwrap_or(k.default), knob_step(k.max - k.min)),
            );
        }
        for (i, g) in gas::GAS.iter().enumerate() {
            fields.insert(
                format!("g-{i}"),
                boxed(
                    g.default,
                    if g.step > 0.0 {
                        g.step
                    } else {
                        (g.max - g.min) / 1000.0
                    },
                ),
            );
        }
        {
            let mut g = lab.gas.lock().unwrap();
            for (i, d) in gas::GAS.iter().enumerate() {
                if let Some((_, v)) = saved.gas.iter().find(|(n, _)| n == d.label) {
                    g.vals[i] = v.clamp(d.min, d.max);
                    fields.insert(
                        format!("g-{i}"),
                        boxed(
                            g.vals[i],
                            if d.step > 0.0 {
                                d.step
                            } else {
                                (d.max - d.min) / 1000.0
                            },
                        ),
                    );
                }
            }
        }
        lab.showing_gas.store(saved.gas_shown, Ordering::Relaxed);
        let tab = saved.tab.min(apps::TABS.len() - 1);
        let mut s = State {
            lab,
            vals,
            tab: 0,
            tabs,
            profiles,
            current,
            knobs,
            words: TextEdit::new(words),
            search: TextEdit::new(String::new()),
            fields,
            open: OPEN.iter().map(|s| s.to_string()).collect(),
            dragged: (0.0, 0.0),
            ink: None,
            picking: None,
            category: SETTINGS[0].group.to_string(),
            readout: String::new(),
            status: String::new(),
            last: (Instant::now(), 0, 0, 0.0),
            dirty: false,
        };
        s.pick(tab);
        s
    }

    /// Shows tab `t`: its settings on the sliders and in the liquid (an app's in its shape); the
    /// lab's own controls (zoom, size…) stay as they are.
    fn pick(&mut self, t: usize) {
        self.tabs[self.tab] = self.vals.clone();
        self.tab = t;
        let vals = self.tabs[t].clone();
        for (i, d) in SETTINGS.iter().enumerate() {
            if t == 0 || !settings::lab_only(d.name) {
                self.set(i, vals[i]);
            }
        }
        if let Some(app) = apps::app(t) {
            self.set(S::SHAPE as usize, apps::shape(app));
            self.current[t] = apps::current(app);
        }
        self.dirty = true;
    }

    /// The tab's settings now (the one shown is in `vals`).
    fn tab_vals(&self, t: usize) -> &[f32] {
        if t == self.tab {
            &self.vals
        } else {
            &self.tabs[t]
        }
    }

    /// How many of an app tab's settings differ from its saved profile.
    fn unsaved(&self, t: usize) -> usize {
        let v = self.tab_vals(t);
        SETTINGS
            .iter()
            .enumerate()
            .filter(|(i, d)| {
                !settings::lab_only(d.name) && (v[*i] - self.profiles[t][*i]).abs() > 1e-6
            })
            .count()
    }

    /// Saves the app tab's settings as that app's defaults (its profile in this repository).
    fn save_profile(&mut self) {
        let Some(app) = apps::app(self.tab) else {
            return;
        };
        match apps::save(app, &self.vals) {
            Ok(p) => {
                self.profiles[self.tab] = self.vals.clone();
                self.status = format!(
                    "Saved as {}'s defaults ({}). The app gets them with the next engine release or live push; its settings you changed there stay until Reset to defaults.",
                    apps::TABS[self.tab],
                    p.display()
                );
            }
            Err(e) => self.status = format!("Couldn't save: {e}"),
        }
        self.dirty = true;
    }

    /// The app tab back to its saved profile.
    fn revert_profile(&mut self) {
        let vals = self.profiles[self.tab].clone();
        for (i, d) in SETTINGS.iter().enumerate() {
            if !settings::lab_only(d.name) {
                self.set(i, vals[i]);
            }
        }
        self.status = format!("{} back to its saved defaults.", apps::TABS[self.tab]);
    }

    /// The app tab takes what the app on this PC has set itself.
    fn take_current(&mut self) {
        let Some(app) = apps::app(self.tab) else {
            return;
        };
        self.current[self.tab] = apps::current(app);
        match self.current[self.tab].clone() {
            Some(set) => {
                for (i, v) in &set {
                    let d = &SETTINGS[*i];
                    self.set(*i, v.clamp(d.min, d.max));
                }
                self.status = format!(
                    "Took {} settings {} set itself ({}).",
                    set.len(),
                    apps::TABS[self.tab],
                    apps::source(app)
                );
            }
            None => {
                self.status = format!(
                    "Can't read {}'s own settings: {}.",
                    apps::TABS[self.tab],
                    apps::source(app)
                )
            }
        }
    }

    fn set(&mut self, i: usize, v: f32) {
        self.vals[i] = v;
        self.lab.goo.lock().unwrap().vals[i] = v;
        self.dirty = true;
        let d = &SETTINGS[i];
        self.show(format!("s-{}", d.name), v, fine_of(d));
    }

    fn set_knob(&mut self, i: usize, v: Option<f32>) {
        self.knobs[i] = v.filter(|v| (v - KNOBS[i].default).abs() > 1e-6);
        engine::tune::set(&self.knobs);
        self.dirty = true;
        let k = &KNOBS[i];
        self.show(
            format!("k-{}-{}", k.part, k.name),
            v.unwrap_or(k.default),
            knob_step(k.max - k.min),
        );
    }

    /// The value box shows `v`, unless it's being typed in.
    fn show(&mut self, key: String, v: f32, fine: f32) {
        if let Some(f) = self.fields.get_mut(&key) {
            if !f.is_focused() {
                f.set_value_formatted(Some(v as f64), shown(v, fine));
            }
        }
    }

    fn zoom(&self) -> f32 {
        self.vals[S::ZOOM as usize].round().max(1.0)
    }

    fn saved(&self) -> saved::Saved {
        saved::Saved {
            settings: SETTINGS
                .iter()
                .zip(self.tab_vals(0))
                .map(|(d, v)| (d.name.to_string(), *v))
                .collect(),
            knobs: KNOBS
                .iter()
                .zip(&self.knobs)
                .filter_map(|(k, v)| v.map(|v| (k.part.to_string(), k.name.to_string(), v)))
                .collect(),
            text: Some(self.words.text.clone()),
            tab: self.tab,
            apps: (1..apps::TABS.len())
                .map(|t| {
                    let v = self.tab_vals(t);
                    let set = SETTINGS
                        .iter()
                        .enumerate()
                        .filter(|(i, d)| {
                            !settings::lab_only(d.name)
                                && (v[*i] - self.profiles[t][*i]).abs() > 1e-6
                        })
                        .map(|(i, d)| (d.name.to_string(), v[i]))
                        .collect();
                    (apps::app(t).unwrap().to_string(), set)
                })
                .collect(),
            gas_shown: self.showing_gas(),
            gas: gas::GAS
                .iter()
                .zip(&self.lab.gas.lock().unwrap().vals)
                .map(|(g, v)| (g.label.to_string(), *v))
                .collect(),
        }
    }

    fn settings_json(&self) -> String {
        let rows: Vec<String> = SETTINGS
            .iter()
            .zip(&self.vals)
            .map(|(d, v)| format!("  \"{}\": {}", d.name, v))
            .collect();
        format!("{{\n{}\n}}", rows.join(",\n"))
    }

    fn set_gas(&mut self, i: usize, v: f32) {
        self.lab.gas.lock().unwrap().vals[i] = v;
        self.dirty = true;
        let g = &gas::GAS[i];
        self.show(format!("g-{i}"), v, g.step);
    }

    fn showing_gas(&self) -> bool {
        self.lab.showing_gas.load(Ordering::Relaxed)
    }

    /// The buckets changed by `f` (one added or taken away): the sliders take the settings it
    /// changed.
    fn buckets_changed(&mut self, f: impl FnOnce(&mut Goo) -> bool) {
        let (done, vals) = {
            let mut g = self.lab.goo.lock().unwrap();
            let done = f(&mut g);
            (done, g.vals.clone())
        };
        if !done {
            return;
        }
        for (i, v) in vals.iter().enumerate() {
            if *v != self.vals[i] {
                self.set(i, *v);
            }
        }
        self.dirty = true;
    }

    fn ink_end(&mut self) {
        if self.ink.take().is_some() {
            self.lab.goo.lock().unwrap().stream_at(None);
        }
    }
}

/// The finest change a setting's slider and value box show: its step, a thousandth of its range
/// when it has none, and for a setting on a log slider (a range of many times over) a negative
/// number: its values are written to three figures.
fn fine_of(d: &settings::Setting) -> f32 {
    if settings::log_scale(d.name) {
        LOG
    } else if d.step > 0.0 {
        d.step
    } else {
        (d.max - d.min) / 1000.0
    }
}

/// The `fine` of a value on a log slider.
const LOG: f32 = -1.0;

/// A value box holding `v`, written with as many decimals as the slider's finest change needs.
fn boxed(v: f32, fine: f32) -> NumberFieldState {
    let mut f = NumberFieldState::new(None);
    f.set_value_formatted(Some(v as f64), shown(v, fine));
    f
}

/// The step an engine knob's slider takes over `range`.
fn knob_step(range: f32) -> f32 {
    if range <= 1.0 {
        0.001
    } else if range <= 10.0 {
        0.01
    } else if range <= 100.0 {
        0.1
    } else {
        1.0
    }
}

/// A value as the slider shows it: as many decimals as its step needs.
fn shown(v: f32, step: f32) -> String {
    if step < 0.0 {
        // A log slider's value, to three figures: 0.0082, 1.25, 340.
        let places = (2 - v.abs().max(1e-9).log10().floor() as i32).clamp(0, 4) as usize;
        return format!("{v:.places$}");
    }
    let places = if step <= 0.0 || step < 0.01 {
        3
    } else if step < 0.1 {
        2
    } else if step < 1.0 {
        1
    } else {
        0
    };
    format!("{v:.places$}")
}

fn slider(
    kit: &Kit,
    s: &State,
    key: String,
    label: &str,
    v: f32,
    (lo, hi, step): (f32, f32, f32),
    changed: bool,
    set: impl Fn(&mut State, f32) + 'static,
) -> El {
    // A log slider (`step` below 0) moves over the value's logarithm, a hundredth of a tenfold a
    // step; its value box takes the value itself.
    let log = step < 0.0;
    let fine = if log {
        0.0001
    } else if step > 0.0 {
        step
    } else {
        (hi - lo) / 1000.0
    };
    let places = shown(fine, fine).split('.').nth(1).map_or(0, |d| d.len()) as u8;
    let set = Rc::new(set);
    let slid = set.clone();
    let (at, from, to, by) = if log {
        (v.max(lo).log10(), lo.log10(), hi.log10(), 0.01)
    } else {
        (v, lo, hi, fine)
    };
    let typed = set.clone();
    let lens = key.clone();
    let field = s
        .fields
        .get(&key)
        .cloned()
        .unwrap_or_else(|| NumberFieldState::new(Some(v as f64)));
    row()
        .gap(8.0)
        .items_center()
        .child(
            Slider::new(key.clone(), at)
                .range(from..=to)
                .step(by)
                .label(if changed {
                    format!("{label} •")
                } else {
                    label.to_string()
                })
                .value_text(shown(v, if log { LOG } else { fine }))
                .width(180.0)
                .on_change(move |s: &mut State, v, _| {
                    slid(s, if log { 10f32.powf(v).clamp(lo, hi) } else { v })
                })
                .build(kit),
        )
        .child(
            NumberField::new(&field)
                .range(lo as f64..=hi as f64)
                .step(fine as f64)
                .decimals(places)
                .allow_empty(false)
                .scrub(true)
                .label(label)
                .width(Some(78.0))
                .on_edit(move |s: &mut State| {
                    s.fields
                        .get_mut(&lens)
                        .expect("every slider has a value box")
                })
                .on_commit(move |s: &mut State, v| {
                    if let Some(v) = v {
                        typed(s, (v as f32).clamp(lo, hi));
                    }
                })
                .build(kit),
        )
}

/// Whether the search (lower case, empty: everything) finds these words.
fn found(q: &str, words: &[&str]) -> bool {
    q.is_empty()
        || q.split_whitespace().all(|w| {
            words
                .iter()
                .any(|t| t.to_lowercase().replace('_', " ").contains(w))
        })
}

fn group(kit: &Kit, s: &State, title: &str, rows: Vec<El>) -> El {
    // While searching, every group with a match is open.
    let open = !s.search.text.trim().is_empty() || s.open.iter().any(|g| g == title);
    let name = title.to_string();
    let mut c = Collapsible::new(title, open)
        .arrow_always()
        .on_toggle(move |s: &mut State| {
            if let Some(i) = s.open.iter().position(|g| *g == name) {
                s.open.remove(i);
            } else {
                s.open.push(name.clone());
            }
        });
    if open {
        c = c.child(col().gap(10.0).padding(4.0).children(rows));
    }
    c.build(kit)
}

fn button(kit: &Kit, label: &str, f: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .on_press_tx(f)
        .build(kit)
}

/// An app tab's line and buttons: what isn't saved yet, what the app set itself, and saving.
fn app_bar(kit: &Kit, s: &State, t: &tok::Theme) -> Vec<El> {
    let Some(app) = apps::app(s.tab) else {
        return Vec::new();
    };
    let name = apps::TABS[s.tab];
    let unsaved = s.unsaved(s.tab);
    let own = match &s.current[s.tab] {
        Some(c) if c.is_empty() => format!("{name} on this PC follows its defaults."),
        Some(c) => format!(
            "{name} on this PC changed {} of them itself (shown as \"app\").",
            c.len()
        ),
        None => format!("{name}'s own settings: {}.", apps::source(app)),
    };
    let line = if unsaved == 0 {
        format!("{name}'s defaults, as saved. {own}")
    } else {
        format!("{unsaved} changed from {name}'s saved defaults (•). {own}")
    };
    vec![
        text(line)
            .font(type_::BODY)
            .color(t.text_secondary)
            .wrap()
            .w(278.0),
        row()
            .gap(8.0)
            .child(button(kit, &format!("Save as {name} defaults"), |s, _| {
                s.save_profile()
            }))
            .child(button(kit, "Revert", |s, _| s.revert_profile())),
        button(kit, &format!("Take {name}'s own settings"), |s, _| {
            s.take_current()
        }),
    ]
}

/// The scenes: the liquid, the gas on the graphics card.
const SCENES: [&str; 2] = ["Liquid", "Gas"];
fn scene_picker(kit: &Kit, s: &State) -> El {
    SegmentedControl::new(&SCENES, Some(usize::from(s.showing_gas())))
        .label("Scene")
        .width(Some(278.0))
        .on_pick(|s: &mut State, i, _| {
            s.lab.showing_gas.store(i == 1, Ordering::Relaxed);
            s.ink_end();
            s.dirty = true;
        })
        .build(kit)
}

/// The Gas scene's panel: Vinyl's sliders.
fn gas_panel(kit: &Kit, s: &State, t: &tok::Theme) -> El {
    let vals = s.lab.gas.lock().unwrap().vals.clone();
    let mut panel = col()
        .w(310.0)
        .min_w(310.0)
        .h_full()
        .gap(12.0)
        .padding(16.0)
        .fill(t.card)
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(text("Goo lab").font(type_::TITLE).color(t.text))
        .child(scene_picker(kit, s))
        .child(
            text("Wall's gas on the graphics card (engine::gpu), with Vinyl's jets round a disc. Left drag moves the disc, the scroll wheel scales it.")
                .font(type_::BODY)
                .color(t.text_secondary)
                .wrap()
                .w(278.0),
        );
    for name in gas::GROUPS {
        let rows = gas::GAS
            .iter()
            .enumerate()
            .filter(|(_, g)| g.group == name)
            .map(|(i, g)| {
                slider(
                    kit,
                    s,
                    format!("g-{i}"),
                    g.label,
                    vals[i],
                    (g.min, g.max, g.step),
                    (vals[i] - g.default).abs() > 1e-6,
                    move |s, v| s.set_gas(i, v),
                )
            })
            .collect::<Vec<El>>();
        panel = panel.child(group(kit, s, name, rows));
    }
    panel
        .child(button(kit, "Defaults", |s, _| {
            for (i, g) in gas::GAS.iter().enumerate() {
                s.set_gas(i, g.default);
            }
            s.status = "Every gas setting back to Vinyl's default.".into();
        }))
        .child(
            text(s.status.clone())
                .font(type_::BODY)
                .color(t.text_secondary)
                .wrap()
                .w(278.0),
        )
}

/// The Gas scene's stage: left drag moves the disc, the scroll wheel scales it.
fn gas_stage(s: &State) -> El {
    let _ = s;
    rune::el()
        .effect(gfx::SLOT)
        .key("gas")
        .w_full()
        .grow(1.0)
        .on_wheel(|s: &mut State, w: rune::WheelEvent, _: &mut Tx| {
            // A notch up (about 100 points) grows the disc by a tenth, down shrinks it.
            let i = gas::G::Size as usize;
            let g = &gas::GAS[i];
            let now = s.lab.gas.lock().unwrap().vals[i];
            s.set_gas(i, (now * (w.dy / 1000.0).exp()).clamp(g.min, g.max));
            true
        })
        .on_drag(|s: &mut State, d: &mut Drag, _: &mut Tx| {
            if d.phase == Phase::Down {
                s.dragged = (0.0, 0.0);
                return;
            }
            let mut g = s.lab.gas.lock().unwrap();
            g.offset.0 += d.dx - s.dragged.0;
            g.offset.1 += d.dy - s.dragged.1;
            s.dragged = (d.dx, d.dy);
        })
}

fn gas_view(s: &State, kit: &Kit, t: &tok::Theme) -> El {
    let paused = s.lab.paused.load(Ordering::Relaxed);
    let bar = row()
        .w_full()
        .gap(8.0)
        .padding(10.0)
        .items_center()
        .child(button(
            kit,
            if paused { "Play" } else { "Pause" },
            |s, _| {
                let p = !s.lab.paused.load(Ordering::Relaxed);
                s.lab.paused.store(p, Ordering::Relaxed);
            },
        ))
        .child(button(kit, "Reset gas", |s, _| {
            s.lab.gas.lock().unwrap().reset = true
        }))
        .child(button(kit, "Centre disc", |s, _| {
            s.lab.gas.lock().unwrap().offset = (0.0, 0.0)
        }))
        .child(rune::spacer())
        .child(
            text(s.readout.clone())
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary)
                .truncate(),
        );
    let left = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(bar)
        .child(gas_stage(s));
    root(
        row()
            .w_full()
            .h_full()
            .fill(t.bg)
            .child(left)
            .child(gas_panel(kit, s, t)),
        Vec::new(),
    )
}

/// The settings on the right: none of the liquids' (the left panel's), nor how many buckets
/// there are and which one pours (the panel over the liquid's).
fn on_the_right(d: &settings::Setting) -> bool {
    !liquid_group(d.group) && d.name != "buckets" && d.name != "ink_bucket"
}

/// The base liquid's and the buckets' groups, shown in the left panel.
fn liquid_group(g: &str) -> bool {
    g == "Base liquid" || g.starts_with("Bucket ")
}

/// Setting `i`'s row: a slider, a checkbox for an on/off one, or a choice's list.
fn setting_row(kit: &Kit, s: &State, i: usize, layer: &mut Vec<El>) -> El {
    let d = &SETTINGS[i];
    let v = s.vals[i];
    // A choice (the surface pattern, Power): the engine's list.
    if let Some(list) = settings::options(d.name) {
        let now = list[(v.round() as usize).min(list.len() - 1)];
        return Select::new(d.name, list)
            .label(d.label)
            .appearance(SelectAppearance::Field)
            .width(278.0)
            .current(Some(now))
            .open(s.picking == Some(i))
            .on_toggle(move |s: &mut State| {
                s.picking = if s.picking == Some(i) { None } else { Some(i) }
            })
            .on_close(|s: &mut State| s.picking = None)
            .on_choose(move |s: &mut State, v, _| {
                s.picking = None;
                if let Some(k) = list.iter().position(|n| *n == v) {
                    s.set(i, k as f32);
                }
            })
            .build(kit, layer);
    }
    let base = if s.tab == 0 {
        d.default
    } else {
        s.profiles[s.tab][i]
    };
    let own = s.current[s.tab]
        .as_ref()
        .and_then(|c| c.iter().find(|(k, _)| *k == i))
        .map(|(_, v)| *v);
    let label = match own {
        Some(o) => format!(
            "{} (app: {})",
            d.label,
            shown(
                o,
                if settings::log_scale(d.name) {
                    LOG
                } else if d.step > 0.0 {
                    d.step
                } else {
                    0.001
                }
            )
        ),
        None => d.label.to_string(),
    };
    // An on/off setting (0 or 1, step 1): a checkbox.
    if d.min == 0.0 && d.max == 1.0 && d.step == 1.0 {
        let on = v > 0.5;
        let text = if (v - base).abs() > 1e-6 {
            format!("{label} •")
        } else {
            label
        };
        return Checkbox::new(on)
            .label(text)
            .on_toggle(move |s: &mut State| s.set(i, if on { 0.0 } else { 1.0 }))
            .build(kit);
    }
    let step = if settings::log_scale(d.name) {
        LOG
    } else {
        d.step
    };
    slider(
        kit,
        s,
        format!("s-{}", d.name),
        &label,
        v,
        (d.min, d.max, step),
        (v - base).abs() > 1e-6,
        move |s, v| s.set(i, v),
    )
}

/// The rows of group `g` that are shown and match the search `q`.
fn group_rows(kit: &Kit, s: &State, g: &str, q: &str, layer: &mut Vec<El>) -> Vec<El> {
    (0..SETTINGS.len())
        .filter(|&i| {
            let d = &SETTINGS[i];
            d.group == g
                && i != S::SHAPE as usize
                && on_the_right_or_liquid(d)
                && settings::shown(i, &s.vals)
                && found(q, &[d.group, d.name, d.label, d.about])
        })
        .map(|i| setting_row(kit, s, i, layer))
        .collect()
}

/// Every setting that has a row somewhere (all but how many buckets there are and which pours).
fn on_the_right_or_liquid(d: &settings::Setting) -> bool {
    on_the_right(d) || liquid_group(d.group)
}

/// Bucket `k`'s colour (1 on; 0 the base liquid's), for its swatch.
fn liquid_colour(s: &State, k: usize) -> rune::Color {
    let (hue, vivid) = if k == 0 {
        (
            s.vals[S::LIQUID_HUE as usize],
            s.vals[S::LIQUID_SATURATION as usize],
        )
    } else {
        let at = S::B1_HUE as usize + (k - 1) * settings::BUCKET_SETTINGS;
        (s.vals[at], s.vals[at + 1])
    };
    let [r, g, b] = engine::host::hsv(hue / 360.0, vivid);
    let lin = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    rune::Color {
        r: lin(r),
        g: lin(g),
        b: lin(b),
        a: 1.0,
    }
}

/// A round swatch of colour `c`, `size` across.
fn swatch(c: rune::Color, size: f32, t: &tok::Theme) -> El {
    rune::el()
        .size(size, size)
        .radius(size / 2.0)
        .fill(c)
        .border(1.0, t.card_border)
}

/// How many buckets there are.
fn bucket_count(s: &State) -> usize {
    (s.vals[S::BUCKETS as usize].round() as usize).clamp(1, settings::MOST_BUCKETS)
}

/// The left panel: the base liquid and every bucket, each with its settings, and a bucket added
/// or taken away.
fn liquids_panel(kit: &Kit, s: &State, t: &tok::Theme, layer: &mut Vec<El>) -> El {
    let q = s.search.text.trim().to_lowercase();
    let n = bucket_count(s);
    let mut panel = col()
        .w(310.0)
        .min_w(310.0)
        .h_full()
        .gap(12.0)
        .padding(16.0)
        .fill(t.card)
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(text("Liquids").font(type_::TITLE).color(t.text))
        .child(
            text("The base liquid the shape holds, and the buckets you pour from: each mixes into the water by its share.")
                .font(type_::BODY)
                .color(t.text_secondary)
                .wrap()
                .w(278.0),
        );
    let base = group_rows(kit, s, "Base liquid", &q, layer);
    if !base.is_empty() {
        panel = panel.child(
            row()
                .gap(8.0)
                .items_center()
                .child(swatch(liquid_colour(s, 0), 16.0, t))
                .child(text("Base liquid").font(type_::LABEL).color(t.text)),
        );
        panel = panel.child(group(kit, s, "Base liquid", base));
    }
    for k in 1..=n {
        let title = format!("Bucket {k}");
        let rows = group_rows(kit, s, &title, &q, layer);
        if rows.is_empty() {
            continue;
        }
        let mut head = row()
            .w(278.0)
            .gap(8.0)
            .items_center()
            .child(swatch(liquid_colour(s, k), 16.0, t))
            .child(text(title.clone()).font(type_::LABEL).color(t.text))
            .child(rune::spacer());
        if n > 1 {
            head = head.child(
                Button::new("Remove")
                    .variant(ButtonVariant::GhostMuted)
                    .on_press_tx(move |s: &mut State, _| {
                        s.buckets_changed(|g| g.remove_bucket(k));
                        s.status = format!(
                            "Bucket {k} taken away: its liquid in the water is base liquid again."
                        );
                    })
                    .build(kit),
            );
        }
        panel = panel.child(head).child(group(kit, s, &title, rows));
    }
    if n < settings::MOST_BUCKETS {
        panel = panel.child(button(kit, "Add bucket", |s, _| {
            s.buckets_changed(|g| g.add_bucket().is_some());
            let n = bucket_count(s);
            s.open.push(format!("Bucket {n}"));
            s.status = format!("Bucket {n} added.");
        }));
    }
    panel
}

/// Over the liquid: the buckets to pour from, the one that pours marked.
fn bucket_picker(s: &State, t: &tok::Theme) -> El {
    let from = (s.vals[S::INK_BUCKET as usize].round() as usize).clamp(1, bucket_count(s));
    let mut bar = row()
        .gap(8.0)
        .padding(8.0)
        .radius(12.0)
        .items_center()
        .fill(t.card.alpha(0.88))
        .border(1.0, t.card_border)
        .child(text("Pour from").font(type_::LABEL).color(t.text_secondary));
    for k in 1..=bucket_count(s) {
        let c = liquid_colour(s, k);
        let on = k == from;
        let ink = if c.luminance() > 0.35 {
            rune::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            }
        } else {
            rune::Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            }
        };
        bar = bar.child(
            row()
                .key(format!("pour-{k}"))
                .size(30.0, 30.0)
                .radius(15.0)
                .items_center()
                .justify_center()
                .fill(c)
                .border(
                    if on { 3.0 } else { 1.0 },
                    if on { t.text } else { t.card_border },
                )
                .child(text(k.to_string()).font(type_::LABEL).color(ink))
                .on_press(move |s: &mut State| s.set(S::INK_BUCKET as usize, k as f32)),
        );
    }
    bar
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let kit = Kit::neutral(true);
    if s.showing_gas() {
        return gas_view(s, &kit, &t);
    }
    let mut layer = Vec::new();
    let mut panel = col()
        .w(330.0)
        .min_w(330.0)
        .h_full()
        .gap(12.0)
        .padding(16.0)
        .fill(t.card)
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(text("Goo lab").font(type_::TITLE).color(t.text))
        .child(scene_picker(&kit, s))
        .child(
            SegmentedControl::new(&apps::TABS, Some(s.tab))
                .label("Profile")
                .width(Some(278.0))
                .on_pick(|s: &mut State, i, _| s.pick(i))
                .build(&kit),
        )
        .child(
            text("Left drag moves the shape. Right drag pours a stream from the bucket picked over the liquid, while it's held.")
                .font(type_::BODY)
                .color(t.text_secondary)
                .wrap()
                .w(278.0),
        )
        .child(
            TextInput::new(&s.words)
                .placeholder("Text in the shape")
                .label("Text in the shape")
                .width(Some(278.0))
                .on_edit(|s: &mut State| {
                    s.dirty = true;
                    &mut s.words
                })
                .on_change(|s: &mut State, _| s.typed())
                .build(&kit),
        )
        .children(app_bar(&kit, s, &t))
        .child(
            TextInput::new(&s.search)
                .placeholder("Search settings")
                .width(Some(278.0))
                .on_edit(|s: &mut State| &mut s.search)
                .build(&kit),
        )
        .child(
            SegmentedControl::new(settings::options("shape").unwrap_or(&[]), Some(s.vals[S::SHAPE as usize].round() as usize))
                .label("Shape")
                .width(Some(278.0))
                .on_pick(|s: &mut State, i, _| s.set(S::SHAPE as usize, i as f32))
                .build(&kit),
        );
    let q = s.search.text.trim().to_lowercase();
    let mut groups: Vec<&str> = Vec::new();
    for d in SETTINGS {
        if on_the_right(d) && !groups.contains(&d.group) {
            groups.push(d.group);
        }
    }
    // Each category a tab, the tabs wrapping onto as many lines as they take, so every one is in
    // sight (until 2026-12-14 they sat in one row that scrolled sideways, and the categories past
    // the panel's edge could be reached only by searching); while searching, every category
    // with a match, one after another.
    let mut tabs = row().w(298.0).flex_wrap().gap(6.0).py(2.0);
    for g in &groups {
        let name = g.to_string();
        let on = s.category == *g;
        tabs = tabs.child(
            Button::new(*g)
                .variant(if on {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Ghost
                })
                .on_press_tx(move |s: &mut State, _| {
                    s.category = name.clone();
                    s.dirty = true;
                })
                .build(&kit),
        );
    }
    panel = panel.child(tabs);
    if q.is_empty() {
        let g = groups
            .iter()
            .find(|g| **g == s.category)
            .copied()
            .unwrap_or(groups[0]);
        panel = panel.child(
            col()
                .gap(10.0)
                .padding(4.0)
                .children(group_rows(&kit, s, g, &q, &mut layer)),
        );
    } else {
        for g in &groups {
            let rows = group_rows(&kit, s, g, &q, &mut layer);
            if !rows.is_empty() {
                panel = panel
                    .child(text(*g).font(type_::SECTION).color(t.text_secondary))
                    .child(col().gap(10.0).padding(4.0).children(rows));
            }
        }
    }
    panel = panel
        .child(row().gap(8.0).child(button(&kit, "Copy settings", |s, tx| {
            tx.copy(s.settings_json());
            s.status = "Settings copied.".into();
        })))
        .child(button(&kit, "Defaults", |s, _| {
            if s.tab > 0 {
                s.revert_profile();
                return;
            }
            for (i, d) in SETTINGS.iter().enumerate() {
                s.set(i, d.default);
            }
            for i in 0..KNOBS.len() {
                s.set_knob(i, None);
            }
            s.status = "Every setting and knob back to its default.".into();
        }))
        .child(
            text(s.status.clone())
                .font(type_::BODY)
                .color(t.text_secondary)
                .wrap()
                .w(278.0),
        );
    let liquids = liquids_panel(&kit, s, &t, &mut layer);

    let paused = s.lab.paused.load(Ordering::Relaxed);
    let bar = row()
        .w_full()
        .gap(8.0)
        .padding(10.0)
        .items_center()
        .child(button(
            &kit,
            if paused { "Play" } else { "Pause" },
            |s, _| {
                let p = !s.lab.paused.load(Ordering::Relaxed);
                s.lab.paused.store(p, Ordering::Relaxed);
            },
        ))
        .child(button(&kit, "Reset liquid", |s, _| {
            s.lab.goo.lock().unwrap().reset()
        }))
        .child(button(&kit, "Tab switch", |s, _| {
            s.lab.goo.lock().unwrap().shake()
        }))
        .child(button(&kit, "Burst", |s, _| {
            s.lab.goo.lock().unwrap().burst()
        }))
        .child(rune::spacer())
        .child(
            text(s.readout.clone())
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary)
                .truncate(),
        );
    let stage = rune::el()
        .effect(gfx::SLOT)
        .key("goo")
        .w_full()
        .grow(1.0)
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
            let z = s.zoom();
            let (x, y) = (d.x / z, d.y / z);
            if tx.button() == PointerButton::Secondary {
                match d.phase {
                    Phase::Down => {
                        s.ink = Some((x, y, 0.0, 0.0, Instant::now()));
                        s.lab.goo.lock().unwrap().stream_at(Some(Stream {
                            x,
                            y,
                            vx: 0.0,
                            vy: 0.0,
                        }));
                    }
                    Phase::Move => {
                        if let Some((x0, y0, mut vx, mut vy, t0)) = s.ink {
                            let now = Instant::now();
                            let dt = now.duration_since(t0).as_secs_f32();
                            if dt > 0.001 {
                                // The pointer's speed, smoothed over about 30 ms.
                                let a = (dt / 0.03).min(1.0);
                                vx += ((x - x0) / dt - vx) * a;
                                vy += ((y - y0) / dt - vy) * a;
                            }
                            s.ink = Some((x, y, vx, vy, now));
                            s.lab
                                .goo
                                .lock()
                                .unwrap()
                                .stream_at(Some(Stream { x, y, vx, vy }));
                        }
                    }
                    Phase::Up => s.ink_end(),
                }
                return;
            }
            let mut g = s.lab.goo.lock().unwrap();
            match d.phase {
                Phase::Down => {
                    s.dragged = (0.0, 0.0);
                    g.grab();
                }
                Phase::Move => {
                    g.drag((d.dx - s.dragged.0) / z, (d.dy - s.dragged.1) / z);
                    s.dragged = (d.dx, d.dy);
                }
                Phase::Up => {
                    g.drag((d.dx - s.dragged.0) / z, (d.dy - s.dragged.1) / z);
                    g.release();
                }
            }
        });
    // The bucket picker floats over the liquid's top left corner.
    let stage = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(stage.h_full())
        .child(bucket_picker(s, &t).absolute(12.0, 12.0));
    let middle = col().grow(1.0).min_w(0.0).h_full().child(bar).child(stage);
    root(
        row()
            .w_full()
            .h_full()
            .fill(t.bg)
            .child(liquids)
            .child(middle)
            .child(panel),
        layer,
    )
}

/// Twice a second: the readout, the text for the compositor, and the settings saved.
fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    tx.wake_after(Duration::from_millis(500));
    {
        let mut w = s.lab.words.lock().unwrap();
        if *w != s.words.text {
            *w = s.words.text.clone();
        }
    }
    let now = Instant::now();
    let secs = now.duration_since(s.last.0).as_secs_f64();
    if secs < 0.5 {
        return false;
    }
    let st = s.lab.stats.lock().unwrap();
    let (frames, steps, busy) = (
        st.frames - s.last.1,
        st.steps - s.last.2,
        st.busy - s.last.3,
    );
    let why = if st.ripple < st.asked * 0.99 {
        " (capped: half the shape)"
    } else {
        ""
    };
    // Detail as drawn, and why it isn't the Detail asked for: the cost limit where the liquid runs.
    let most = if st.chip {
        engine::host::CHIP_MOST_CELLS
    } else {
        engine::host::PROCESSOR_MOST_CELLS
    };
    let coarser = if st.cell > st.cell_asked * 1.01 {
        format!(" (asked {:.2}: at most {most} cells)", st.cell_asked)
    } else {
        String::new()
    };
    let grid = format!(
        " · grid {}×{} · detail {:.2} px a cell{coarser} · feature {:.1} px{why}",
        st.grid.0, st.grid.1, st.cell, st.ripple
    );
    s.last = (now, st.frames, st.steps, st.busy);
    drop(st);
    if s.dirty {
        s.dirty = false;
        if let Err(e) = saved::store(&s.saved()) {
            s.status = format!("Couldn't save the settings: {e}");
        }
    }
    if s.lab.showing_gas.load(Ordering::Relaxed) {
        let st = s.lab.stats.lock().unwrap();
        let note = if st.note.is_empty() {
            String::new()
        } else {
            format!(" · {}", st.note)
        };
        s.readout = format!("{:.0} fps · {}{note}", frames as f64 / secs, st.gas);
        return true;
    }
    let per = if steps > 0 {
        format!(" · {:.2} ms a step", busy * 1000.0 / steps as f64)
    } else {
        String::new()
    };
    s.readout = format!(
        "{:.0} fps · {:.0} steps/s{per}",
        frames as f64 / secs,
        steps as f64 / secs
    ) + &grid;
    true
}

/// The one liquid, shared by the window's state and the compositor.
fn lab() -> Arc<Lab> {
    static LAB: OnceLock<Arc<Lab>> = OnceLock::new();
    LAB.get_or_init(|| {
        Arc::new(Lab {
            goo: Mutex::new(Goo::default()),
            gas: Mutex::new(gas::GasScene::default()),
            showing_gas: AtomicBool::new(false),
            words: Mutex::new(String::new()),
            paused: AtomicBool::new(false),
            stats: Mutex::new(Stats::default()),
        })
    })
    .clone()
}

fn main() {
    // The window and taskbar show the exe's own icon (resource 1, embedded by build.rs).
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);
    let mut spec = AppSpec::new("Goo lab", (1200.0, 720.0), || State::new(lab()), view);
    spec.poll = Some(poll);
    App::new(spec).compositor(gfx::GooPaint::new(lab())).run();
}
