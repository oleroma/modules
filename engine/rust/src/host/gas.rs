//! Gas: the engine's fluid as a gas (Wall's smoke round its record), run the way every app's
//! liquid is, through one facade, on the engine's one settings list ([`SETTINGS`]): the same
//! settings mean the same in every app, and an app uses those that apply to it (a gas has no
//! layer: Wave speed for its Layer depth and Gravity; it rises along the screen; a solid moves
//! through it). An app sets them by name each frame, as its scene says, and steps each gas by its
//! key. The grid's cells are a Performance level's Cell size ([`cell_of`]). The source that pours it
//! is the app's WGSL.

use super::follow::{self, Beats};
use super::freeze::{self, Freeze};
use super::jets::{self, Control, Jets, Notes, Sight};
use super::lights::{self, Drift};
use super::music::{Ear, Taste};
use super::pace::Falls;
use super::rest::{self, Rest, Touch};
use super::settings::{self, S, SETTINGS};
use crate::bank::json::Json;
use crate::gpu::{Band, Effects, Fluid, Step};
use crate::work::{self, Count, Timing};
use std::collections::{HashMap, HashSet};

/// The source of a gas whose app gives none: its body is solid, and its jets take the colours of the
/// picture on it.
const COVER: &str = include_str!("cover.wgsl");
/// What an app's shader reads a gas's light with ([`Gases::light`], [`Gases::bloom`]): `gas_light(texture,
/// sampler, uv)` and `gas_screen(light, pixel)`, to put in front of it.
pub const WGSL: &str = crate::gpu::light::READ_WGSL;

/// A free shear flow's mixing length over its width (Prandtl's, a round jet's).
pub const MIXING_LENGTH: f32 = 0.075;
/// The width of the jet Turbulence mixes as at 1, mm on the screen (14 px).
pub const MIXING_WIDTH_MM: f32 = crate::pushes::UNIT * crate::material::MM_PER_DIP;

/// The settings a gas runs on ([`effects_of`], [`fade_of`], [`Gases::step`]), in the order an
/// app shows them: every one that controls a fluid but what needs a layer under it (Layer depth,
/// Shallows) or a liquid's buckets and finger. An app with a gas shows these, with the engine's
/// names, units and ranges (Olex 2026-12-18: "nothing that controls simulation should be app
/// specific").
pub const USES: [S; 22] = [
    S::NU,
    S::FLOW,
    S::COMPRESSIBLE,
    S::WAVE,
    S::TURBULENCE,
    S::BACKSCATTER,
    S::DRAG,
    S::SWIRL,
    S::SWIRL_SIZE,
    S::SWIRL_ENERGY,
    S::FLOW_SPEED,
    S::RISE,
    S::RISE_X,
    S::RISE_Y,
    S::GRIP,
    S::CLING,
    S::SPIN,
    S::INK_SPREAD,
    S::INK_FADE,
    S::COLOUR_MIX,
    S::COVER_COLOUR,
    S::COVER_DEEPER,
];

/// Every setting a gas runs on, in the order an app shows them: the flow's ([`USES`]), the jets'
/// ([`settings::JETS`]), the light's round its solid ([`settings::RIM`]), its own glow's
/// ([`settings::GLOW`]), its colours' and bloom's ([`settings::GAS_LOOK`]) and the freeze's
/// ([`settings::FREEZE`]); each with what belongs to it right after it: its randomness, then how it
/// follows the music.
pub fn all() -> impl Iterator<Item = S> {
    let own = USES.into_iter();
    let own = own.chain(settings::JETS);
    let own = own.chain(settings::RIM).chain(settings::GLOW);
    let own = own.chain(settings::GAS_LOOK);
    own.chain(settings::FREEZE).flat_map(|s| {
        let random = settings::RANDOMNESS.iter();
        // (After its randomness, where it has any.)
        let of = random
            .clone()
            .find(|(_, r)| *r == s)
            .map_or(s, |(of, _)| *of);
        let waits = of == s && random.clone().any(|(of, _)| *of == s);
        let follows = settings::FOLLOWS.iter().find(|f| f.setting == of);
        let follows = follows.filter(|_| !waits);
        let music = follows.into_iter().flat_map(|f| [f.source, f.by]);
        std::iter::once(s).chain(music)
    })
}

/// Whether a gas runs on setting `name` ([`all`]).
pub fn uses(name: &str) -> bool {
    all().any(|s| SETTINGS[s as usize].name == name)
}

/// Whether setting `s`, one a gas runs on, does anything with the settings `vals`.
pub fn acts(s: S, vals: &[f32]) -> bool {
    let lit: [&[S]; 3] = [&settings::RIM, &settings::GLOW, &settings::GAS_LOOK];
    match s {
        S::WAVE => vals[S::COMPRESSIBLE as usize] > 0.5,
        S::COVER_DEEPER => vals[S::COVER_COLOUR as usize] > 0.0,
        s if settings::JETS.contains(&s) => jets::acts(s, vals),
        s if lit.iter().any(|all| all.contains(&s)) => lights::acts(s, vals),
        s if settings::FREEZE.contains(&s) => freeze::acts(s, vals),
        s => {
            let mut follows = settings::FOLLOWS.iter();
            match follows.find(|f| f.source == s || f.by == s) {
                Some(f) => acts(f.setting, vals) && follow::acts(f, s, vals),
                None => true,
            }
        }
    }
}

