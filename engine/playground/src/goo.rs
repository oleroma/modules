//! The liquid shape: the engine's liquid (`engine::fluid`, swipely's goo dot's) and its surface
//! slosh, in a circle, rounded square or pill that the mouse drags about as Oryx's window is
//! dragged (and that springs back when let go), with a stream of ink the right button pours; and
//! what the shader needs to draw it: the look's uniforms and the four maps. Turning settings into
//! the engine's inputs and the look's uniforms follows oryx-win's `liquid.rs` and `gel_shader.rs`
//! (swipely's `GooPass`).

use crate::settings::{S, SETTINGS};
use engine::fluid::{Domain, Floor, FluidCore, FluidInput, FluidLook, FluidOutput};
use engine::frame::{glow, lamp::Lamp};
use engine::material::LiquidPhysics;
use engine::slosh::{Grid, Slosh};
use std::sync::Arc;

/// How solid the water's own dye is (oryx-win's `BODY_ALPHA`); its colour is Liquid hue and
/// Liquid saturation (oryx-win's `BODY_DYE` by default).
const BODY_ALPHA: f32 = 0.46;
/// Settings the slider audit (tests/audit.rs) found doing what another does, or nothing seen,
/// held at Olex's values: Edge focus (as Skin glow), Flow glow and See-through where thin (as
/// Liquid glow), Soft swirls, the skin's Gloss and the sparkles' Gloss.
const EDGE_FOCUS: f32 = 3.37;
const FLOW_GLOW: f32 = 3.0;
const SEE_THROUGH: f32 = 1.0;
const EDGE_SOFT: f32 = 1.0;
const GLOSS: f32 = 0.0;
const FLAKE_GLOSS: f32 = 0.72;
/// The Emission colour: the skin's glow and the sparkles' own light.
const EMISSION: f32 = 0x9d as f32 / 255.0;
/// The gel body's squash (oryx-win's `Body` default): how the surface slosh feels it.
const SQUASH: f32 = 0.32;
/// What a map holds where the engine drew none: no flow, a flat surface.
const STILL: u32 = 0xFF80_8000;
/// The most steps it catches up at once (a longer gap jumps).
const MOST_STEPS: usize = 4;
/// "Shake": the dot thrown sideways, as a tab switch throws oryx's liquid, radii a second squared.
const KICK: f32 = 600.0;
const LAND: f32 = 0.6;
/// How fast the liquid's felt place follows where the shape is shown, a second (oryx-win's `FEEL`):
/// the liquid feels the smooth motion of the shape, not each jump of the mouse.
const FEEL: f32 = 30.0;
/// The stream's own push out of its nozzle, ripples a second at Stream strength 1, and how fast its
/// way wanders, radians a second.
/// A typed character pushes the liquid at the caret this fast, ripples a second, for this long
/// (seconds, whatever the Rate): a short jet that rolls up into a pair of swirls. At most two
/// characters' pushes wait, so it never runs on after the typing stops (Oryx's).
const TYPE_PUSH: f32 = 60.0;
const TYPE_TIME: f32 = 1.0 / 30.0;
/// How hard a burst (Oryx opening) stirs the liquid: random swirls all through it (a hard jolt is 1).
const OPEN_BURST: f32 = 0.6;
/// How much drift Kept stirred adds at 1 (Oryx while an answer is written).
const STIR_DRIFT: f32 = 2.0;
const JET: f32 = 25.0;
const WANDER: f32 = 6.0;
/// The golden angle round the colour wheel, turns: each new colour unlike the last.
const GOLDEN: f32 = 0.381_966;
/// The page's background (sRGB).
pub const BACK: [f32; 3] = [0.035, 0.035, 0.045];

