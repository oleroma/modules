//! The gas scene: the engine's gas as Wall's Vinyl runs it (`engine::host::gas`), Vinyl's jets
//! or the lab's own (`crate::jets`) bursting from the rim of a record into the page's still air. The pointer drags the record
//! through the air, or stirs the air beside it.

use crate::jets::{Control, Jets, Random, Rim, SAMPLES};
use crate::looks::Look;
use engine::host::gas::{cell_of, GasPlace, Gases};
use engine::host::perf::{budget, Budget, Level};
use engine::host::settings::{Setting, SETTINGS};

/// The gas's source: the label's colours and Vinyl's jets.
const JETS: &str = concat!(
    include_str!("../web/label.wgsl"),
    include_str!("../web/jets.wgsl")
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
/// What a full beat adds to the jets' strength and to their gas.
const BEAT_PUSH: f32 = 1.1;
const BEAT_GAS: f32 = 0.8;

macro_rules! own {
    ($( $id:ident = $group:literal $name:literal $label:literal $def:expr, $lo:expr, $hi:expr, $step:expr, $about:literal; )*) => {
        /// The scene's own settings: what pours the gas (Vinyl's Jets), the record and its light.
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
    SYSTEM = "Jets" "jet_system" "Jets" 0.0, 0.0, 1.0, 1.0,
        "Whose jets: Vinyl's, one noise round the rim, or the lab's, where each jet is one of its own and nothing hangs on anything else.";

    BURSTS = "Vinyl's jets" "jets" "Jets round the rim" 90.0, 3.0, 120.0, 1.0,
        "How many jets burst from the record's rim.";
    PUSH = "Vinyl's jets" "jet_strength" "Jet strength" 50.0, 0.0, 100.0, 1.0,
        "How hard they shoot out, %.";
    THICK = "Vinyl's jets" "jet_thickness" "Jet thickness" 50.0, 0.0, 300.0, 1.0,
        "How wide each jet is, %: 0 thin needles, 100 broad plumes that nearly touch.";
    FLICKER = "Vinyl's jets" "jet_flicker" "Jet flicker" 100.0, 0.0, 300.0, 5.0,
        "How fast the jets flare and die, %.";
    WOBBLE = "Vinyl's jets" "jet_wobble" "Jet wobble" 40.0, 0.0, 100.0, 1.0,
        "How much they sway sideways, %.";
    AMOUNT = "Vinyl's jets" "gas_amount" "Gas amount" 50.0, 0.0, 100.0, 1.0,
        "How much gas they carry, %.";
    BEAT = "Vinyl's jets" "beat" "Music beat" 0.0, 0.0, 100.0, 1.0,
        "How hard a beat, twice a second, pumps the jets, %: a stand-in for the music Vinyl follows.";

    COUNT = "Jets" "jet_count" "Jets at once" 24.0, 1.0, 120.0, 1.0,
        "How many jets blow at the same time.";
    POWER = "Jets" "jet_power" "Strength" 50.0, 0.0, 200.0, 1.0,
        "How hard each jet pushes the gas out, %.";
    GAS = "Jets" "jet_gas" "Gas" 50.0, 0.0, 200.0, 1.0,
        "How much gas each jet carries, %. How hard it blows stays as it is.";
    WIDTH = "Jets" "jet_width" "Width" 7.0, 2.0, 60.0, 0.5,
        "How much of the rim each jet takes, degrees (the whole rim is 360).";
    STRANDS = "Jets" "jet_strands" "Strands" 1.0, 1.0, 6.0, 1.0,
        "How many strands each jet comes out in, side by side within its width. A strand is never thinner than 1.5 degrees.";
    HAZE = "Jets" "jet_haze" "Gas between the jets" 5.0, 0.0, 50.0, 1.0,
        "Gas that seeps from the whole rim without being blown, %.";

    LIFE = "Jet life" "jet_life" "Life" 2.0, 0.2, 20.0, 0.1,
        "How long a jet blows before it dies and the next one starts, seconds. At the last stop the jets never die.";
    RISE = "Jet life" "jet_rise" "Swell" 30.0, 0.0, 50.0, 1.0,
        "How much of its life a jet takes to reach full strength, %: 0 bursts out at once.";
    FALL = "Jet life" "jet_fall" "Die away" 50.0, 0.0, 50.0, 1.0,
        "How much of its life a jet takes to fade out at the end, %: 0 stops at once.";

    WAVES = "Jet place and order" "jet_waves" "Firing waves" 0.0, -8.0, 8.0, 1.0,
        "The order jets start in. 0: all together. 1: one after another, once round the rim clockwise in one life. 3: at three places at a time. Below 0: anticlockwise.";
    TRAVEL = "Jet place and order" "jet_travel" "Travel" 0.0, -60.0, 60.0, 1.0,
        "How fast the jets move along the rim while they blow, turns a minute (below 0: anticlockwise). At the record's own speed they turn with it.";

    LEAN = "Jet direction" "jet_lean" "Lean" 0.0, -80.0, 80.0, 1.0,
        "Which way the jets point, degrees from straight out (above 0: clockwise).";
    SWAY = "Jet direction" "jet_sway" "Sway" 15.0, 0.0, 80.0, 1.0,
        "How far each jet swings to each side, degrees.";
    SWAY_TIME = "Jet direction" "jet_sway_time" "Sway time" 2.0, 0.2, 20.0, 0.1,
        "How long one swing there and back takes, seconds.";
    BEHIND = "Jet direction" "jet_sway_offset" "Sway offset" 0.0, 0.0, 180.0, 1.0,
        "How far each jet's swing is behind its neighbour's, degrees of a swing: 0 all swing together, 180 neighbours swing opposite ways. Rounded so that it closes round the rim.";

    R_PLACE = "Jet randomness" "random_place" "Random place" 0.0, 0.0, 100.0, 1.0,
        "Where a new jet starts, %: 0 evenly spaced, 100 anywhere on the rim.";
    R_START = "Jet randomness" "random_start" "Random start" 0.0, 0.0, 100.0, 1.0,
        "When a new jet starts, %: 0 in the order Firing waves sets, 100 at any moment.";
    R_LIFE = "Jet randomness" "random_life" "Random life" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets' lives are in length, %: at 100 from a tenth to nearly twice Life.";
    R_POWER = "Jet randomness" "random_power" "Random strength" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in strength, %: at 100 from none to twice Strength.";
    R_GAS = "Jet randomness" "random_gas" "Random gas" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in how much gas they carry, %: at 100 from none to twice Gas.";
    R_WIDTH = "Jet randomness" "random_width" "Random width" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in width, %: at 100 from a tenth to nearly twice Width.";
    R_LEAN = "Jet randomness" "random_lean" "Random lean" 0.0, 0.0, 80.0, 1.0,
        "How far a jet may point to either side of Lean, degrees.";
    R_SWAY = "Jet randomness" "random_sway" "Random sway" 0.0, 0.0, 100.0, 1.0,
        "How far out of step the jets swing, %: 0 as Sway offset sets, 100 each on its own.";
    SEED = "Jet randomness" "random_seed" "Dice" 1.0, 1.0, 99.0, 1.0,
        "Another number throws the dice again: other places and strengths, just as random.";

    BEAT_POWER = "Jet beat" "beat_power" "Beat on strength" 0.0, 0.0, 200.0, 1.0,
        "How much harder the jets blow on a beat, twice a second, %: a stand-in for the music.";
    BEAT_FILL = "Jet beat" "beat_gas" "Beat on gas" 0.0, 0.0, 200.0, 1.0,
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

/// The choices of an own setting that is one, and what an own setting's last stop is called.
pub fn options(name: &str) -> Option<[&'static str; 2]> {
    (name == OWN[G::SYSTEM as usize].name).then_some(["Vinyl's", "Lab's"])
}
pub fn last(name: &str) -> Option<&'static str> {
    (name == OWN[G::LIFE as usize].name).then_some("For ever")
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
    jets: Jets,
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
            jets: Jets::default(),
        }
    }
}