/// Whether anything of a gas with settings `vals` hears the music: an app listens, and hands it on
/// ([`Gases::hear`]), only while it does.
pub fn hears(vals: &[f32]) -> bool {
    Notes::of(vals).is_some() || follow::any(vals)
}

/// What an engine before 0.72.0 had the music's jets set to ([`carried`]), by name, and its defaults.
const MUSIC_BEFORE: [(&str, f32); 13] = [
    ("music_power", 0.0),
    ("music_gas", 50.0),
    ("music_thin_faster", 50.0),
    ("music_fall", 0.12),
    ("music_lows", 100.0),
    ("music_lows_width", 24.0),
    ("music_mids", 100.0),
    ("music_mids_width", 9.0),
    ("music_highs", 100.0),
    ("music_highs_width", 3.0),
    ("music_lows_to", 200.0),
    ("music_highs_from", 3000.0),
    ("music_quietest", -24.0),
];

/// Whether `name` is a setting an older engine's gas had and [`carried`] turns into today's: of the
/// music's jets before 0.72.0, or of the light behind before 0.78.0.
pub fn was(name: &str) -> bool {
    MUSIC_BEFORE.iter().any(|(n, _)| *n == name) || lights::was(name)
}

/// The music's jets as they were saved before 0.72.0, when they had sliders of their own, as today's
/// settings: what to set so that they blow as they did. `saved` gives a setting's value by its name, the
/// old ones' where saved and today's as they are now. Empty when nothing old is saved.
///
/// Alone, the music's jets come out as they were. Beside others they now share those's Gas and randomness.
/// The light behind it, as it was before 0.78.0, is carried over too. Once these are set, the app forgets
/// the old ones.
pub fn carried(saved: impl Fn(&str) -> Option<f32>) -> Vec<(S, f32)> {
    let mut set = carried_jets(&saved);
    set.extend(lights::carried(&saved));
    for (s, v) in &mut set {
        let d = &SETTINGS[*s as usize];
        *v = v.clamp(d.min, d.max);
    }
    set
}

fn carried_jets(saved: impl Fn(&str) -> Option<f32>) -> Vec<(S, f32)> {
    if MUSIC_BEFORE.iter().all(|(name, _)| saved(name).is_none()) {
        return Vec::new();
    }
    let was = |name: &str| {
        let default = MUSIC_BEFORE.iter().find(|(n, _)| *n == name);
        saved(name).unwrap_or(default.map_or(0.0, |(_, v)| *v))
    };
    let now = |s: S| saved(SETTINGS[s as usize].name).unwrap_or(SETTINGS[s as usize].default);
    let mut set = vec![
        (S::NOTE_FALL, was("music_fall")),
        (S::LOWS_TO, was("music_lows_to")),
        (S::HIGHS_FROM, was("music_highs_from")),
        (S::QUIETEST, was("music_quietest")),
    ];
    let power = was("music_power");
    if power > 0.0 {
        let faster = was("music_thin_faster") / 100.0;
        let alone = now(S::JETS) < 0.5;
        let wide = |s: f32| s.max(SETTINGS[S::JET_WIDTH as usize].min);
        let width = wide(if alone {
            was("music_mids_width")
        } else {
            now(S::JET_WIDTH)
        });
        // (Thinner was faster from 24 degrees on; now it is from Width on.)
        let speed = (24.0 / width).powf(faster);
        let push = power * speed * speed;
        let strength = if alone {
            push.min(SETTINGS[S::JET_POWER as usize].max)
        } else {
            now(S::JET_POWER).max(1.0)
        };
        let times = push / strength;
        set.push((S::JET_THIN_FASTER, 100.0 * faster));
        if alone {
            set.extend([
                (S::JET_POWER, strength),
                (S::JET_GAS, was("music_gas") * speed / times),
                (S::JET_WIDTH, width),
                (S::JET_RANDOM_POWER, 0.0),
                (S::JET_RANDOM_GAS, 0.0),
                (S::JET_RANDOM_WIDTH, 0.0),
                // (Nor did they follow what the other jets do.)
                (S::JET_POWER_FOLLOWS, 0.0),
                (S::JET_GAS_FOLLOWS, 0.0),
                (S::JET_WIDTH_FOLLOWS, 0.0),
            ]);
        }
        for (note, note_width, part) in [
            (S::NOTE_LOWS, S::NOTE_LOWS_WIDTH, "music_lows"),
            (S::NOTE_MIDS, S::NOTE_MIDS_WIDTH, "music_mids"),
            (S::NOTE_HIGHS, S::NOTE_HIGHS_WIDTH, "music_highs"),
        ] {
            set.push((note, was(part) * times));
            set.push((note_width, 100.0 * was(&format!("{part}_width")) / width));
        }
    }
    set
}