/// One map as the shader takes it: `w` by `h` texels, RGBA bytes.
#[derive(Clone, Default)]
pub struct Map {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Map {
    fn fill(&mut self, w: u32, h: u32, argb: Option<&[i32]>, none: u32, premultiply: bool) {
        self.w = w.max(1);
        self.h = h.max(1);
        let n = (self.w * self.h) as usize;
        self.rgba.clear();
        self.rgba.reserve(n * 4);
        for k in 0..n {
            let mut c = argb.and_then(|m| m.get(k)).map_or(none, |&c| c as u32);
            if premultiply {
                c = premultiplied(c);
            }
            self.rgba.extend_from_slice(&[
                (c >> 16) as u8,
                (c >> 8) as u8,
                c as u8,
                (c >> 24) as u8,
            ]);
        }
    }
}

/// An argb colour premultiplied by its alpha, as Android's bitmaps hold it (Skia's rounding), so
/// the dye map is read as swipely's shader reads it.
fn premultiplied(c: u32) -> u32 {
    let a = c >> 24;
    let mul = |v: u32| {
        let x = v * a + 128;
        (x + (x >> 8)) >> 8
    };
    (a << 24) | (mul((c >> 16) & 0xFF) << 16) | (mul((c >> 8) & 0xFF) << 8) | mul(c & 0xFF)
}

/// An sRGB colour as the engine's argb, `alpha` 0..1.
fn argb(colour: [f32; 3], alpha: f32) -> i32 {
    let c = |x: f32| ((x.clamp(0.0, 1.0) * 255.0).round() as u32) & 0xFF;
    ((c(alpha) << 24) | (c(colour[0]) << 16) | (c(colour[1]) << 8) | c(colour[2])) as i32
}

/// A bright colour of hue `h` (0..1) and saturation `s` (0..1), as HSV with value 1.
fn hsv(h: f32, s: f32) -> [f32; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        1.0 - s.clamp(0.0, 1.0) * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

/// A colour of hue `h` (0..1), full and bright, as swipely's `InkColor.adjust` makes it at
/// Ink saturation `sat`.
fn ink_of(h: f32, sat: f32) -> i32 {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        1.0 - (k.min(4.0 - k).clamp(0.0, 1.0))
    };
    let (r, g, b) = (f(5.0), f(3.0), f(1.0));
    let grey = 0.299 * r + 0.587 * g + 0.114 * b;
    let s = sat.clamp(0.0, 2.0);
    let t = |c: f32| grey + (c - grey) * s;
    argb([t(r), t(g), t(b)], 1.0)
}

/// The right button's stream: where it is on the page (CSS px) and how fast it moves (px a second).
#[derive(Clone, Copy, Default)]
pub struct Stream {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// The shape, CSS px: its middle in the engine's frame (the page's middle; it's drawn moved by the
/// offset), half its width and height, and its corners' radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub cx: f32,
    pub cy: f32,
    pub hx: f32,
    pub hy: f32,
    pub rc: f32,
}

impl Shape {
    /// Half its smaller side: how far its middle is from its nearest edge.
    pub fn half(&self) -> f32 {
        self.hx.min(self.hy)
    }

    /// Its area, px².
    pub fn area(&self) -> f32 {
        4.0 * self.hx * self.hy - (4.0 - std::f32::consts::PI) * self.rc * self.rc
    }
}

pub struct Goo {
    core: FluidCore,
    input: FluidInput,
    out: FluidOutput,
    slosh: Slosh,
    grid: Grid,
    pub vals: Vec<f32>,
    /// The page, CSS px, and device pixels a CSS px.
    pub size: (f32, f32),
    pub dpr: f32,
    /// The right button's stream, while it's held.
    pub stream: Option<Stream>,
    /// How far the shape is from its place (CSS px), how fast it springs back, and whether the
    /// mouse holds it.
    pub offset: (f32, f32),
    off_v: (f32, f32),
    pub held: bool,
    /// Typed characters' pushes still to give: where (CSS px on the page), and whether added.
    pushes: Vec<((f32, f32), bool)>,
    /// A burst of swirls still to give.
    burst: bool,
    /// The liquid's felt motion (oryx-win's): how far the shape moved that the liquid hasn't felt
    /// yet, and its felt velocity, px and px a second.
    moved: (f32, f32),
    vel: (f32, f32),
    /// The stream's way (radians) and the dice that wander it.
    jet: f32,
    dice: u32,
    left: f32,
    switches: i64,
    kicks: Vec<(f32, f32)>,
    hue: f32,
    /// The shape as the engine has it, and its size in ripples (half width, half height, corner)
    /// it was made for.
    domain: Option<([f32; 3], Arc<Domain>)>,
    pub steps: u64,
    /// The maps: flow, dye, surface, sparkles, and the text (its cover, 0..255 in every channel,
    /// device px, centred on the shape; 1 by 1 and empty with no text).
    pub maps: [Map; 5],
    /// Whether there's any text, and the floor the engine raises under it, with the ripple and
    /// device px it was made for.
    text: bool,
    floor: Option<((f32, f32), Arc<Floor>)>,
}

impl Default for Goo {
    fn default() -> Self {
        let mut g = Goo {
            core: FluidCore::new(),
            input: FluidInput {
                fresh: true,
                ..FluidInput::default()
            },
            out: FluidOutput::default(),
            slosh: Slosh::new(11),
            grid: Grid::default(),
            vals: SETTINGS.iter().map(|s| s.default).collect(),
            size: (400.0, 400.0),
            dpr: 1.0,
            stream: None,
            offset: (0.0, 0.0),
            off_v: (0.0, 0.0),
            held: false,
            pushes: Vec::new(),
            burst: false,
            moved: (0.0, 0.0),
            vel: (0.0, 0.0),
            jet: 0.0,
            dice: 0x9e37_79b9,
            left: 0.0,
            switches: 0,
            kicks: Vec::new(),
            hue: 0.12,
            domain: None,
            steps: 0,
            maps: Default::default(),
            text: false,
            floor: None,
        };
        g.maps[4].fill(1, 1, None, 0, false);
        g.make_maps();
        g
    }
}

impl Goo {
    pub fn get(&self, s: S) -> f32 {
        self.vals[s as usize]
    }