impl GasScene {
    fn get(&self, g: G) -> f32 {
        self.own[g as usize]
    }

    /// Whether the lab's jets blow, not Vinyl's.
    fn labs(&self) -> bool {
        self.get(G::SYSTEM) >= 0.5
    }

    /// Whether own setting `i` belongs to the jets that blow now, or to neither.
    pub fn shown(&self, i: usize) -> bool {
        match OWN[i].group {
            "Vinyl's jets" => !self.labs(),
            g if g.starts_with("Jet") => self.labs() || i == G::SYSTEM as usize,
            _ => true,
        }
    }

    /// Whether own setting `i` does anything as the others are now.
    pub fn acts(&self, i: usize) -> bool {
        let is = |list: &[G]| list.iter().any(|&g| g as usize == i);
        let dying = [G::RISE, G::FALL, G::WAVES, G::R_START, G::R_LIFE];
        let swinging = [G::SWAY_TIME, G::BEHIND, G::R_SWAY];
        !(is(&dying) && self.life().is_none() || is(&swinging) && self.get(G::SWAY) == 0.0)
    }

    /// How long a jet lives, s; none: for ever.
    fn life(&self) -> Option<f32> {
        let life = self.get(G::LIFE);
        (life < OWN[G::LIFE as usize].max).then_some(life)
    }