/// The settings at their defaults, in [`SETTINGS`]' order.
pub fn gas_defaults() -> Vec<f32> {
    SETTINGS.iter().map(|s| s.default).collect()
}

/// A named set of a gas's values to start from.
#[derive(Clone, Debug)]
pub struct Look {
    pub name: String,
    pub note: String,
    /// Every setting, in [`SETTINGS`]' order.
    pub vals: Vec<f32>,
}

/// Vinyl's looks (`looks/vinyl.json`: what every look has, and what each sets besides), the first
/// its default: "Random bursts" (Olex 2026-12-28).
pub fn looks() -> Vec<Look> {
    let file = Json::parse(include_str!("looks/vinyl.json"));
    let looks = file.as_ref().and_then(|f| f.get("looks")?.arr());
    let every = file.as_ref().and_then(|f| f.get("every"));
    looks
        .unwrap_or_default()
        .iter()
        .map(|l| {
            let mut vals = gas_defaults();
            for given in [every, l.get("set")].into_iter().flatten() {
                put(&mut vals, given);
            }
            Look {
                name: l.str_or("name", "").to_owned(),
                note: l.str_or("note", "").to_owned(),
                vals,
            }
        })
        .collect()
}

/// Puts the settings `given` by name into `vals`, held in range.
fn put(vals: &mut [f32], given: &Json) {
    for (v, s) in vals.iter_mut().zip(SETTINGS) {
        if let Some(x) = given.get(s.name).and_then(Json::num) {
            *v = (x as f32).clamp(s.min, s.max);
        }
    }
}

/// Where a gas lies and what pours it, a frame: the source's uniform block (binding 0, at most
/// [`crate::gpu::APP_UNIFORMS_MAX`] bytes), its grid's rectangle (design units), a ring's radii
/// round its middle, its cells across, the solid moving through it (centre and radius), how
/// many millimetres a design unit is on the screen (the settings are in mm and seconds), and
/// whether it carries colour.
pub struct GasPlace {
    pub uniforms: Vec<u8>,
    pub rect: [f32; 4],
    pub ring: Option<[f32; 2]>,
    pub cells: u32,
    pub body: Option<[f32; 3]>,
    pub mm: f32,
    /// Whether its source pours colour (`gas_colour`), mixed by Pouring › Colour mixing.
    pub colour: bool,
}

/// What a gas needs of its app now ([`Gases::needs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Needs {
    /// To be stepped and drawn: something of it moves, fades, freezes or thaws, or was changed. Without
    /// it, it looks the same however often it is drawn.
    pub step: bool,
    /// The music ([`Gases::hear`]).
    pub music: bool,
}

/// How many steps a second a gas takes of its app's frames.
#[derive(Clone, Copy, Debug, Default)]
struct Rate {
    steps: f32,
    frames: f32,
    falls: Falls,
    last: Option<f64>,
}

impl Rate {
    /// Whether the frame at time `t` (s) takes a step.
    fn due(&mut self, t: f64) -> bool {
        let Some(last) = self.last.replace(t) else {
            return true;
        };
        let dt = (t - last).max(0.0) as f32;
        self.falls.due(self.steps, self.frames, dt)
    }
}

/// What gas `at` lets be seen of jets that need `room` mm in front of them; none: with no room asked for,
/// or no solid to blow from, they may open anywhere.
fn sight_of(at: &GasPlace, room: f32) -> Option<Sight> {
    let body = at.body.filter(|_| room > 0.0)?;
    Some(Sight {
        body,
        rect: at.rect,
        room: room / at.mm.max(1e-6),
    })
}

/// The design units a grid cell is at a Performance level's Cell size `detail` (CSS px a cell, as the
/// liquid's) on a screen of `mm` millimetres a design unit.
pub fn cell_of(detail: f32, mm: f32) -> f32 {
    detail.max(0.1) * crate::material::MM_PER_DIP / mm.max(1e-6)
}

/// The gases of one app, each by its key, on one graphics device.
pub struct Gases {
    fluid: Fluid,
    /// Each gas's settings ([`SETTINGS`]' order), as last set.
    vals: HashMap<String, Vec<f32>>,
    /// Each gas's jets, from its body's rim.
    jets: HashMap<String, Jets>,
    /// Each gas's light, and its own colours (linear).
    lights: HashMap<String, (Clock, Drift)>,
    tints: HashMap<String, Vec<[f32; 3]>>,
    /// How frozen each gas is.
    freezes: HashMap<String, Freeze>,
    /// Each gas's own time.
    clocks: HashMap<String, Clock>,
    /// What hears each gas's music, once it is handed any.
    ears: HashMap<String, Ear>,
    /// How far up the device's volume is, 0..1, as each gas was told.
    volumes: HashMap<String, f32>,
    /// The gases with a picture on their body, and how far each body has turned, radians.
    pictured: HashSet<String>,
    turned: HashMap<String, f32>,
    /// The gases that step less often than they are drawn.
    rates: HashMap<String, Rate>,
    /// How long each gas has been left alone.
    rests: HashMap<String, Rest>,
}