    /// A character typed (`added`) or taken away at `at` (the caret, CSS px on the page): it
    /// pushes the liquid there, out and up as the text goes, back in as it's taken away (Oryx's).
    pub fn typed(&mut self, at: (f32, f32), added: bool) {
        let steps = ((TYPE_TIME * self.get(S::RATE).clamp(15.0, 480.0)).round() as usize).max(1);
        let most = 2 * steps;
        if self.pushes.len() + steps > most {
            self.pushes
                .drain(..(self.pushes.len() + steps - most).min(self.pushes.len()));
        }
        self.pushes.extend(std::iter::repeat_n((at, added), steps));
    }

    /// One burst of random swirls all through the liquid (Oryx's launcher opening).
    pub fn burst(&mut self) {
        self.burst = true;
    }

    /// The liquid anew, settings and text kept.
    pub fn reset(&mut self) {
        let vals = std::mem::take(&mut self.vals);
        let (size, dpr, text) = (self.size, self.dpr, self.text);
        let mask = std::mem::take(&mut self.maps[4]);
        *self = Goo {
            vals,
            size,
            dpr,
            text,
            ..Goo::default()
        };
        self.maps[4] = mask;
    }

    /// The text in the shape, as the page draws it: `w` × `h` device px of cover (0..255), centred
    /// on the shape. The water over it is held shallow (Shallows), and the look thins it there to
    /// the pixel.
    pub fn set_text(&mut self, w: u32, h: u32, cover: &[u8]) {
        let n = (w * h) as usize;
        self.text = cover.len() >= n && cover[..n].iter().any(|&c| c > 0);
        let m = &mut self.maps[4];
        if self.text {
            m.w = w;
            m.h = h;
            m.rgba.clear();
            m.rgba.extend(cover[..n].iter().flat_map(|&c| [c, c, c, c]));
        } else {
            m.fill(1, 1, None, 0, false);
        }
        self.floor = None;
    }

    /// The floor under the text, in ripples from the shape's middle: one spot a device px.
    fn floor(&mut self) -> Option<Arc<Floor>> {
        if !self.text {
            return None;
        }
        let key = (self.ripple(), self.dpr);
        if let Some((k, f)) = &self.floor {
            if *k == key {
                return Some(f.clone());
            }
        }
        let m = &self.maps[4];
        let step = 1.0 / (key.0 * key.1);
        let f = Arc::new(Floor {
            x0: -(m.w as f32) / 2.0 * step,
            y0: -(m.h as f32) / 2.0 * step,
            step,
            cols: m.w as usize,
            rows: m.h as usize,
            cover: m.rgba.chunks(4).map(|p| p[3] as f32 / 255.0).collect(),
        });
        self.floor = Some((key, f.clone()));
        Some(f)
    }

    /// The shape on the page for the page's own use (its text box): its middle as shown, half its
    /// width and height, its corners' radius, CSS px.
    pub fn shown_box(&self) -> [f32; 5] {
        let b = self.shape();
        let (x, y) = self.shown();
        [x, y, b.hx, b.hy, b.rc]
    }

    /// The shape at the Shape and Size settings: circle, rounded square, pill or Oryx's input.
    pub fn shape(&self) -> Shape {
        let (w, h) = self.size;
        // Sized from the view before Zoom: zooming only magnifies (the picture shows the middle
        // of it), the shape keeping its px and its cells.
        let z = self.get(S::ZOOM).round().max(1.0);
        let (vw, vh) = (w * z, h * z);
        let big = (self.get(S::POOL) * 0.5 * vw.min(vh)).max(8.0);
        let (hx, hy, rc) = match self.get(S::SHAPE).round() as i32 {
            1 => (0.88 * big, 0.88 * big, 0.28 * big),
            2 => {
                let hy = 0.62 * big;
                ((1.75 * big).min(0.45 * vw).max(hy), hy, hy)
            }
            // Oryx's input as the launcher opens: its window, 680 × 56 DIPs, ends as round as
            // its side buttons allow (28).
            3 => (340.0, 28.0, 28.0),
            _ => (big, big, big),
        };
        Shape {
            cx: w / 2.0,
            cy: h / 2.0,
            hx,
            hy,
            rc,
        }
    }

    /// The shape's middle on the page, CSS px: where it is, moved by the mouse.
    pub fn shown(&self) -> (f32, f32) {
        let b = self.shape();
        (b.cx + self.offset.0, b.cy + self.offset.1)
    }

    /// One ripple (the engine's radius), CSS px.
    pub fn ripple(&self) -> f32 {
        self.get(S::RIPPLE).clamp(4.0, self.shape().half())
    }

    /// The shape, in ripples, made anew when its size in ripples changed: a rounded rectangle
    /// (a circle when its corners are as round as it is big).
    fn domain(&mut self) -> Arc<Domain> {
        let b = self.shape();
        let r = self.ripple();
        let key = [b.hx / r, b.hy / r, b.rc / r];
        match &self.domain {
            Some((was, d)) if was.iter().zip(&key).all(|(a, b)| (a - b).abs() < 1e-3) => d.clone(),
            _ => {
                let [hx, hy, rc] = key;
                let (ix, iy) = ((hx - rc).max(0.0), (hy - rc).max(0.0));
                let n = 40;
                let mut pts: Vec<(f32, f32)> = Vec::with_capacity(4 * n);
                for (q, (sx, sy)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                    .into_iter()
                    .enumerate()
                {
                    for k in 0..n {
                        let a = (q as f32 + k as f32 / n as f32) * std::f32::consts::FRAC_PI_2;
                        let p = (sx * ix + rc * a.cos(), sy * iy + rc * a.sin());
                        if pts
                            .last()
                            .is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) > 1e-4)
                        {
                            pts.push(p);
                        }
                    }
                }
                let d = Arc::new(Domain::polygon(&pts, 0.05));
                self.domain = Some((key, d.clone()));
                d
            }
        }
    }

