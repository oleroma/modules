//! The gas scene: the engine's gas as Wall's Vinyl runs it (`engine::host::gas`), its jets bursting
//! from the rim of a record into the page's still air. The pointer drags the record through the air,
//! or stirs the air beside it.

use crate::looks::Look;
use engine::host::gas::{self, cell_of, GasPlace, Gases};
use engine::host::perf::{budget, Budget, Level};
use engine::host::settings::{Setting, S, SETTINGS};

/// The gas's source: the record, the pointer and the label's colours.
const SOURCE: &str = concat!(
    include_str!("../web/label.wgsl"),
    include_str!("../web/source.wgsl")
);
/// The gas's name to the engine (one gas).
const KEY: &str = "Vinyl's jets";
/// A CSS px in millimetres: the page's design units.
const MM: f32 = engine::material::MM_PER_DIP;
/// The most of the page's smaller side the record takes.
const RECORD_MOST: f32 = 0.8;
/// How long the record takes to come up to speed or run down, s.
const WIND: f32 = 0.6;
/// The beat Music beat plays: how often, a second, and how fast each dies away.
const BEATS: f64 = 2.0;
const BEAT_FADE: f64 = 5.0;

macro_rules! own {
    ($( $id:ident = $group:literal $name:literal $label:literal $def:expr, $lo:expr, $hi:expr, $step:expr, $about:literal; )*) => {
        /// The scene's own settings: the music, the record and its light.
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy)]
        pub enum G { $($id),* }
        /// Each of [`G`]'s sliders, in its order.
        pub static OWN: &[Setting] = &[
            $( Setting { group: $group, name: $name, label: $label, default: $def, min: $lo, max: $hi, step: $step, about: $about } ),*
        ];
    };
}

own! {
    BEAT_POWER = "Music beat" "beat_power" "Beat on strength" 0.0, 0.0, 200.0, 1.0,
        "How much harder the jets blow on a beat, twice a second, %: a stand-in for the music.";
    BEAT_FILL = "Music beat" "beat_gas" "Beat on gas" 0.0, 0.0, 200.0, 1.0,
        "How much more gas the jets carry on a beat, %.";

    SIZE = "Record" "record_size" "Record size" 374.0, 60.0, 1200.0, 1.0,
        "The record's diameter, px (374: Vinyl's on the phone's second page), up to four fifths of the page. The mouse wheel changes it too.";
    COVER = "Light" "cover_colour" "Cover colour" 0.0, 0.0, 100.0, 1.0,
        "How much of the gas takes the label's colour over the jet it comes from, % (0 off).";
    LIGHT = "Light" "gas_brightness" "Brightness" 70.0, 0.0, 100.0, 1.0,
        "How bright the gas glows, %.";
    HUE = "Light" "gas_hue" "Hue" 25.0, 0.0, 360.0, 1.0,
        "The gas's colour, degrees round the colour wheel (Vinyl's comes from the song's cover).";
    VIVID = "Light" "gas_vividness" "Vividness" 0.68, 0.0, 1.0, 0.01,
        "How vivid that colour is: 0 white, 1 the pure hue.";
}

/// A pointer stirring the air: where it is (CSS px) and how fast it moves (px a second).
#[derive(Clone, Copy, Default)]
pub struct Hand {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

pub struct GasScene {
    /// The engine's settings, in [`SETTINGS`]' order.
    pub vals: Vec<f32>,
    /// The scene's own, in [`OWN`]'s order.
    pub own: Vec<f32>,
    /// The page, CSS px.
    pub size: (f32, f32),
    /// Whether the record plays: at rest its jets die down and it stops.
    pub playing: bool,
    pub hand: Option<Hand>,
    /// How far the record is from the page's middle, CSS px.
    offset: (f32, f32),
    live: f32,
    angle: f32,
    t: f64,
}

impl Default for GasScene {
    fn default() -> Self {
        GasScene {
            vals: Look::Vinyl.values(),
            own: OWN.iter().map(|s| s.default).collect(),
            size: (400.0, 400.0),
            playing: true,
            hand: None,
            offset: (0.0, 0.0),
            live: 1.0,
            angle: 0.0,
            t: 0.0,
        }
    }
}

impl GasScene {
    fn get(&self, g: G) -> f32 {
        self.own[g as usize]
    }

    /// How hard the beat is on now, 0..1.
    fn beat(&self) -> f32 {
        (-(self.t * BEATS).fract() * BEAT_FADE).exp() as f32
    }

    /// Sets setting `name`, the scene's own or the engine's, held in its range; false when there
    /// is none of that name.
    pub fn set(&mut self, name: &str, v: f32) -> bool {
        let of = |list: &[Setting]| list.iter().position(|s| s.name == name);
        if let Some(k) = of(OWN) {
            self.own[k] = v.clamp(OWN[k].min, OWN[k].max);
        } else if let Some(k) = of(SETTINGS) {
            self.vals[k] = v.clamp(SETTINGS[k].min, SETTINGS[k].max);
        } else {
            return false;
        }
        true
    }