/// A gas's own time, which Flow speed runs slower than ours: all of a gas is told this time, so it is
/// the same gas in slow motion. What moves in ours (the solid in it) is told how fast that is in its.
#[derive(Clone, Copy, Debug, Default)]
struct Clock {
    /// The time it was last moved on to, and how far behind it the gas is, s.
    last: Option<f64>,
    behind: f64,
}

impl Clock {
    /// The gas's time when ours is `t`, having run at `speed` (1 ours) since it was last asked.
    fn at(&mut self, t: f64, speed: f32) -> f64 {
        self.behind += (t - self.last.unwrap_or(t)) * (1.0 - f64::from(speed));
        self.last = Some(t);
        t - self.behind
    }
}

impl Gases {
    pub fn new(device: &wgpu::Device) -> Gases {
        Gases {
            fluid: Fluid::new(device),
            vals: HashMap::new(),
            jets: HashMap::new(),
            lights: HashMap::new(),
            tints: HashMap::new(),
            freezes: HashMap::new(),
            clocks: HashMap::new(),
            ears: HashMap::new(),
            volumes: HashMap::new(),
            pictured: HashSet::new(),
            turned: HashMap::new(),
            rates: HashMap::new(),
            rests: HashMap::new(),
        }
    }

    /// Sets gas `key`'s setting `name` ([`SETTINGS`]); false when there is none of that name.
    pub fn set(&mut self, key: &str, name: &str, v: f32) -> bool {
        let Some(k) = SETTINGS.iter().position(|s| s.name == name) else {
            return false;
        };
        let vals = self.vals.entry(key.to_owned()).or_insert_with(gas_defaults);
        if std::mem::replace(&mut vals[k], v) != v {
            self.changed(key);
        }
        true
    }

    /// Something of gas `key` changed that it isn't stepped with.
    fn changed(&mut self, key: &str) {
        self.rests.entry(key.to_owned()).or_default().change();
    }

    /// Gas `key`'s setting `name`, as set (its default when not).
    pub fn get(&self, key: &str, name: &str) -> Option<f32> {
        let k = SETTINGS.iter().position(|s| s.name == name)?;
        Some(self.vals.get(key).map_or(SETTINGS[k].default, |v| v[k]))
    }

    /// What gas `key`'s settings make of the engine's fluid effects, on a screen of `mm`
    /// millimetres a design unit (the effects are in design units).
    pub fn effects(&self, key: &str, mm: f32, colour: bool) -> Effects {
        let d = gas_defaults();
        effects_of(self.vals.get(key).unwrap_or(&d), mm, colour)
    }

