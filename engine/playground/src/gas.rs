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

macro_rules! own {
    ($( $id:ident = $group:literal $name:literal $label:literal $def:expr, $lo:expr, $hi:expr, $step:expr, $about:literal; )*) => {
        /// The scene's own settings: the record and its gas's colour.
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
    SIZE = "Record" "record_size" "Record size" 374.0, 60.0, 1200.0, 1.0,
        "The record's diameter, px (374: Vinyl's on the phone's second page), up to four fifths of the page. The mouse wheel changes it too.";
    COVER = "Gas colour" "cover_colour" "Cover colour" 0.0, 0.0, 100.0, 1.0,
        "How much of the gas takes the label's colour over the jet it comes from, % (0 off).";
    HUE = "Gas colour" "gas_hue" "Hue" 25.0, 0.0, 360.0, 1.0,
        "The gas's colour, degrees round the colour wheel (Vinyl's comes from the song's cover).";
    VIVID = "Gas colour" "gas_vividness" "Vividness" 0.68, 0.0, 1.0, 0.01,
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

    /// Engine setting `s` as the record leaves it now: at rest it neither turns nor blows.
    fn now(&self, s: S) -> f32 {
        let of = match s {
            S::SPIN | S::JET_POWER | S::JET_GAS | S::JET_HAZE | S::RIM_LIGHT => self.live,
            S::GLOW_LIQUID => 0.5 + 0.5 * self.live,
            _ => 1.0,
        };
        self.vals[s as usize] * of
    }

    /// The gas's own colours, linear: Hue, and others either way of it round the colour wheel for Colour
    /// variety, as an app has them from a cover. They blend to Hue.
    fn tint(&self) -> [[f32; 3]; 4] {
        let linear = |c: f32| c.powf(2.2);
        let hue = self.get(G::HUE) / 360.0;
        let at = |turn: f32| {
            engine::host::hsv((hue + turn).rem_euclid(1.0), self.get(G::VIVID)).map(linear)
        };
        [0.0, 0.14, -0.14, 0.0].map(at)
    }

    /// The picture's block (web/gas.wgsl's `Show`), `dpr` device px a CSS px.
    pub fn show(&self, dpr: f32) -> [f32; 8] {
        let [cx, cy, d] = self.record();
        let (w, h) = self.size;
        [cx, cy, d, 0.0, w, h, dpr, self.angle]
    }

    /// Hands the gas the music's next samples, `rate` a second.
    pub fn hear(&self, gases: &mut Gases, rate: f32, samples: &[f32]) {
        gases.hear(KEY, rate, samples);
    }

    /// Tells the gas how far up the music's volume is, 0..1.
    pub fn volume(&self, gases: &mut Gases, volume: f32) {
        gases.volume(KEY, volume);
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
        gases.tint(KEY, &self.tint());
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

/// What the picture is drawn from: the gas's light and its glare, as the engine has them, and its grid.
pub struct Grids<'a> {
    pub gas: &'a wgpu::Texture,
    pub light: Option<&'a wgpu::Texture>,
    pub bloom: Option<&'a wgpu::Texture>,
}

pub fn grids(gases: &Gases) -> Option<Grids<'_>> {
    gases.read(KEY).map(|gas| Grids {
        gas,
        light: gases.light(KEY),
        bloom: gases.bloom(KEY),
    })
}