    /// What the level the gas runs at may spend, on a screen in its normal power mode.
    pub fn budget(&self) -> Budget {
        let level = Level::of(&self.vals, engine::governor::Mode::Normal);
        budget(&self.vals, level)
    }

    /// The record's middle and diameter, CSS px.
    pub fn record(&self) -> [f32; 3] {
        let (w, h) = self.size;
        let d = self.get(G::SIZE).min(RECORD_MOST * w.min(h));
        [w / 2.0 + self.offset.0, h / 2.0 + self.offset.1, d]
    }

    /// Whether (x, y), CSS px, is on the record.
    pub fn on_record(&self, x: f32, y: f32) -> bool {
        let [cx, cy, d] = self.record();
        (x - cx).hypot(y - cy) < d / 2.0
    }

    /// The pointer moves the record by (dx, dy), CSS px, its middle kept on the page.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        let (w, h) = (self.size.0 / 2.0, self.size.1 / 2.0);
        self.offset.0 = (self.offset.0 + dx).clamp(-w, w);
        self.offset.1 = (self.offset.1 + dy).clamp(-h, h);
    }

    /// The air still and clear and the record in the middle, the settings kept.
    pub fn reset(&mut self) {
        *self = GasScene {
            vals: std::mem::take(&mut self.vals),
            own: std::mem::take(&mut self.own),
            size: self.size,
            ..GasScene::default()
        };
    }

    /// The source's block (web/source.wgsl's `LabGas`).
    fn uniforms(&self) -> Vec<u8> {
        let [cx, cy, d] = self.record();
        let hand = self.hand.unwrap_or_default();
        #[rustfmt::skip]
        let block = [
            cx, cy, d, 0.0,
            hand.x, hand.y, hand.vx, hand.vy,
            self.get(G::COVER) / 100.0, self.angle, 0.0, 0.0,
        ];
        block.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// Engine setting `s` as the record and the music leave it now: at rest it neither turns nor
    /// blows, and a beat makes the jets harder and thicker.
    fn now(&self, s: S) -> f32 {
        let beat = |g| 1.0 + self.get(g) / 100.0 * self.beat();
        let of = match s {
            S::SPIN | S::JET_HAZE | S::BACK_LIGHT => self.live,
            S::MUSIC_POWER => self.live,
            S::JET_POWER => self.live * beat(G::BEAT_POWER),
            S::JET_GAS => self.live * beat(G::BEAT_FILL),
            _ => 1.0,
        };
        self.vals[s as usize] * of
    }

    /// The gas's own colour, linear.
    fn tint(&self) -> [f32; 3] {
        let linear = |c: f32| c.powf(2.2);
        engine::host::hsv(self.get(G::HUE) / 360.0, self.get(G::VIVID)).map(linear)
    }

    /// The picture's block (web/gas.wgsl's `Show`), `dpr` device px a CSS px.
    pub fn show(&self, dpr: f32) -> [f32; 12] {
        let [cx, cy, d] = self.record();
        let [r, g, b] = self.tint();
        let (w, h) = self.size;
        let light = self.get(G::LIGHT) / 100.0;
        [cx, cy, d, light, w, h, dpr, self.angle, r, g, b, self.live]
    }

    /// Hands the gas the music's next samples, `rate` a second.
    pub fn hear(&self, gases: &mut Gases, rate: f32, samples: &[f32]) {
        gases.hear(KEY, rate, samples);
    }

    /// Moves on by `dt` seconds on `gases`.
    pub fn advance(
        &mut self,
        gases: &mut Gases,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        dt: f32,
    ) -> Result<(), String> {
        self.t += f64::from(dt);
        let to = if self.playing { 1.0 } else { 0.0 };
        self.live += (to - self.live) * (1.0 - (-dt / WIND).exp());
        self.angle = (self.angle + self.now(S::SPIN).to_radians() * dt) % std::f32::consts::TAU;
        for s in gas::all() {
            gases.set(KEY, SETTINGS[s as usize].name, self.now(s));
        }
        gases.tint(KEY, self.tint());
        gases.pause(KEY, !self.playing);
        let [cx, cy, d] = self.record();
        let (w, h) = self.size;
        let spend = self.budget();
        let place = GasPlace {
            uniforms: self.uniforms(),
            rect: [0.0, 0.0, w, h],
            ring: None,
            cells: engine::gpu::cells_across(
                w,
                h,
                cell_of(spend.detail, MM),
                spend.most_cells as f32,
            ),
            body: Some([cx, cy, d / 2.0]),
            mm: MM,
            colour: self.get(G::COVER) > 0.0,
        };
        gases.step(device, queue, KEY, SOURCE, &place, self.t)
    }
}

/// What the picture is drawn from: the gas's grid (density, flow, spin), its colour when it carries
/// any, and the light it scatters while the lamp behind the record is on.
pub struct Grids<'a> {
    pub gas: &'a wgpu::Texture,
    pub colour: Option<&'a wgpu::Texture>,
    pub light: Option<&'a wgpu::Texture>,
}

pub fn grids(gases: &Gases) -> Option<Grids<'_>> {
    gases.read(KEY).map(|gas| Grids {
        gas,
        colour: gases.colour(KEY),
        light: gases.light(KEY),
    })
}