    /// Hands gas `key` the picture on its body, square round it (straight rgba, rows top first), which
    /// its source reads, or none.
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        picture: Option<([u32; 2], &[u8])>,
    ) {
        match picture {
            Some(_) => self.pictured.insert(key.to_owned()),
            None => self.pictured.remove(key),
        };
        self.fluid.picture(device, queue, key, picture);
        self.changed(key);
    }

    /// Tells gas `key` how far its body has turned, radians clockwise, and the picture on it with it.
    pub fn turn(&mut self, key: &str, radians: f32) {
        self.turned.insert(key.to_owned(), radians);
    }

    /// Has gas `key` take `steps` steps a second (a Performance level's) where `frames` frames a second
    /// are drawn: an app calls [`Gases::step`] each frame, and those with no step due take none. Never
    /// told, each frame takes one.
    pub fn rate(&mut self, key: &str, steps: f32, frames: f32) {
        let rate = self.rates.entry(key.to_owned()).or_default();
        (rate.steps, rate.frames) = (steps, frames);
    }

    /// What gas `key` needs of its app now, which would step it with source `wgsl` where `at` says;
    /// nothing is stepped. An app that has come to rest draws again only when this says so.
    pub fn needs(&self, key: &str, wgsl: &str, at: &GasPlace) -> Needs {
        let d = gas_defaults();
        let vals = self.vals.get(key).unwrap_or(&d);
        let paused = self.freezes.get(key).is_some_and(|f| f.paused);
        let now = Touch::of(&self.asked(key, wgsl, at, vals));
        Needs {
            step: self.rests.get(key).is_none_or(|r| r.wakes(&now)),
            music: !paused && hears(vals),
        }
    }

    /// Whether gas `key`'s jets, poured by source `wgsl` with settings `vals`, take the colours of the
    /// picture on its body.
    fn covered(&self, key: &str, wgsl: &str, vals: &[f32]) -> bool {
        wgsl.is_empty() && vals[S::COVER_COLOUR as usize] > 0.0 && self.pictured.contains(key)
    }

    /// The step gas `key` is asked for with settings `vals`, before anything freezes it.
    fn asked(&self, key: &str, wgsl: &str, at: &GasPlace, vals: &[f32]) -> Step {
        let g = |s: S| vals[s as usize];
        let uniforms = if self.covered(key, wgsl, vals) {
            let turned = self.turned.get(key).copied().unwrap_or(0.0);
            let share = |s: S| g(s) / 100.0;
            let cover = [share(S::COVER_COLOUR), share(S::COVER_DEEPER), turned, 0.0];
            cover.iter().flat_map(|v| v.to_le_bytes()).collect()
        } else {
            at.uniforms.clone()
        };
        Step {
            uniforms,
            rect: at.rect,
            ring: at.ring,
            cells: at.cells,
            swirl: g(S::SWIRL),
            fade: fade_of(vals),
            drag: g(S::DRAG),
            body: at.body,
        }
    }

    /// Gas `key`'s own colours where it carries none (linear; white until told), one to four, the first the
    /// main one, and the others as far as Colour variety goes: it glows in them, and the light it passes on
    /// takes them, the deeper in the more.
    pub fn tint(&mut self, key: &str, colours: &[[f32; 3]]) {
        if colours.is_empty() {
            return;
        }
        let had = self.tints.insert(key.to_owned(), colours.to_vec());
        if had.as_deref() != Some(colours) {
            self.changed(key);
        }
    }

    /// Tells gas `key` whether the solid in it is paused: with Freeze on pause it freezes while it is.
    pub fn pause(&mut self, key: &str, paused: bool) {
        let freeze = self.freezes.entry(key.to_owned()).or_default();
        if std::mem::replace(&mut freeze.paused, paused) != paused {
            self.changed(key);
        }
    }

    /// Hands gas `key` the next of the music's samples (one channel, -1..1, `rate` a second), all that
    /// have come since the last call: each note and hit in them may blow a jet (the group Jets from
    /// notes), and each setting may follow how loud they are. An app calls it while [`hears`] says so, or
    /// while it wants the beats itself ([`Gases::beats`]).
    pub fn hear(&mut self, key: &str, rate: f32, samples: &[f32]) {
        let taste = Taste::of(self.vals.get(key).unwrap_or(&gas_defaults()));
        let new = self.ears.get(key).is_none_or(|e| e.rate() != rate);
        if new {
            self.ears.insert(key.to_owned(), Ear::new(rate));
        }
        if let Some(ear) = self.ears.get_mut(key) {
            ear.hear(samples, &taste);
        }
    }

    /// Tells gas `key` how far up the device's volume is, 0..1, each frame or when it changes: with Device
    /// volume drives its jets grow with it. Never told, it is 0.
    pub fn volume(&mut self, key: &str, volume: f32) {
        let held = if volume.is_finite() { volume } else { 0.0 };
        self.volumes.insert(key.to_owned(), held.clamp(0.0, 1.0));
    }

    /// How hard the music gas `key` hears beats now, 0..1: all of it, its lows, mids and highs
    /// ([`follow::Source::ALL`]), for what an app moves itself.
    pub fn beats(&self, key: &str) -> Beats {
        self.ears.get(key).map_or([0.0; 4], Ear::beats)
    }

    /// Steps gas `key` up to time `t` (s), poured by its source `wgsl` and by the jets from its
    /// body's rim, where `at` says, as its settings say. With no source (""), `at`'s body is solid and the
    /// jets take the colours of the picture on it (Cover colour). A frame with no step due
    /// ([`Gases::rate`]) leaves it as it is.
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        wgsl: &str,
        at: &GasPlace,
        t: f64,
    ) -> Result<(), String> {
        if self.rates.get_mut(key).is_some_and(|r| !r.due(t)) {
            return Ok(());
        }
        let set = self.vals.get(key).cloned().unwrap_or_else(gas_defaults);
        if let Some(ear) = self.ears.get_mut(key) {
            ear.keep(t, &Taste::of(&set));
        }
        // What the music and the device's volume make of the settings now.
        let mut vals = follow::driven(&set, &self.beats(key));
        follow::by_device(&mut vals, self.volumes.get(key).copied().unwrap_or(0.0));
        let g = |s: S| vals[s as usize];
        let mut step = self.asked(key, wgsl, at, &vals);
        // (What the music moves is no touch: it is as set that a gas at rest is asked for.)
        let now = Touch::of(&self.asked(key, wgsl, at, &set));
        let touched = self.rests.get(key).is_none_or(|r| r.touched(&now));
        // The solid turns, and its jets go round it, in our time: in the gas's, faster by as much.
        let speed = speed_of(g(S::FLOW_SPEED));
        let mut e = effects_of(&vals, at.mm, at.colour || self.covered(key, wgsl, &vals));
        e.spin /= speed;
        let freeze = self.freezes.entry(key.to_owned()).or_default();
        let frozen = freeze.advance(&set, at.mm, t);
        // (The light is no part of the gas: its patches move in our time, and stand still while the solid
        // rests. A ring's grid is bent round its middle: it glows, but no lamp's light is worked out for it.)
        let body = at.body.filter(|_| at.ring.is_none());
        let (clock, drift) = self.lights.entry(key.to_owned()).or_default();
        let mut lights = drift.lights(
            &vals,
            clock.at(t, freeze.light()),
            (at.rect, body, at.mm),
            self.tints.get(key).map_or(&[[1.0; 3]], Vec::as_slice),
        );
        if let Some(l) = &mut lights {
            freeze.dim(&set, l);
        }
        // Frozen and left alone, no step would change it: none is taken, and its time stands still.
        let rests = freeze.rests(frozen, touched);
        if let Some(f) = &frozen {
            f.hold(&mut step, &mut e);
        }
        let speed = if rests { 0.0 } else { speed };
        let asked_at = t;
        let t = self.clocks.entry(key.to_owned()).or_default().at(t, speed);
        let _timing = Timing::of(Count::StepNs);
        let blowing = Control::of(&set, &vals);
        // (At rest nothing blows and the jets stand still too, where they are on the rim.)
        let rim = blowing.filter(|_| !rests).map(|mut c| {
            c.travel /= speed;
            if let Some(n) = &mut c.notes {
                n.sight = sight_of(at, set[S::NOTE_ROOM as usize]);
            }
            let jets = self.jets.entry(key.to_owned()).or_default();
            jets.advance(&c, t);
            let mut rim = jets.rim(&c, self.ears.get(key).map_or(&[], Ear::voices));
            // (Paused, no jet blows, from the first moment on; they come back as the gas thaws.)
            let blows = match frozen {
                _ if freeze.paused => 0.0,
                Some(f) => 1.0 - f.share,
                None => 1.0,
            };
            rim.iter_mut().flatten().for_each(|x| *x *= blows);
            rim
        });
        let source = if wgsl.is_empty() { COVER } else { wgsl };
        let before = self.fluid.taken();
        self.fluid.begin_step(device, queue);
        if !rests {
            let band = band_of(at.mm);
            self.fluid
                .rim(device, queue, key, rim.as_deref().map(|r| (r, band)));
            self.fluid
                .frame_with(device, queue, key, source, &step, &e, t)?;
        }
        // What goes on by itself: jets that blow, gas that shows and isn't frozen still, and light on its
        // way down or up. (No light shows without gas, and none drifts while the gas is frozen still.)
        let most = self.fluid.most_gas(key);
        let shows = most.is_none_or(|most| most > rest::SHOWS);
        let blows = rim.is_some() && !freeze.paused;
        let moves = blows || (shows && !rests) || freeze.turning();
        let rest = self.rests.entry(key.to_owned()).or_default();
        rest.stepped(now, asked_at, moves);
        self.fluid.light(device, queue, key, lights.as_ref());
        self.fluid.end_step(device, queue);
        work::add(Count::Steps, self.fluid.taken() - before);
        Ok(())
    }

    /// The grid shaders read for gas `key`, once it has stepped.
    pub fn read(&self, key: &str) -> Option<&wgpu::Texture> {
        self.fluid.read(key)
    }

    /// The colour gas `key` carries for shaders to read, when it carries one.
    pub fn colour(&self, key: &str) -> Option<&wgpu::Texture> {
        self.fluid.colour(key)
    }

    /// All the light gas `key` sends to the eye, its own glow and the lamp's round its solid, for the app
    /// to show (linear rgb, a texel a cell of [`Gases::read`]'s grid). Under the solid it goes on as it is
    /// at the edge, so the app's picture can be read smoothly up to it. None while both are off.
    pub fn light(&self, key: &str) -> Option<&wgpu::Texture> {
        self.fluid.lit(key)
    }

    /// The glare of that light (Bloom), for the app to add over everything, the solid too: a coarse
    /// picture of the same place. None while it is off.
    pub fn bloom(&self, key: &str) -> Option<&wgpu::Texture> {
        self.fluid.bloom(key)
    }

    /// Each gas's grid and steps so far.
    pub fn status(&self) -> String {
        self.fluid.status()
    }
}