    /// The lab's jets as the settings have them.
    fn control(&self, beat: f32) -> Control {
        let share = |g| self.get(g) / 100.0;
        Control {
            count: self.get(G::COUNT) as usize,
            // (50 % is Vinyl's 50 %.)
            strength: 2.0 * share(G::POWER) * (1.0 + share(G::BEAT_POWER) * beat),
            gas: 2.0 * share(G::GAS) * (1.0 + share(G::BEAT_FILL) * beat),
            width: self.get(G::WIDTH),
            strands: self.get(G::STRANDS),
            haze: share(G::HAZE),
            life: self.life(),
            rise: share(G::RISE),
            fall: share(G::FALL),
            waves: self.get(G::WAVES),
            travel: self.get(G::TRAVEL) / 60.0,
            lean: self.get(G::LEAN),
            sway: self.get(G::SWAY),
            sway_time: self.get(G::SWAY_TIME),
            sway_behind: self.get(G::BEHIND),
            random: Random {
                place: share(G::R_PLACE),
                start: share(G::R_START),
                life: share(G::R_LIFE),
                strength: share(G::R_POWER),
                gas: share(G::R_GAS),
                width: share(G::R_WIDTH),
                lean: self.get(G::R_LEAN),
                sway: share(G::R_SWAY),
            },
            seed: self.get(G::SEED) as u32,
        }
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

    /// The jets' block (web/jets.wgsl's `LabGas`).
    fn uniforms(&self) -> Vec<u8> {
        let [cx, cy, d] = self.record();
        let beat = self.beat() * self.get(G::BEAT) / 100.0;
        let amount = (1.0 + (self.get(G::AMOUNT) - 50.0) / 40.0).max(0.1);
        let hand = self.hand.unwrap_or_default();
        #[rustfmt::skip]
        let block = [
            cx, cy, d, self.live,
            amount + BEAT_GAS * beat, self.get(G::PUSH) / 50.0 + BEAT_PUSH * beat,
            self.get(G::BURSTS), self.get(G::FLICKER) / 100.0,
            self.get(G::WOBBLE) / 100.0, self.t as f32,
            self.get(G::THICK) / 100.0, f32::from(u8::from(self.labs())),
            hand.x, hand.y, hand.vx, hand.vy,
            self.get(G::COVER) / 100.0, self.angle, 0.0, 0.0,
        ];
        let mut bytes: Vec<u8> = block.iter().flat_map(|v| v.to_le_bytes()).collect();
        let rim = if self.labs() {
            self.jets.rim(&self.control(self.beat()))
        } else {
            vec![Rim::default(); SAMPLES]
        };
        for r in rim {
            for v in [r.gas, r.out, r.along, 0.0] {
                bytes.extend(half::f16::from_f32(v).to_le_bytes());
            }
        }
        bytes
    }

    /// The picture's block (web/gas.wgsl's `Show`), `dpr` device px a CSS px.
    pub fn show(&self, dpr: f32) -> [f32; 12] {
        let [cx, cy, d] = self.record();
        let linear = |c: f32| c.powf(2.2);
        let [r, g, b] = engine::host::hsv(self.get(G::HUE) / 360.0, self.get(G::VIVID)).map(linear);
        let (w, h) = self.size;
        let light = self.get(G::LIGHT) / 100.0;
        [cx, cy, d, light, w, h, dpr, self.angle, r, g, b, self.live]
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
        self.jets.advance(&self.control(0.0), dt);
        let to = if self.playing { 1.0 } else { 0.0 };
        self.live += (to - self.live) * (1.0 - (-dt / WIND).exp());
        let spin = engine::host::settings::S::SPIN as usize;
        let turning = self.vals[spin] * self.live;
        self.angle = (self.angle + turning.to_radians() * dt) % std::f32::consts::TAU;
        for s in engine::host::gas::USES {
            let v = if s as usize == spin {
                turning
            } else {
                self.vals[s as usize]
            };
            gases.set(KEY, SETTINGS[s as usize].name, v);
        }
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
        gases.step(device, queue, KEY, JETS, &place, self.t)
    }
}

/// The gas's grid (density, flow, spin) and, when it carries any, its colour.
pub fn grids(gases: &Gases) -> Option<(&wgpu::Texture, Option<&wgpu::Texture>)> {
    gases.read(KEY).map(|gas| (gas, gases.colour(KEY)))
}