    /// A point on the page (CSS px) in the engine's frame: where it is in the shape as it's now.
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.offset.0, y - self.offset.1)
    }

    /// The mouse takes the shape.
    pub fn grab(&mut self) {
        self.held = true;
        self.off_v = (0.0, 0.0);
    }

    /// The mouse moves the shape by (dx, dy), CSS px; the liquid feels it as Oryx's does a window
    /// moving.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.offset.0 += dx;
        self.offset.1 += dy;
        self.moved.0 += dx;
        self.moved.1 += dy;
    }

    /// The mouse lets go: the shape springs back to its place, and the liquid is thrown as a tab
    /// switch throws Oryx's, the way the shape goes back.
    pub fn release(&mut self) {
        self.held = false;
        let (ox, oy) = self.offset;
        let d = ox.hypot(oy);
        if d > 4.0 {
            self.switches += 1;
            let k = KICK * self.get(S::SHAKE);
            let (ux, uy) = (-ox / d, -oy / d);
            self.kicks.extend([
                (ux * k, uy * k),
                (0.0, 0.0),
                (0.0, 0.0),
                (-ux * k * LAND, -uy * k * LAND),
            ]);
        }
    }

    /// The right button: the stream on (at (x, y), moving (vx, vy), CSS px) or off.
    /// The colour the next pour or stream would take now (argb), for the tests.
    pub fn ink(&self) -> i32 {
        self.input.ink_color
    }

    pub fn stream_at(&mut self, s: Option<Stream>) {
        // Each press pours a new colour, kept for that whole stream.
        if s.is_some() && self.stream.is_none() {
            self.jet = self.roll() * std::f32::consts::TAU;
            self.next_hue();
        }
        self.stream = s;
    }

    /// A number in 0..1 from the dice (xorshift).
    fn roll(&mut self) -> f32 {
        let mut x = self.dice;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The shape springing back to its place when the mouse let go of it: an underdamped spring
    /// Snap-back speed swings a second, overshooting by Snap-back bounce. What it moves, the liquid
    /// feels, as the mouse's moves.
    fn spring(&mut self, dt: f32) {
        if self.held {
            return;
        }
        let w = std::f32::consts::TAU * self.get(S::SNAP_HZ).max(0.1);
        let b = self.get(S::SNAP_BOUNCE).clamp(0.0, 0.95);
        let zeta = if b <= 0.0 {
            1.0
        } else {
            let l = -b.ln();
            l / (std::f32::consts::PI * std::f32::consts::PI + l * l).sqrt()
        };
        let n = 4;
        let h = dt / n as f32;
        let was = self.offset;
        for _ in 0..n {
            let (o, v) = (self.offset, self.off_v);
            let a = (
                -w * w * o.0 - 2.0 * zeta * w * v.0,
                -w * w * o.1 - 2.0 * zeta * w * v.1,
            );
            self.off_v = (v.0 + a.0 * h, v.1 + a.1 * h);
            self.offset = (o.0 + self.off_v.0 * h, o.1 + self.off_v.1 * h);
        }
        if self.offset.0.hypot(self.offset.1) < 0.05 && self.off_v.0.hypot(self.off_v.1) < 1.0 {
            self.offset = (0.0, 0.0);
            self.off_v = (0.0, 0.0);
        }
        self.moved.0 += self.offset.0 - was.0;
        self.moved.1 += self.offset.1 - was.1;
    }

    /// A tap at (x, y), CSS px: a new colour pours in there.
    pub fn pour(&mut self, x: f32, y: f32) {
        let b = self.shape();
        let (cx, cy) = (b.cx, b.cy);
        let (x, y) = self.local(x, y);
        let r = self.ripple();
        self.input.pour_x = (x - cx) / r;
        self.input.pour_y = (y - cy) / r;
        self.next_hue();
        self.input.ink_color = ink_of(self.hue, self.get(S::INK_SATURATION));
    }

    /// The next pour's hue: Ink hue when set (as a swipely item's own ink colour), else a new one
    /// each time, as far from the last as can be.
    fn next_hue(&mut self) {
        let fixed = self.get(S::INK_HUE);
        self.hue = if fixed >= 0.0 { (fixed / 360.0) % 1.0 } else { (self.hue + GOLDEN) % 1.0 };
    }

    /// The water's own dye (sRGB): Liquid hue and saturation, as a swipely item's colour.
    fn body(&self) -> [f32; 3] {
        hsv(self.get(S::LIQUID_HUE) / 360.0, self.get(S::LIQUID_SATURATION))
    }

    /// The slosh as it is now (for checks).
    pub fn slosh(&self) -> &Slosh {
        &self.slosh
    }

    /// A tab switch, as Oryx's: the liquid thrown sideways and landing, and the new tab's icon
    /// colour poured in on the side it went to (each switch the other way).
    pub fn shake(&mut self) {
        self.switches += 1;
        let way = if self.switches % 2 == 0 { 1.0 } else { -1.0 };
        let b = self.shape();
        let (x, y) = self.shown();
        self.pour(x + way * 0.6 * b.hx, y);
        let k = KICK * self.get(S::SHAKE);
        self.kicks.extend([
            (way * k, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (-way * k * LAND, 0.0),
        ]);
    }

    fn liquid(&self) -> LiquidPhysics {
        LiquidPhysics {
            density: (self.get(S::DENSITY) * 100.0).round() as i32,
            viscosity: self.get(S::VISCOSITY).round() as i32,
            flow: (self.get(S::FLOW) * 100.0).round() as i32,
            temperature: self.get(S::TEMPERATURE).round() as i32,
            slip: (self.get(S::SLIP) * 100.0).round() as i32,
            grip: LiquidPhysics::GRIP,
            eddies: (self.get(S::EDDIES) * 100.0).round() as i32,
        }
    }

    fn lamp(&self) -> Lamp {
        let pct = self.get(S::LAMP).round() as i32;
        Lamp::of(
            Some(pct > 0),
            None,
            Some(pct),
            Some(self.get(S::LAMP_DIRECTION).round() as i32),
            Some(self.get(S::LAMP_HEIGHT).round() as i32),
            Some(self.get(S::AMBIENT).round() as i32),
        )
    }

    fn skin_glow(&self) -> glow::InnerFx {
        glow::InnerFx {
            thickness: self.get(S::GLOW_THICKNESS),
            strength: self.get(S::GLOW),
            clarity: self.get(S::GLOW_CLARITY),
            bloom: self.get(S::BLOOM),
            edge_focus: EDGE_FOCUS,
            ..glow::InnerFx::default()
        }
    }

    /// Moves on by `dt` seconds, a step at a time at the Steps a second setting. True when it
    /// stepped (the maps are new).
    pub fn advance(&mut self, dt: f32) -> bool {
        const SLACK: f32 = 1e-4;
        let step = 1.0 / self.get(S::RATE).clamp(15.0, 480.0);
        let mut left = self.left + dt.clamp(0.0, step * MOST_STEPS as f32);
        let mut moved = false;
        while left >= step - SLACK {
            self.step(step);
            left = (left - step).max(0.0);
            moved = true;
        }
        self.left = left;
        if moved {
            self.make_maps();
        }
        moved
    }

    fn step(&mut self, dt: f32) {
        self.spring(dt);
        let b = self.shape();
        let (cx, cy) = (b.cx, b.cy);
        let r = self.ripple();
        let domain = self.domain();
        let floor = self.floor();
        let lp = self.liquid();
        let mut motion = lp.motion(0.4, SQUASH);
        // Kept stirred (Oryx while an answer is written): it drifts more.
        motion.drift += STIR_DRIFT * self.get(S::STIRRED).clamp(0.0, 1.0);
        let carry = self.get(S::CARRY);
        // The shape's own motion as felt (oryx-win's): its felt place follows where it's shown,
        // critically damped, and the liquid feels that place's velocity and acceleration; in
        // sub-steps short enough to stay stable, the liquid feeling their mean acceleration.
        let n = (dt * FEEL / 0.25).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        let v0 = self.vel;
        for _ in 0..n {
            let pull = self.moved;
            let acc = (
                FEEL * FEEL * pull.0 - 2.0 * FEEL * self.vel.0,
                FEEL * FEEL * pull.1 - 2.0 * FEEL * self.vel.1,
            );
            self.vel = (self.vel.0 + acc.0 * h, self.vel.1 + acc.1 * h);
            self.moved = (pull.0 - self.vel.0 * h, pull.1 - self.vel.1 * h);
        }
        let vel = (self.vel.0 * carry, self.vel.1 * carry);
        let acc = ((self.vel.0 - v0.0) / dt, (self.vel.1 - v0.1) / dt);
        let i = &mut self.input;
        i.tick_n = 0;
        let mut tick = |ax: f32, ay: f32| {
            if i.tick_n < FluidInput::TICKS && (ax != 0.0 || ay != 0.0) {
                i.tick_ax[i.tick_n] = ax;
                i.tick_ay[i.tick_n] = ay;
                i.tick_n += 1;
            }
        };
        // The engine's ticks are the shape speeding up for a 60th of a second each; this step's
        // is that much of it.
        let share = dt * 60.0;
        tick(acc.0 * share, acc.1 * share);
        // A switch's kick (letting go, Shake) is a tick of its own, and always swirls the liquid.
        let mut kicked = false;
        if !self.kicks.is_empty() {
            let (kx, ky) = self.kicks.remove(0);
            kicked = kx != 0.0 || ky != 0.0;
            tick(kx * r, ky * r);
        }
        // The slosh: the shape's motion in surface sizes a second, and what the grid measured. A
        // surface is one ripple, whatever size the pattern is drawn at (swipely ties it to Surface
        // size, so there a bigger pattern sloshes less: the slider audit found it).
        let size = r;
        // The right button is swipely's finger on the liquid: its moving stirs the surface too.
        let finger = self
            .stream
            .map_or((0.0, 0.0), |st| (st.vx / size, st.vy / size));
        self.slosh.step(
            &motion,
            vel.0 / size,
            vel.1 / size,
            finger.0,
            finger.1,
            self.switches,
            dt * 1000.0,
            true,
            Some(&self.grid),
            0.0,
            0.0,
        );
        // The stream: ink of its own colour pouring out where the right button is, pushed out
        // along a wandering way and by the mouse's own moving.
        let stream = self.stream.map(|st| {
            let (x, y) = self.local(st.x, st.y);
            (x, y, st.vx, st.vy)
        });
        if let Some((x, y, _, _)) = stream {
            self.jet += (self.roll() - 0.5) * 2.0 * WANDER * dt.sqrt();
            self.input.pour_x = (x - cx) / r;
            self.input.pour_y = (y - cy) / r;
            self.input.ink_color = ink_of(self.hue, self.get(S::INK_SATURATION));
        }
        let jet = JET * self.get(S::STREAM) * r;
        let (jx, jy) = (jet * self.jet.cos(), jet * self.jet.sin());
        // A typed character's push waiting (the caret's place, in the shape, and its speed).
        let push = if self.pushes.is_empty() {
            None
        } else {
            let ((x, y), added) = self.pushes.remove(0);
            let (x, y) = self.local(x, y);
            let way = if added { 1.0 } else { -1.0 };
            let typing = self.vals[S::TYPING as usize].max(0.0);
            let k = TYPE_PUSH * typing * r;
            stream
                .is_none()
                .then_some((x, y, way * k * 0.6 + vel.0, -way * k * 0.8 + vel.1))
        };
        let burst = std::mem::take(&mut self.burst);
        let body = self.body();
        let i = &mut self.input;
        i.drift_x = self.slosh.drift_x;
        i.drift_y = self.slosh.drift_y;
        i.drift_way = self.slosh.drift_way;
        i.r = r;
        i.cx = cx;
        i.cy = cy;
        i.dt = dt;
        i.domain = Some(domain);
        i.cells = self.vals[S::DETAIL as usize].round() as i32;
        // Full detail up to an area: as many of the engine's cells as fit in it.
        let cell = r * 2.0 * 2.6 / self.vals[S::DETAIL as usize].max(1.0);
        i.most_cells = ((self.vals[S::FULL_DETAIL as usize] / cell).powi(2).round() as i32).max(16);
        i.body_vx = vel.0;
        i.body_vy = vel.1;
        // Moving the shape: real sloshing as strong as Slosh when moved asks, and the random
        // swirls as much as Swirls when moved asks (at least some on a kick).
        i.move_slosh = carry.clamp(0.0, 3.0);
        let swirls = self.vals[S::MOVE_SWIRLS as usize].max(0.0);
        i.move_swirls = if kicked { swirls.max(1.0) } else { swirls };
        i.want_push = true;
        // The text: the floor rises under it so the water there is Shallows deep.
        i.floor = floor;
        i.shallow = self.vals[S::SHALLOW as usize].clamp(0.0, 1.0);
        i.shallow_drag = self.vals[S::SHALLOW_DRAG as usize].clamp(0.0, 1.0);
        i.shallow_soft = self.vals[S::SHALLOW_SOFT as usize].clamp(0.0, 1.0);
        i.shallow_rise = self.vals[S::SHALLOW_RISE as usize].max(0.0);
        i.base_color = argb(body, BODY_ALPHA);
        i.sparkles = 1.0;
        match stream {
            Some((x, y, vx, vy)) => {
                i.finger_x = x;
                i.finger_y = y;
                i.finger_vx = vx + jx;
                i.finger_vy = vy + jy;
            }
            None => {
                i.finger_x = f32::NAN;
                i.finger_y = f32::NAN;
                i.finger_vx = 0.0;
                i.finger_vy = 0.0;
            }
        }
        // A typed character: a push at the caret, as a finger's (when the stream isn't one).
        if let Some((x, y, vx, vy)) = push {
            i.finger_x = x;
            i.finger_y = y;
            i.finger_vx = vx;
            i.finger_vy = vy;
        }
        i.swirl_burst = if burst { OPEN_BURST } else { 0.0 };
        let v = |s: S| self.vals[s as usize];
        let lamp = {
            let pct = v(S::LAMP).round() as i32;
            Lamp::of(
                Some(pct > 0),
                None,
                Some(pct),
                Some(v(S::LAMP_DIRECTION).round() as i32),
                Some(v(S::LAMP_HEIGHT).round() as i32),
                Some(v(S::AMBIENT).round() as i32),
            )
        };
        // Sparkles' count over swipely's 260 a dot, for a shape as big as so many dots.
        let dots = b.area() / (std::f32::consts::PI * r * r);
        i.look = FluidLook {
            density: (v(S::SPARKLE_COUNT) / (260.0 * dots).max(1.0)).clamp(0.0, 400.0),
            brightness: v(S::SPARKLES),
            size: v(S::SPARKLE_SIZE),
            twinkle: v(S::TWINKLE).clamp(0.0, 1.0),
            motion,
            ink: 1.0,
            flake_gloss: FLAKE_GLOSS,
            flake_reflect: v(S::FLAKE_REFLECT),
            flake_glow: v(S::FLAKE_GLOW),
            ink_pour: (0.5 * v(S::INK_POUR)).clamp(0.0, 1.0),
            ink_diffusion: (0.3 * v(S::INK_SPREAD)).clamp(0.0, 1.0),
            compress: v(S::COMPRESS).clamp(0.0, 1.0),
            see_through: SEE_THROUGH,
            surface_from_liquid: 1.0,
            half_x: lamp.half_x(),
            half_y: lamp.half_y(),
            half_z: lamp.half_z(),
            depth_glow: v(S::LIQUID_GLOW) > 0.0,
            flow_glow: FLOW_GLOW > 0.0,
            flow_clear: v(S::FLOW_CLEAR) != 0.0,
            soft_edges: EDGE_SOFT,
            cloud: if v(S::FULLNESS) > 0.0 {
                v(S::CLOUD)
            } else {
                0.0
            },
            ..FluidLook::default()
        };
        self.core.step(&self.input, &mut self.out);
        self.input.fresh = false;
        self.input.forget = false;
        let o = &self.out;
        self.grid = Grid {
            on: true,
            // The grid's flow is in ripples a second: surface sizes a second already.
            flow_x: o.core_x,
            flow_y: o.core_y,
            spin: o.swirl,
            kinetic: o.kinetic,
        };
        self.steps += 1;
    }

    /// The engine's maps as swipely's goo shader reads them.
    fn make_maps(&mut self) {
        let o = &self.out;
        let (cx, cy) = (o.cells_x.max(1) as u32, o.cells_y.max(1) as u32);
        let (cols, rows) = (cx + 2, cy + 2);
        fn drawn(d: bool, m: &[i32], n: u32) -> Option<&[i32]> {
            (d && m.len() >= n as usize).then_some(m)
        }
        let n = cols * rows;
        let [liq, ink, hgt, glints, _] = &mut self.maps;
        liq.fill(
            cols,
            rows,
            drawn(o.liquid_drawn, &o.liquid, n),
            STILL,
            false,
        );
        ink.fill(cols, rows, drawn(o.ink_drawn, &o.ink, n), 0, true);
        hgt.fill(
            cols,
            rows,
            drawn(o.height_drawn, &o.height, n),
            STILL,
            false,
        );
        let (gc, gr) = (o.glint_cols.max(1) as u32, o.glint_rows.max(1) as u32);
        let g = (o.glints_drawn && o.glints.len() >= (gc * gr) as usize).then_some(&o.glints[..]);
        glints.fill(gc, gr, g, 0, false);
    }

    /// The look's uniforms, four floats each in `names`' order (`engine::look::wgsl_uniforms`),
    /// then the dot's own block (host.wgsl's `Dot`): what swipely's `GooPass.draw` sets.
    pub fn uniforms(&self, names: &[&str], out: &mut Vec<f32>) {
        let s = self.dpr;
        let b = self.shape();
        let (cx, cy) = self.shown();
        let r = self.ripple();
        let v = |k: S| self.vals[k as usize];
        let lamp = self.lamp();
        let fx = self.skin_glow();
        let look = &self.input.look;
        let st = &self.slosh;
        let col = |c: i32, sh: u32| ((c as u32 >> sh) & 0xFF) as f32 / 255.0;
        let half = b.half() * s;
        // The skin glow, as `innerGlow` and `put` set it.
        let inner = if fx.strength > 0.0 {
            fx.thickness.max(glow::MIN_SHELL)
        } else {
            0.0
        };
        let (sa, ia) = if inner > 0.0 {
            (
                fx.strength,
                (inner * half).max(0.25 * (inner / 0.01).min(1.0)),
            )
        } else {
            (0.0, 0.0)
        };
        let tau = if inner > 0.0 { fx.tau() } else { 0.0 };
        let flow_lit = if v(S::LIQUID_GLOW) > 0.0 && look.flow_glow {
            FLOW_GLOW
        } else {
            0.0
        };
        let flow_clr = if look.flow_clear {
            v(S::FLOW_CLEAR).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let shallow = v(S::SHALLOW);
        let shoal = if self.text && shallow < 1.0 {
            1.6 * (1.0 - shallow.clamp(0.15, 1.0))
        } else {
            0.0
        };
        let skin = v(S::SKIN_TIGHT).clamp(0.0, 1.0);
        let skin_reach = 0.25 * skin / (1.0 - skin).max(0.02);
        let fin = self.stream.map_or((0.0, 0.0), |st| (st.x, st.y));
        let body = self.body();
        // Swipely's surface pattern: none when its strength is 0; rings where the stream presses.
        let kind = if v(S::SURFACE_STRENGTH) > 0.0 {
            v(S::SURFACE).round().clamp(0.0, 7.0)
        } else {
            0.0
        };
        let ring = match self.stream {
            Some(st) if kind > 0.0 && v(S::SURFACE_FINGER) > 0.5 => (st.x * s, st.y * s),
            _ => (-1e5, -1e5),
        };
        let step = 1.0 / self.get(S::RATE).clamp(15.0, 480.0);
        let age = self.left.clamp(0.0, step.min(0.05));
        out.clear();
        for n in names {
            let u: [f32; 4] = match *n {
                "lightCol" => [
                    col(lamp.color, 16),
                    col(lamp.color, 8),
                    col(lamp.color, 0),
                    lamp.strength,
                ],
                "lamp" => [lamp.x, lamp.y, lamp.z, lamp.ambient],
                "emitCol" => [EMISSION, EMISSION, EMISSION, 0.0],
                "cloud" => [v(S::CLOUD).clamp(0.0, 1.0), 0.0, 0.0, 0.0],
                "clr" => [v(S::CLEAR_THIN).clamp(0.0, 3.0), 0.0, 0.0, 0.0],
                "thk" => [0.0, flow_clr, 0.0, 0.0],
                "lqG" => [
                    v(S::LIQUID_GLOW).max(0.0),
                    fx.thickness.clamp(glow::MIN_SHELL, 1.0),
                    fx.tau(),
                    flow_lit,
                ],
                "edgeN" => [fx.edge_focus, fx.edge_focus, 0.0, 0.0],
                "gelM" => [
                    GLOSS,
                    v(S::REFLECT).clamp(0.0, 1.0),
                    0.0,
                    0.0,
                ],
                "skinK" => [skin, skin_reach, 0.0, 0.0],
                "surf" => [
                    kind,
                    v(S::SURFACE_STRENGTH),
                    v(S::SURFACE_SIZE).clamp(0.25, 3.0),
                    st.time,
                ],
                "surfF" => [ring.0, ring.1, 0.0, 0.0],
                "surfM" => [st.offset_x, st.offset_y, st.warp, 0.0],
                "surfK" => [st.zoom, st.clock, 0.0, 0.0],
                "surfD" => [st.m00, st.m01, st.m10, st.m11],
                "surfW" => [st.w1x, st.w1y, st.w2x, st.w2y],
                "flowK" => [cx * s, cy * s, r * s, 0.0],
                "flowS" => [look.brightness, look.size, 0.0, 0.0],
                // The maps shown are this old (s): each sparkle is drawn carried on along the flow
                // since, as in swipely, so they glide between the liquid's steps.
                "flowAge" => [age, 0.0, 0.0, 0.0],
                "flake" => [look.flake_gloss, look.flake_reflect, look.flake_glow, 0.0],
                "liqK" => [look.ink, look.pearl, 0.0, 0.0],
                "hgtK" => [look.surface_from_liquid, look.see_through, 0.0, 0.0],
                "fullness" => [v(S::FULLNESS).clamp(0.0, 1.0), 0.0, 0.0, 0.0],
                "fxA" => [tau, fx.bloom, 0.0, 0.0],
                "fxB" => [0.0; 4],
                "fxF" => [fin.0 * s, fin.1 * s, 0.0, 0.0],
                "glowOver" => [0.0; 4],
                // The maps read smooth: no crease at a cell's edge.
                "mapSmooth" => [1.0, 0.0, 0.0, 0.0],
                // Shallows to the pixel: how much thinner the water over the text is, in the
                // height map's depth (2 · its thickness, which moves 0.8 for each 1 of depth), as
                // Oryx has it.
                "shoal" => [shoal, 0.0, 0.0, 0.0],
                _ => [0.0; 4],
            };
            out.extend_from_slice(&u);
        }
        let o = &self.out;
        let reach = if o.reach_x > 0.0 {
            (o.reach_x, o.reach_y)
        } else {
            (o.reach.max(1.0), o.reach.max(1.0))
        };
        let on = if self.steps > 0 { 1.0 } else { 0.0 };
        let dot: [[f32; 4]; 8] = [
            [cx * s, cy * s, b.rc * s, 0.0],
            [
                reach.0,
                reach.1,
                o.cells_x.max(1) as f32,
                o.cells_y.max(1) as f32,
            ],
            [
                o.glint_cols.max(1) as f32,
                o.glint_rows.max(1) as f32,
                o.glint_cell,
                on,
            ],
            [body[0], body[1], body[2], BODY_ALPHA],
            [sa, ia, 1.0, 10.0 * s],
            [EMISSION, EMISSION, EMISSION, 1.0],
            [BACK[0], BACK[1], BACK[2], 0.0],
            [b.hx * s, b.hy * s, half, if self.text { 1.0 } else { 0.0 }],
        ];
        for u in dot {
            out.extend_from_slice(&u);
        }
    }
}