/// What settings `v` ([`SETTINGS`]' order) make of the engine's fluid effects for a gas, on a
/// screen of `mm` millimetres a design unit (the effects are in design units); `colour`: it carries the colour its source pours.
pub fn effects_of(v: &[f32], mm: f32, colour: bool) -> Effects {
    let g = |s: S| v[s as usize];
    let mm = mm.max(1e-6);
    // mm² a second as design units² a second; mm a second (and a second²) as design units.
    let area = |x: f32| x / (mm * mm);
    let length = |x: f32| x / mm;
    let way = [g(S::RISE_X), g(S::RISE_Y)];
    Effects {
        share: g(S::SWIRL_ENERGY),
        wave: length(crate::host::settings::waves(g)),
        flow_index: g(S::FLOW),
        shear_time: crate::material::Layer::SHEAR_TIME,
        grip: g(S::GRIP),
        lift: length(g(S::RISE)),
        spread: area(g(S::INK_SPREAD).max(0.0)),
        spin: g(S::SPIN).to_radians(),
        viscosity: area(g(S::NU).max(0.0)),
        swirl_size: length(g(S::SWIRL_SIZE).max(0.0)),
        lift_way: (way.iter().all(|w| w.is_finite()) && way != [0.0, 0.0]).then_some(way),
        colour: colour.then(|| area(g(S::COLOUR_MIX).max(0.0))),
        cling: length(g(S::CLING)),
        // Prandtl's mixing length: a jet's eddies are 0.075 × its width.
        turbulence: length(g(S::TURBULENCE).max(0.0) * MIXING_LENGTH * MIXING_WIDTH_MM),
        backscatter: g(S::BACKSCATTER).max(0.0),
        halved: true,
        // What a layer has besides (a floor under it, its depth; shallows) stays off: a gas has
        // none.
        ..Default::default()
    }
}

/// Vinyl's record on the phone's second page, its radius, mm: what the jets are as strong as they were
/// round, before they had sizes of their own.
const RECORD_MM: f32 = 29.39;
/// How deep a band outside the rim the jets come out in, mm, and how hard one of Strength 1 (a place that
/// leaves 1) is pushed there, mm a second²: the same on the screen however big the solid is.
const BAND_MM: f32 = 0.035 * RECORD_MM;
const PUSH_MM: f32 = 40.0 * RECORD_MM;

/// Where a gas's jets come out and how hard, on a screen of `mm` millimetres a design unit.
fn band_of(mm: f32) -> Band {
    let mm = mm.max(1e-6);
    Band {
        deep: BAND_MM / mm,
        push: PUSH_MM / mm,
    }
}

/// How fast a gas's time runs at Flow speed `percent` (1: as ours).
fn speed_of(percent: f32) -> f32 {
    let s = &SETTINGS[S::FLOW_SPEED as usize];
    percent.clamp(s.min, s.max) / 100.0
}

/// How fast settings `v` thin a gas away, a share a second, from Pouring › Fade (seconds; 0 never).
pub fn fade_of(v: &[f32]) -> f32 {
    let f = v[S::INK_FADE as usize];
    if f > 0.0 {
        1.0 / f
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_a_gas_shows_does_something() {
        // Olex 2026-12-18: no do-nothing sliders. Each of USES moves the gas's effects, its fade
        // or (Swirl, Drag, Flow speed, the cover's colour) its step.
        let base = gas_defaults();
        for s in USES {
            let d = &SETTINGS[s as usize];
            let mut v = base.clone();
            v[s as usize] = if d.default == d.max {
                d.min
            } else {
                (d.default + d.max) / 2.0
            };
            let moved = effects_of(&v, 0.2, true) != effects_of(&base, 0.2, true)
                || fade_of(&v) != fade_of(&base)
                || matches!(
                    s,
                    S::SWIRL | S::DRAG | S::FLOW_SPEED | S::COVER_COLOUR | S::COVER_DEEPER
                );
            assert!(moved, "{}", d.name);
        }
    }

    #[test]
    fn a_gass_time_runs_at_its_flow_speed_and_never_jumps_when_that_changes() {
        let mut c = Clock::default();
        assert_eq!(
            c.at(70_000.5, 1.0),
            70_000.5,
            "at full speed it is ours, to the bit"
        );
        assert_eq!(c.at(70_001.5, 1.0), 70_001.5);
        assert!((c.at(70_003.5, 0.25) - 70_002.0).abs() < 1e-6);
        assert!(
            (c.at(70_004.5, 1.0) - 70_003.0).abs() < 1e-6,
            "on from where it was"
        );
    }

    #[test]
    fn every_look_names_all_a_gas_runs_on_and_nothing_else() {
        let file = Json::parse(include_str!("looks/vinyl.json")).expect("JSON");
        let named = |j: &Json| match j {
            Json::Obj(all) => all.iter().map(|(n, _)| n.clone()).collect(),
            _ => Vec::new(),
        };
        let every = named(file.get("every").expect("every"));
        // Left at the engine's own: nothing Vinyl moves.
        let own = [S::SWIRL_ENERGY, S::RISE, S::RISE_X, S::CLING];
        let follows = |s: &S| {
            settings::FOLLOWS
                .iter()
                .any(|f| f.source == *s || f.by == *s)
        };
        for s in all().filter(|s| !own.contains(s) && !follows(s)) {
            let name = SETTINGS[s as usize].name;
            assert!(every.iter().any(|n| n == name), "{name} is missing");
        }
        for l in file.get("looks").and_then(Json::arr).expect("looks") {
            for n in named(l.get("set").expect("set")).iter().chain(&every) {
                assert!(uses(n), "{n} is no gas setting");
            }
        }
        let looks = looks();
        assert_eq!(looks[0].name, "Random bursts");
        assert_eq!(looks[0].vals[S::JETS as usize], 16.0);
        assert_eq!(looks[1].vals[S::JETS as usize], 24.0);
        assert_eq!(looks[1].vals[S::JET_RANDOM_PLACE as usize], 0.0);
    }

    #[test]
    fn each_setting_stands_right_by_what_belongs_to_it() {
        // Olex 2027-01-01: "each parameter that can be randomized should go near parameter it relates to".
        let all: Vec<S> = all().collect();
        let at = |s: S| all.iter().position(|a| *a == s).expect("in the list");
        for (i, s) in all.iter().enumerate() {
            assert_eq!(at(*s), i, "{s:?} is there once");
        }
        for (s, (of, part)) in settings::parts() {
            assert!(at(s) > at(of) && at(s) - at(of) <= 3, "{s:?} by {of:?}");
            let (s, of) = (&SETTINGS[s as usize], &SETTINGS[of as usize]);
            assert_eq!(s.group, of.group, "{part:?} {}", s.name);
        }
    }

    /// The music's jets saved with sliders of their own blow as they did.
    #[test]
    fn what_was_saved_of_the_musics_jets_is_carried_over() {
        let carry = |saved: &[(&str, f32)]| {
            carried(|name| saved.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))
        };
        let of = |set: &[(S, f32)], s: S| set.iter().find(|(k, _)| *k == s).expect("set").1;
        assert!(carry(&[("jet_count", 16.0), ("jet_power", 80.0)]).is_empty());
        // Alone: the old look "Music".
        let set = carry(&[
            ("jet_count", 0.0),
            ("music_power", 300.0),
            ("music_gas", 150.0),
            ("music_lows", 170.0),
        ]);
        let music = &looks()[4];
        assert_eq!(music.name, "Music");
        for (s, v) in &set {
            let look = music.vals[*s as usize];
            assert!(
                (v - look).abs() <= 0.02 * look.abs() + 2.0,
                "{s:?} {v} {look}"
            );
        }
        // Beside others, whose sliders stay: a bass at 24 degrees was pushed by Strength alone.
        let set = carry(&[
            ("jet_count", 16.0),
            ("jet_width", 8.0),
            ("music_power", 100.0),
        ]);
        assert!(set
            .iter()
            .all(|(s, _)| *s != S::JET_POWER && *s != S::JET_WIDTH));
        let slower = 8.0 / (8.0 * of(&set, S::NOTE_LOWS_WIDTH) / 100.0);
        let push = 50.0 * of(&set, S::NOTE_LOWS) / 100.0 * slower;
        assert!((push - 100.0).abs() < 1.0, "{push}");
    }

    #[test]
    fn a_gas_takes_the_liquids_real_units_whatever_the_screen() {
        // Olex 2026-12-18: parity; the gas's settings in mm and seconds as the liquid's, not
        // Wall's own shares of its record's size.
        let mut v = gas_defaults();
        let mut set = |n: &str, x: f32| {
            let k = SETTINGS.iter().position(|s| s.name == n).expect(n);
            v[k] = x;
        };
        set("nu", 1.0);
        set("ink_spread", 2.0);
        set("ink_fade", 4.0);
        set("wave", 100.0);
        set("rise", 10.0);
        set("cling", 5.0);
        set("colour_mix", 3.0);
        set("swirl_size", 2.0);
        set("turbulence", 2.0);
        let e = effects_of(&v, 0.05, true);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3 * b.abs().max(1.0);
        assert!(near(e.viscosity, 400.0), "{}", e.viscosity);
        assert!(near(e.spread, 800.0));
        assert!(near(e.colour.unwrap(), 1200.0));
        assert!(near(e.wave, 2000.0) && near(e.lift, 200.0) && near(e.cling, 100.0));
        assert!(near(fade_of(&v), 0.25));
        assert!(near(e.swirl_size, 40.0), "swirls a size, not cells");
        // 2 × 0.075 × 2.2225 mm (14 px) = 6.67 design units.
        assert!(
            near(e.turbulence, 6.6675),
            "eddies a size: {}",
            e.turbulence
        );
        // Twice the design units a millimetre: twice as far, four times the area.
        assert!(near(effects_of(&v, 0.025, true).viscosity, 1600.0));
        v[S::COMPRESSIBLE as usize] = 0.0;
        assert_eq!(effects_of(&v, 0.05, true).wave, 0.0, "it can't be squeezed");
        v[S::INK_FADE as usize] = 0.0;
        assert_eq!(fade_of(&v), 0.0, "0 never fades");
        // A Performance level's Cell size: 1 px (0.159 mm) on a 0.0565 mm a unit screen.
        assert!(near(cell_of(1.0, 0.0565), 2.81));
    }
}
