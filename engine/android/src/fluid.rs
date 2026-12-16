//! `oleroma.engine.GelFluid`: the goo dot's liquid (swipely's `FluidCore`). Its buffer holds the
//! step's input, then what the step gives, then its four maps, each slot four bytes (an `f32` or an
//! `i32`, as `GelFluid.java` lays them out).
//!
//! On the graphics chip ([`fluid_chip`]) the same input moves the chip's liquid
//! (`engine::gpu::liquid`, Goo lab's and Oryx's) and the same output comes back
//! (`Liquid::step_out`): the app draws it with its own goo shader as before. The device is made
//! on a thread of its own; a step waits for it (call steps off the app's main thread).

use crate::io::{free, new, obj};
use engine::fluid::Bucket;
use engine::fluid::{FluidCore, FluidInput, FluidOutput};
use engine::gpu::liquid::Liquid;
use engine::material::Layer;
use jni::objects::JFloatArray;
use jni::objects::{JBooleanArray, JByteArray, JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jint, jlong};
use jni::sys::{jfloatArray, jstring};
use jni::JNIEnv;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

// Input slots.
const CX: usize = 0;
const LOOK: usize = 6;
const MOTION: usize = 27;
const PART_N: usize = 36;
const PARTS: usize = 37;
const BASE: usize = PARTS + FluidCore::PARTS * 6;
const TICK_AX: usize = BASE + 9;
const TICK_AY: usize = TICK_AX + FluidInput::TICKS;
const TICK_N: usize = TICK_AY + FluidInput::TICKS;
const RIM: usize = TICK_N + 9;
/// Device px a dp (the chip's layer is reckoned in dp).
const DENSITY: usize = RIM + 5;
/// How many icons lie on the liquid (an int), then each icon's middle and radius (x, y, r: px)
/// and its outline's id (an int, [`fluid_icon_mask`]; 0 round).
const ICON_N: usize = DENSITY + 1;
const ICONS: usize = ICON_N + 1;
/// The most icons on the liquid.
pub const ICONS_MAX: usize = 12;
pub const IN: usize = ICONS + 4 * ICONS_MAX;
// Output slots, after the input.
const OUT: usize = IN;
/// The surface liquid after the step (the engine's, as it pushed the liquid): its clock, offset
/// (x, y), warp, zoom, swirl clock, turn (m00, m01, m10, m11) and waves (w1x, w1y, w2x, w2y),
/// what the look's `surf`'s time, `surfM`, `surfK`, `surfD` and `surfW` take.
const SURFACE: usize = OUT + 48;
pub const SCALARS: usize = 64;
pub const MAPS: usize = OUT + SCALARS;
const MW: usize = FluidCore::MAX_W * FluidCore::MAX_W;
pub const MAP_SLOTS: usize = FluidCore::G * FluidCore::G + 3 * MW;
/// The icons' dip ([`Dip`]), for the look to draw at every pixel: its version (an int, up by one
/// each time it changes), where its first spot's corner lies (x, y px), its spots' spacing (px),
/// how many across and down (ints, none 0), how much shallower it takes the water at most (the
/// look's `shoal`), then a free slot; then its spots row by row, `cols` a row, each an ARGB int
/// (alpha 255, red, green and blue how far down it takes the water, 0 to 255).
pub const DIP: usize = MAPS + MAP_SLOTS;
const DIP_HEAD: usize = 8;
pub const SIZE: usize = DIP + DIP_HEAD + DIP_MOST * DIP_MOST;

pub struct Fluid {
    core: FluidCore,
    input: FluidInput,
    out: FluidOutput,
    buf: *mut u8,
    /// The liquid on the graphics chip, once asked for ([`fluid_chip`]).
    chip: Option<Chip>,
    /// The layer the chip's liquid is (the app's Liquid settings, [`fluid_values`]).
    layer: Layer,
    /// How the water stands over the icons on it (the app's Text settings, [`fluid_values`]).
    shallows: Shallows,
    /// The icons' outlines by id ([`fluid_icon_mask`]).
    masks: HashMap<i32, Mask>,
    /// The app's settings (the engine's, [`fluid_values`]), once given: everything they say of
    /// the liquid and its look (its base liquid, sparkles, pouring, glow, light) is theirs, the
    /// app's input giving only where the dot is, how it moves and what pours.
    host: Option<Box<engine::host::Host>>,
}

/// The dip the icons lying on the liquid make in it, as the app draws it (Olex 2026-12-16: "icon
/// is basically a dip in liquid, and dip could be created using sdf mask"): the water over an icon
/// stands Text › Text depth of its usual depth, easing back to full depth over Edge softness, in
/// the icon's own zone (its picture grown and shrunk: Grow, Shrink, dp). The look draws it at
/// every pixel from [`Dip`] (its `shoal`): the liquid's grid is far coarser than an icon's edge,
/// so a floor under the liquid came out stepped and rough, and the liquid moves as it would
/// with no icon on it.
struct Shallows {
    depth: f32,
    soft: f32,
    grow: f32,
    shrink: f32,
    /// Each icon's zone as last worked out ([`Zone::of`]), by what makes it: worked out once,
    /// not each step (Olex 2026-12-16: "must be done once right, so that its not heavy").
    zones: HashMap<ZoneKey, Arc<Zone>>,
    /// The dip as last drawn.
    dip: Dip,
}

/// What an icon's zone is made of: its outline's id (0: round), its radius, Grow, Shrink and
/// the soft edge's width (px, to a hundredth).
type ZoneKey = (i32, [i32; 4]);

/// The icons' dip as a picture the app draws with: how deep each spot of it is taken down, 0 to
/// 1 (`cover`), spots `step` px apart from (`x0`, `y0`) px (the dot's screen), `cols` × `rows`
/// of them; none when 0 × 0. `version` goes up each time it changes, so the app takes a new one
/// only then.
#[derive(Default)]
struct Dip {
    made: Vec<i32>,
    version: i32,
    x0: f32,
    y0: f32,
    step: f32,
    cols: usize,
    rows: usize,
    cover: Vec<f32>,
    /// How much shallower the water is where it is fully taken down, of the look's depth (1 its
    /// usual: `shoal`).
    shoal: f32,
}

/// The most spots a side of the dip's picture: past it, its spots are spaced wider.
pub const DIP_MOST: usize = 256;

impl Shallows {
    /// The settings' own (Text depth 1: none) or those in `vals` (the Liquid settings in their
    /// order).
    fn of(vals: Option<&[f32]>) -> Shallows {
        let v = |name: &str| {
            let k = engine::host::settings::SETTINGS
                .iter()
                .position(|s| s.name == name);
            k.map_or(0.0, |k| {
                vals.map_or(engine::host::settings::SETTINGS[k].default, |v| v[k])
            })
        };
        Shallows {
            depth: if vals.is_some() { v("shallow") } else { 1.0 },
            soft: v("shallow_soft"),
            grow: v("shallow_grow"),
            shrink: v("shallow_shrink"),
            zones: HashMap::new(),
            dip: Dip::default(),
        }
    }

    /// The dip of the `icons` lying on the liquid ([`Dip`]): each in its own zone ([`Zone`]: its
    /// picture's transparency where the app gave it, `masks` ([`fluid_icon_mask`]), else round,
    /// grown by Grow and shrunk by Shrink), the zones melted into one where they meet (a smooth
    /// minimum), easing back to full depth over Edge softness ([`ICON_SOFT_R`] of the icon's
    /// radius at 1). Worked out again only when the icons or the settings change. Grow and
    /// Shrink are dp: `px_per_dp` device px each. The liquid gets no floor from them: `p` is
    /// left with none.
    fn lay(
        &mut self,
        p: &mut FluidInput,
        icons: &[Icon],
        masks: &HashMap<i32, Mask>,
        px_per_dp: f32,
    ) {
        p.floor = None;
        p.marks = None;
        p.shallow = 1.0;
        let depth = self.depth.clamp(0.0, 1.0);
        let dp = px_per_dp.max(1e-3);
        let grow = self.grow.max(0.0) * dp;
        let shrink = self.shrink.max(0.0) * dp;
        let soft = self.soft.clamp(0.0, 1.0);
        let q = |v: f32| (v * 100.0).round() as i32;
        let none = icons.is_empty() || depth >= 1.0;
        let made: Vec<i32> = if none {
            Vec::new()
        } else {
            [q(depth), q(grow), q(shrink), q(soft)]
                .into_iter()
                .chain(icons.iter().flat_map(|c| [q(c.x), q(c.y), q(c.r), c.mask]))
                .collect()
        };
        if made == self.dip.made && self.dip.version != 0 {
            return;
        }
        let version = self.dip.version.wrapping_add(1).max(1);
        if none {
            self.dip = Dip {
                version,
                ..Dip::default()
            };
            return;
        }
        if self.zones.len() > 64 {
            self.zones.clear();
        }
        // Each icon's zone (px round its middle), worked out once for what makes it.
        let placed: Vec<(f32, f32, Arc<Zone>)> = icons
            .iter()
            .map(|c| {
                let mask = masks.get(&c.mask).filter(|m| m.size > 1);
                let id = if mask.is_some() { c.mask } else { 0 };
                let ease = soft * ICON_SOFT_R * c.r;
                let key = (id, [q(c.r), q(grow), q(shrink), q(ease)]);
                let z = self
                    .zones
                    .entry(key)
                    .or_insert_with(|| Arc::new(Zone::of(mask, c.r, grow, shrink, ease)))
                    .clone();
                (c.x, c.y, z)
            })
            .collect();
        let x0 = placed
            .iter()
            .map(|z| z.0 - z.2.half)
            .fold(f32::MAX, f32::min);
        let y0 = placed
            .iter()
            .map(|z| z.1 - z.2.half)
            .fold(f32::MAX, f32::min);
        let x1 = placed
            .iter()
            .map(|z| z.0 + z.2.half)
            .fold(f32::MIN, f32::max);
        let y1 = placed
            .iter()
            .map(|z| z.1 + z.2.half)
            .fold(f32::MIN, f32::max);
        // As fine as the finest zone, and no more than DIP_MOST spots a side.
        let finest = placed
            .iter()
            .map(|z| z.2.step)
            .fold(f32::MAX, f32::min)
            .max(1e-3);
        let step = finest.max((x1 - x0).max(y1 - y0) / DIP_MOST as f32);
        let cols = (((x1 - x0) / step).ceil() as usize).clamp(1, DIP_MOST);
        let rows = (((y1 - y0) / step).ceil() as usize).clamp(1, DIP_MOST);
        // The widest icon's soft edge (the zones' distances are melted into one).
        let ease = icons
            .iter()
            .map(|c| soft * ICON_SOFT_R * c.r)
            .fold(0.0, f32::max);
        let mut cover = vec![0f32; cols * rows];
        for (j, row) in cover.chunks_mut(cols).enumerate() {
            let y = y0 + (j as f32 + 0.5) * step;
            for (i, spot) in row.iter_mut().enumerate() {
                let x = x0 + (i as f32 + 0.5) * step;
                // The zones melted where they meet: a smooth minimum of their distances, as
                // round as Grow.
                let d = placed
                    .iter()
                    .map(|(zx, zy, z)| z.distance(x - zx, y - zy))
                    .fold(f32::MAX, |a, b| smooth_min(a, b, grow));
                *spot = eased(d, ease, step);
            }
        }
        self.dip = Dip {
            made,
            version,
            x0,
            y0,
            step,
            cols,
            rows,
            cover,
            shoal: 1.0 - depth,
        };
    }
}

/// How far an icon's dip eases back to full depth at Edge softness 1, of the icon's radius: as far
/// out again as the icon reaches, so the water deepens gradually all round it.
const ICON_SOFT_R: f32 = 1.0;

/// How many spots across an icon its zone is worked out at.
const MASK_SPOTS: f32 = 32.0;

/// A smooth minimum of distances `a` and `b`, rounding where they meet over `k` (0: the plain
/// minimum).
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 || a >= f32::MAX || b >= f32::MAX {
        return a.min(b);
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

/// How much of the shallows stand `d` px from a zone's edge (inside below 0): all of them
/// inside, easing back to none over `ease` px outside (a smoothstep); with no ease, a clean
/// edge a spot (`spot` px) wide.
fn eased(d: f32, ease: f32, spot: f32) -> f32 {
    if ease > 0.0 {
        let t = (1.0 - d / ease).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        (0.5 - d / spot.max(1e-3)).clamp(0.0, 1.0)
    }
}

/// An icon's zone: how far each spot round its middle lies from the edge of its shape (px,
/// below 0 inside), the shape being its picture's transparency (where it is at least half
/// covered) grown by Grow, so its strokes merge and its holes close, then shrunk by Shrink
/// (Olex 2026-12-16: "use sdf math and grow, holes will naturally close ... then we want to
/// shrink it, and it will shrink without holes because its already closed them").
struct Zone {
    /// Spots across and the size of one (px); the zone reaches `half` px each way of the
    /// icon's middle.
    n: usize,
    step: f32,
    half: f32,
    d: Vec<f32>,
}

impl Zone {
    /// The zone of an icon `r` px round with `mask` (none: round), grown `grow` px and shrunk
    /// `shrink` px, reaching `ease` px past that.
    fn of(mask: Option<&Mask>, r: f32, grow: f32, shrink: f32, ease: f32) -> Zone {
        let r = r.max(0.5);
        let step = 2.0 * r / MASK_SPOTS;
        let reach = r + grow.max(0.0) + ease.max(0.0) + 2.0 * step;
        let n = ((2.0 * reach / step).ceil() as usize).max(2);
        let half = 0.5 * n as f32 * step;
        let at = |k: usize| -half + (k as f32 + 0.5) * step;
        // The picture's own edge: where it is half covered (inside below 0).
        let mut f = vec![0f32; n * n];
        for j in 0..n {
            for i in 0..n {
                let (x, y) = (at(i), at(j));
                let a = match mask {
                    Some(m) => m.at((x + r) / (2.0 * r), (y + r) / (2.0 * r)),
                    None => (r - x.hypot(y) + 0.5 * step).clamp(0.0, step) / step,
                };
                f[j * n + i] = 0.5 - a;
            }
        }
        // Grown, then shrunk: each a distance from the last shape's edge, offset.
        let d = signed_distance(&f, n, step);
        let grown: Vec<f32> = d.iter().map(|v| v - grow).collect();
        let d = signed_distance(&grown, n, step);
        let shrunk: Vec<f32> = d.iter().map(|v| v + shrink).collect();
        let d = signed_distance(&shrunk, n, step);
        Zone { n, step, half, d }
    }

    /// How far (`x`, `y`) px from the icon's middle lies from the zone's edge, px (straight-line
    /// between spots; far off past the zone).
    fn distance(&self, x: f32, y: f32) -> f32 {
        let n = self.n;
        let fx = (x + self.half) / self.step - 0.5;
        let fy = (y + self.half) / self.step - 0.5;
        if fx < 0.0 || fy < 0.0 || fx > (n - 1) as f32 || fy > (n - 1) as f32 {
            return f32::MAX;
        }
        let (ix, iy) = ((fx as usize).min(n - 2), (fy as usize).min(n - 2));
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let a = |i: usize, j: usize| self.d[j * n + i];
        let top = a(ix, iy) + (a(ix + 1, iy) - a(ix, iy)) * tx;
        let bottom = a(ix, iy + 1) + (a(ix + 1, iy + 1) - a(ix, iy + 1)) * tx;
        top + (bottom - top) * ty
    }
}

/// The exact distance of each spot of an `n` × `n` field `f` (spots `step` px apart) from the
/// line where `f` crosses 0, below 0 where `f` is: a signed distance field of the shape `f` < 0.
/// The line runs straight across each square of four spots between where `f` crosses its sides
/// (marching squares), so the distance grows smoothly along it; measured to the crossings alone,
/// it rippled once a spot, a grid showing in the icon's dip (Olex 2026-12-16 on build 616: "This
/// SDF is drawn like grid?"). With no line at all, far off (outside) or far in.
fn signed_distance(f: &[f32], n: usize, step: f32) -> Vec<f32> {
    let mut lines: Vec<[(f32, f32); 2]> = Vec::new();
    let at = |i: usize, j: usize| f[j * n + i];
    for j in 0..n.saturating_sub(1) {
        for i in 0..n - 1 {
            // The square's corners in turn round it, and where its sides cross 0.
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let v = c.map(|(x, y)| at(x, y));
            let mut cross: Vec<(f32, f32)> = Vec::with_capacity(4);
            for k in 0..4 {
                let (a, b) = (v[k], v[(k + 1) % 4]);
                if (a < 0.0) != (b < 0.0) {
                    let t = a / (a - b);
                    let (p, q) = (c[k], c[(k + 1) % 4]);
                    cross.push((
                        (p.0 as f32 + t * (q.0 as f32 - p.0 as f32)) * step,
                        (p.1 as f32 + t * (q.1 as f32 - p.1 as f32)) * step,
                    ));
                }
            }
            match cross.len() {
                2 => lines.push([cross[0], cross[1]]),
                4 => {
                    // A saddle: the middle's side keeps its two corners joined.
                    let mid = v.iter().sum::<f32>() / 4.0;
                    if (mid < 0.0) == (v[0] < 0.0) {
                        lines.push([cross[0], cross[3]]);
                        lines.push([cross[1], cross[2]]);
                    } else {
                        lines.push([cross[0], cross[1]]);
                        lines.push([cross[2], cross[3]]);
                    }
                }
                _ => {}
            }
        }
    }
    let far = 2.0 * n as f32 * step;
    (0..n * n)
        .map(|k| {
            let (x, y) = ((k % n) as f32 * step, (k / n) as f32 * step);
            let d = lines
                .iter()
                .map(|&[(ax, ay), (bx, by)]| {
                    let (dx, dy) = (bx - ax, by - ay);
                    let len = dx * dx + dy * dy;
                    let t = if len > 0.0 {
                        (((x - ax) * dx + (y - ay) * dy) / len).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (ex, ey) = (ax + t * dx - x, ay + t * dy - y);
                    ex * ex + ey * ey
                })
                .fold(f32::MAX, f32::min);
            let d = if lines.is_empty() { far } else { d.sqrt() };
            if f[k] < 0.0 {
                -d
            } else {
                d
            }
        })
        .collect()
}

/// An icon lying on the liquid: its middle and radius (px), and its outline's id (0: round).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Icon {
    x: f32,
    y: f32,
    r: f32,
    mask: i32,
}

/// An icon's outline: `size` × `size` spots of its picture's alpha (0 to 1), row by row.
struct Mask {
    size: usize,
    alpha: Vec<f32>,
}

impl Mask {
    /// Its alpha at (`u`, `v`), 0 to 1 across and down its square, straight-line between spots
    /// (0 outside).
    fn at(&self, u: f32, v: f32) -> f32 {
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return 0.0;
        }
        let n = self.size;
        let fx = (u * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let fy = (v * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let (ix, iy) = (fx as usize, fy as usize);
        let (jx, jy) = ((ix + 1).min(n - 1), (iy + 1).min(n - 1));
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let a = |x: usize, y: usize| self.alpha[y * n + x];
        let top = a(ix, iy) + (a(jx, iy) - a(ix, iy)) * tx;
        let bottom = a(ix, jy) + (a(jx, jy) - a(ix, jy)) * tx;
        top + (bottom - top) * ty
    }
}

/// The graphics chip's liquid: being made, made, or why it couldn't be.
enum Chip {
    Coming(Receiver<Result<OnChip, String>>),
    Ready(Box<OnChip>),
    Failed(String),
}

struct OnChip {
    device: wgpu::Device,
    queue: wgpu::Queue,
    liquid: Liquid,
    /// What went wrong last.
    error: Option<String>,
    /// What the graphics chip refused (a pass that didn't compile on this phone's driver), first
    /// few kept.
    refused: Arc<std::sync::Mutex<Vec<String>>>,
    steps: u64,
}

impl OnChip {
    /// A device on the first Vulkan adapter, the liquid's passes compiled by one small step.
    fn ready() -> Result<OnChip, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("adapter: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| format!("device: {e}"))?;
        let refused = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = refused.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            if let Ok(mut k) = kept.lock() {
                if k.len() < 4 {
                    k.push(e.to_string().chars().take(400).collect());
                }
            }
        }));
        let mut liquid = Liquid::new(&device);
        let i = FluidInput {
            r: 30.0,
            dt: 1.0 / 60.0,
            ..FluidInput::default()
        };
        liquid.step_out(
            &device,
            &queue,
            &i,
            &swipely_layer(),
            &mut FluidOutput::default(),
        )?;
        Ok(OnChip {
            device,
            queue,
            liquid,
            error: None,
            refused,
            steps: 0,
        })
    }
}

impl Chip {
    /// The liquid, waited for if still coming; `None` if it couldn't be made.
    fn get(&mut self) -> Option<&mut OnChip> {
        if let Chip::Coming(rx) = self {
            *self = match rx.recv() {
                Ok(Ok(c)) => Chip::Ready(Box::new(c)),
                Ok(Err(e)) => Chip::Failed(e),
                Err(_) => Chip::Failed("the graphics chip's thread ended".into()),
            };
        }
        match self {
            Chip::Ready(c) => Some(c),
            _ => None,
        }
    }
}

/// Swipely's own layer, as its engine profile has it (until the app gives its settings).
fn swipely_layer() -> Layer {
    let mut host = engine::host::Host::default();
    if let Some(v) = engine::host::profile::values("swipely") {
        if v.len() == host.vals.len() {
            host.vals = v;
        }
    }
    host.layer()
}

/// What the chip's liquid takes besides the app's input: the base liquid (the body colour, its
/// alpha its dye) and what pours (the item's ink, as strong as Ink opacity and its alpha say, in
/// water that keeps the rest of the base liquid; no ink: the base liquid itself pours back).
fn on_chip(p: &mut FluidInput, host: Option<&engine::host::Host>) {
    let rgb = |c: i32| {
        let c = c as u32;
        [16, 8, 0].map(|s| ((c >> s) & 0xFF) as f32 / 255.0)
    };
    let alpha = |c: i32| (c as u32 >> 24) as f32 / 255.0;
    // Its glow as the app's look has it: Liquid glow's own (1), as the look gives a liquid not
    // mixed (0 left the goo's whole liquid glow out: Swipely 2026-12-15, a grey dot).
    p.base = match host {
        // The app's settings: Base liquid's colour, dye and glow.
        Some(h) => h.base_bucket(),
        None => Bucket {
            colour: rgb(p.base_color),
            dye: alpha(p.base_color),
            glow: 1.0,
        },
    };
    p.bucket_count = 0;
    p.pour_from = 0;
    (p.pour_x, p.pour_y) = (0.0, 0.0);
    let pour = if p.ink_color != 0 {
        (p.look.ink.clamp(0.0, 1.0) * alpha(p.ink_color), p.ink_color)
    } else {
        (1.0, p.base_color)
    };
    let a = (pour.0 * 255.0).round() as u32;
    p.ink_color = if a == 0 {
        0
    } else {
        ((a << 24) | (pour.1 as u32 & 0xFF_FFFF)) as i32
    };
}

impl Fluid {
    fn f(&self, i: usize) -> f32 {
        // SAFETY: `buf` holds SIZE slots (checked by `bind`), kept alive by the Java object.
        unsafe { (self.buf.add(4 * i) as *const f32).read_unaligned() }
    }
    fn i(&self, i: usize) -> i32 {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *const i32).read_unaligned() }
    }
    fn put_f(&self, i: usize, v: f32) {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *mut f32).write_unaligned(v) }
    }
    fn put_i(&self, i: usize, v: i32) {
        // SAFETY: as in `f`.
        unsafe { (self.buf.add(4 * i) as *mut i32).write_unaligned(v) }
    }

    /// The icons lying on the liquid.
    fn icons(&self) -> Vec<Icon> {
        let n = (self.i(ICON_N).max(0) as usize).min(ICONS_MAX);
        (0..n)
            .map(|k| Icon {
                x: self.f(ICONS + 4 * k),
                y: self.f(ICONS + 4 * k + 1),
                r: self.f(ICONS + 4 * k + 2),
                mask: self.i(ICONS + 4 * k + 3),
            })
            .filter(|c| c.x.is_finite() && c.y.is_finite() && c.r > 0.0)
            .collect()
    }

    fn read_input(&mut self) {
        let mut p = std::mem::take(&mut self.input);
        p.cx = self.f(CX);
        p.cy = self.f(CX + 1);
        p.r = self.f(CX + 2);
        p.shape = self.i(CX + 3);
        p.squash = self.f(CX + 4);
        p.angle = self.f(CX + 5);
        let l = &mut p.look;
        let lf = |k: usize| self.f(LOOK + k);
        l.density = lf(0);
        l.brightness = lf(1);
        l.size = lf(2);
        l.twinkle = lf(3);
        l.ink = lf(4);
        l.ink_pour = lf(5);
        l.ink_diffusion = lf(6);
        l.flake_gloss = lf(7);
        l.flake_reflect = lf(8);
        l.flake_glow = lf(9);
        l.half_x = lf(10);
        l.half_y = lf(11);
        l.half_z = lf(12);
        l.pearl = lf(13);
        l.surface_from_liquid = lf(14);
        l.compress = lf(15);
        l.see_through = lf(16);
        l.depth_glow = self.i(LOOK + 17) != 0;
        l.flow_glow = self.i(LOOK + 18) != 0;
        l.flow_clear = self.i(LOOK + 19) != 0;
        l.cloud = lf(20);
        let m = &mut l.motion;
        let mf = |k: usize| self.f(MOTION + k);
        m.slosh = mf(0);
        m.settle_ms = mf(1);
        m.curve = mf(2);
        m.inertia_ms = mf(3);
        m.drift = mf(4);
        m.turbulence = mf(5);
        m.finer = mf(6);
        m.drive = mf(7);
        m.squash = mf(8);
        p.part_n = (self.i(PART_N).max(0) as usize).min(FluidCore::PARTS);
        for k in 0..FluidCore::PARTS * 6 {
            p.parts[k] = self.f(PARTS + k);
        }
        p.base_color = self.i(BASE);
        p.ink_color = self.i(BASE + 1);
        p.sparkles = self.f(BASE + 2);
        p.finger_x = self.f(BASE + 3);
        p.finger_y = self.f(BASE + 4);
        p.finger_vx = self.f(BASE + 5);
        p.finger_vy = self.f(BASE + 6);
        p.body_vx = self.f(BASE + 7);
        p.body_vy = self.f(BASE + 8);
        for k in 0..FluidInput::TICKS {
            p.tick_ax[k] = self.f(TICK_AX + k);
            p.tick_ay[k] = self.f(TICK_AY + k);
        }
        p.tick_n = (self.i(TICK_N).max(0) as usize).min(FluidInput::TICKS);
        p.drift_x = self.f(TICK_N + 1);
        p.drift_y = self.f(TICK_N + 2);
        p.drift_way = self.f(TICK_N + 3);
        p.dt = self.f(TICK_N + 4);
        p.slow = self.f(TICK_N + 5);
        p.cells = self.i(TICK_N + 6);
        p.fresh = self.i(TICK_N + 7) != 0;
        p.forget = self.i(TICK_N + 8) != 0;
        for k in 0..4 {
            p.rim[k] = self.f(RIM + k);
        }
        p.want_push = self.i(RIM + 4) != 0;
        self.input = p;
    }

    /// Writes `input` into the buffer: `bind` starts it at `FluidInput`'s defaults.
    fn write_input(&self) {
        let p = &self.input;
        let l = &p.look;
        let m = &l.motion;
        let f = [p.cx, p.cy, p.r];
        for (k, v) in f.iter().enumerate() {
            self.put_f(CX + k, *v);
        }
        self.put_i(CX + 3, p.shape);
        self.put_f(CX + 4, p.squash);
        self.put_f(CX + 5, p.angle);
        let look = [
            l.density,
            l.brightness,
            l.size,
            l.twinkle,
            l.ink,
            l.ink_pour,
            l.ink_diffusion,
            l.flake_gloss,
            l.flake_reflect,
            l.flake_glow,
            l.half_x,
            l.half_y,
            l.half_z,
            l.pearl,
            l.surface_from_liquid,
            l.compress,
            l.see_through,
        ];
        for (k, v) in look.iter().enumerate() {
            self.put_f(LOOK + k, *v);
        }
        self.put_i(LOOK + 17, l.depth_glow as i32);
        self.put_i(LOOK + 18, l.flow_glow as i32);
        self.put_i(LOOK + 19, l.flow_clear as i32);
        self.put_f(LOOK + 20, l.cloud);
        let motion = [
            m.slosh,
            m.settle_ms,
            m.curve,
            m.inertia_ms,
            m.drift,
            m.turbulence,
            m.finer,
            m.drive,
            m.squash,
        ];
        for (k, v) in motion.iter().enumerate() {
            self.put_f(MOTION + k, *v);
        }
        self.put_i(PART_N, p.part_n as i32);
        for k in 0..FluidCore::PARTS * 6 {
            self.put_f(PARTS + k, p.parts[k]);
        }
        self.put_i(BASE, p.base_color);
        self.put_i(BASE + 1, p.ink_color);
        let rest = [
            p.sparkles,
            p.finger_x,
            p.finger_y,
            p.finger_vx,
            p.finger_vy,
            p.body_vx,
            p.body_vy,
        ];
        for (k, v) in rest.iter().enumerate() {
            self.put_f(BASE + 2 + k, *v);
        }
        for k in 0..FluidInput::TICKS {
            self.put_f(TICK_AX + k, p.tick_ax[k]);
            self.put_f(TICK_AY + k, p.tick_ay[k]);
        }
        self.put_i(TICK_N, p.tick_n as i32);
        let rest = [p.drift_x, p.drift_y, p.drift_way, p.dt, p.slow];
        for (k, v) in rest.iter().enumerate() {
            self.put_f(TICK_N + 1 + k, *v);
        }
        self.put_i(TICK_N + 6, p.cells);
        self.put_i(TICK_N + 7, p.fresh as i32);
        self.put_i(TICK_N + 8, p.forget as i32);
        for k in 0..4 {
            self.put_f(RIM + k, p.rim[k]);
        }
        self.put_i(RIM + 4, p.want_push as i32);
        self.put_f(DENSITY, 1.0);
    }

    fn write_output(&self) {
        let o = &self.out;
        let s = [
            o.ink_unrest,
            o.reach,
            o.top,
            o.swirl,
            o.flow_x,
            o.flow_y,
            o.core_x,
            o.core_y,
            o.kinetic,
            o.curl,
            o.shear,
        ];
        for (k, v) in s.iter().enumerate() {
            self.put_f(OUT + k, *v);
        }
        for k in 0..6 {
            self.put_f(OUT + 11 + k, o.push[k]);
        }
        self.put_i(OUT + 17, o.cells);
        let drawn = (o.glints_drawn as i32)
            | (o.height_drawn as i32) << 1
            | (o.liquid_drawn as i32) << 2
            | (o.ink_drawn as i32) << 3;
        self.put_i(OUT + 18, drawn);
        self.put_i(OUT + 19, o.glint_n as i32);
        self.put_i(OUT + 20, o.wall_n as i32);
        for k in 0..FluidCore::GLINT_EV * 2 {
            self.put_f(OUT + 21 + k, o.glint_ev[k]);
            self.put_f(OUT + 33 + k, o.wall_ev[k]);
        }
        if let Some(host) = self.host.as_deref() {
            let st = host.slosh();
            let surface = [
                st.time,
                st.offset_x,
                st.offset_y,
                st.warp,
                st.zoom,
                st.clock,
                st.m00,
                st.m01,
                st.m10,
                st.m11,
                st.w1x,
                st.w1y,
                st.w2x,
                st.w2y,
            ];
            for (k, v) in surface.iter().enumerate() {
                self.put_f(SURFACE + k, *v);
            }
        }
        let w = (o
            .cells
            .clamp(FluidCore::MIN_N as i32, FluidCore::MAX_N as i32) as usize
            + 2)
        .min(FluidCore::MAX_W);
        let mut at = MAPS;
        for (map, drawn, size) in [
            (&o.glints, o.glints_drawn, o.glints.len()),
            (&o.height, o.height_drawn, w * w),
            (&o.liquid, o.liquid_drawn, w * w),
            (&o.ink, o.ink_drawn, w * w),
        ] {
            if drawn {
                // SAFETY: as in `f`; the maps' region holds MAP_SLOTS slots.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        map.as_ptr() as *const u8,
                        self.buf.add(4 * at),
                        4 * size,
                    )
                };
            }
            at += map.len();
        }
        self.write_dip();
    }
}

impl Fluid {
    /// The icons' dip ([`DIP`]), when it is new.
    fn write_dip(&self) {
        let d = &self.shallows.dip;
        if self.i(DIP) != d.version {
            let (version, cols, rows) = (d.version, d.cols, d.rows);
            let head = [d.x0, d.y0, d.step];
            let shoal = d.shoal;
            let px: Vec<i32> = d
                .cover
                .iter()
                .map(|c| {
                    let v = (c.clamp(0.0, 1.0) * 255.0).round() as i32;
                    (0xFF << 24) | (v << 16) | (v << 8) | v
                })
                .collect();
            for (k, v) in px.into_iter().enumerate() {
                self.put_i(DIP + DIP_HEAD + k, v);
            }
            for (k, v) in head.into_iter().enumerate() {
                self.put_f(DIP + 1 + k, v);
            }
            self.put_i(DIP + 4, cols as i32);
            self.put_i(DIP + 5, rows as i32);
            self.put_f(DIP + 6, shoal);
            self.put_i(DIP, version);
        }
    }
}

pub fn fluid_step(h: jlong) {
    if let Some(t) = obj::<Fluid>(h) {
        t.step();
    }
}

/// The liquid moved on the graphics chip from now on: its device made on a thread of its own
/// (the first step waits for it). Once is enough.
pub extern "system" fn fluid_chip(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = obj::<Fluid>(h) {
        t.start_chip();
    }
}

impl Fluid {
    fn start_chip(&mut self) {
        if self.chip.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("gel-fluid-chip".into())
            .spawn(move || {
                let _ = tx.send(OnChip::ready());
            });
        self.chip = Some(match spawned {
            Ok(_) => Chip::Coming(rx),
            Err(e) => Chip::Failed(format!("thread: {e}")),
        });
    }

    /// The input as the app's settings have it ([`engine::host::Host::settled`]), once given.
    fn settle(&mut self, px_per_dp: f32) {
        let Some(host) = self.host.as_deref_mut() else {
            return;
        };
        let dp = self.input.r / px_per_dp.max(1e-3);
        let mm = dp.max(1e-3) * engine::material::MM_PER_DIP;
        // The app's own share of the sparkles (its frame budget) is kept.
        let sparkles = self.input.sparkles;
        host.settled(&mut self.input, 1.0, mm);
        self.input.sparkles = sparkles;
    }

    fn step(&mut self) {
        if self.buf.is_null() {
            return;
        }
        self.read_input();
        let px_per_dp = self.f(DENSITY);
        let icons = self.icons();
        self.push(px_per_dp);
        self.settle(px_per_dp);
        if let Some(chip) = &mut self.chip {
            if let Some(c) = chip.get() {
                let mut i = self.input.clone();
                on_chip(&mut i, self.host.as_deref());
                self.shallows.lay(&mut i, &icons, &self.masks, px_per_dp);
                c.liquid.set_px_per_dp(px_per_dp);
                let stepped =
                    c.liquid
                        .step_out(&c.device, &c.queue, &i, &self.layer, &mut self.out);
                c.error = stepped.err();
                c.steps += 1;
            }
        } else {
            self.core.step(&self.input, &mut self.out);
        }
        if let Some(host) = self.host.as_deref_mut() {
            host.measured(&self.out);
        }
        self.write_output();
    }

    /// What moves the liquid, as the engine pushes every app's ([`engine::host::Host::push`], as
    /// Oryx's): its surface's drift and swirls, the finger and the dot's body (its own speed and
    /// speeding up, the app's: how the goo moves is its own), and the surface motion, once the
    /// settings are given. Whether to measure the rim's push stays the app's.
    fn push(&mut self, px_per_dp: f32) {
        let Some(host) = self.host.as_deref_mut() else {
            return;
        };
        let p = &mut self.input;
        let r = (host.ripple_asked() * px_per_dp.max(1e-3)).clamp(0.5, p.r.max(0.5));
        let ticks: Vec<(f32, f32)> = (0..p.tick_n.min(FluidInput::TICKS))
            .map(|k| (p.tick_ax[k], p.tick_ay[k]))
            .collect();
        let body = engine::pushes::Body {
            vx: p.body_vx,
            vy: p.body_vy,
            ticks: &ticks,
        };
        let finger =
            (p.finger_x.is_finite() && p.finger_y.is_finite()).then_some(engine::pushes::Finger {
                x: p.finger_x - p.cx,
                y: p.finger_y - p.cy,
                vx: p.finger_vx,
                vy: p.finger_vy,
            });
        let (dt, want_push) = (p.dt, p.want_push);
        host.push(dt, r, Some(body), finger, p);
        p.want_push = want_push;
    }
}

/// The app's Liquid settings (`GelChip.settings`' values, in their order): the layer the
/// chip's liquid is (Viscosity, Flow, Depth, Gravity, Turbulence, Backscatter). False: not
/// those settings.
pub extern "system" fn fluid_values(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    vals: JFloatArray,
) -> jboolean {
    let Some(t) = obj::<Fluid>(h) else { return 0 };
    let mut host = engine::host::Host::default();
    let n = env.get_array_length(&vals).unwrap_or(0) as usize;
    if n != host.vals.len() {
        return 0;
    }
    let mut v = vec![0f32; n];
    if env.get_float_array_region(&vals, 0, &mut v).is_err() {
        return 0;
    }
    t.shallows = Shallows::of(Some(&v));
    host.vals = v;
    host.gpu = true;
    t.layer = host.layer();
    t.host = Some(Box::new(host));
    1
}

/// The look's uniforms as the settings `vals` (the engine's, in their order) make them
/// ([`engine::host::Host::uniforms`], the same Oryx's goo is drawn with): four floats each for
/// the uniforms named in `names` (comma between), in that order; null when `vals` aren't the
/// settings, then three more: the water's colour and dye (r, g, b, dye), the skin's glow
/// (strength, thickness as a share of a shape's half width, clarity, 0) and its colour (r, g,
/// b, 1).
/// `surfF` is (0, 0) when the settings ring the surface round a finger. Only what the settings
/// say: where the dot is, the finger and the surface's drift (the step's, [`SURFACE`]) are not
/// here. They change only with the settings: work them out once for each.
pub extern "system" fn fluid_look(
    mut env: JNIEnv,
    _c: JClass,
    vals: JFloatArray,
    names: JString,
) -> jfloatArray {
    let null = std::ptr::null_mut();
    let mut host = engine::host::Host::default();
    let n = env.get_array_length(&vals).unwrap_or(0) as usize;
    if n != host.vals.len()
        || env
            .get_float_array_region(&vals, 0, &mut host.vals)
            .is_err()
    {
        return null;
    }
    let Ok(names) = env.get_string(&names) else {
        return null;
    };
    let names: String = names.into();
    let names: Vec<&str> = names
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let v = look_of(host, &names);
    let Ok(out) = env.new_float_array(v.len() as i32) else {
        return null;
    };
    if env.set_float_array_region(&out, 0, &v).is_err() {
        return null;
    }
    out.into_raw()
}

/// [`fluid_look`]'s uniforms, from `host`'s settings.
fn look_of(mut host: engine::host::Host, names: &[&str]) -> Vec<f32> {
    host.gpu = true;
    let mut i = FluidInput::default();
    host.settled(&mut i, 1.0, 1.0);
    *host.input_mut() = i;
    let shape = engine::host::Shape {
        cx: 0.0,
        cy: 0.0,
        hx: 1.0,
        hy: 1.0,
        rc: 1.0,
    };
    // A finger at the shape's middle: `surfF` is (0, 0) where the settings ring the surface round
    // the finger, far off where they don't; the app puts its finger there.
    let at = engine::host::Shown {
        pointer: Some((0.0, 0.0)),
        ..Default::default()
    };
    let mut v = Vec::new();
    host.uniforms(names, &shape, &at, &mut v);
    v.truncate(4 * names.len());
    // The goo's own: the water's colour and dye, the skin's glow (its strength and thickness, a
    // share of the shape's half width, none: 0; and its clarity) and the glow's colour, as
    // Oryx's goo takes them.
    let body = host.body();
    let fx = host.skin_glow();
    let inner = if fx.strength > 0.0 {
        fx.thickness.max(engine::frame::glow::MIN_SHELL)
    } else {
        0.0
    };
    let e = engine::host::EMISSION;
    v.extend_from_slice(&[body[0], body[1], body[2], host.dye()]);
    v.extend_from_slice(&[
        if inner > 0.0 { fx.strength } else { 0.0 },
        inner,
        fx.clarity,
        0.0,
    ]);
    v.extend_from_slice(&[e, e, e, 1.0]);
    v
}

/// Icon `id`'s outline (`size` × `size` spots of its picture's alpha, 0..255, row by row): the
/// water over it stands shallow in its shape ([`Shallows::lay`]). Kept until the liquid goes.
pub extern "system" fn fluid_icon_mask(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    id: jint,
    size: jint,
    alpha: JByteArray,
) {
    let Some(t) = obj::<Fluid>(h) else { return };
    let size = size.max(0) as usize;
    let mut a = vec![0i8; size * size];
    let n = env.get_array_length(&alpha).unwrap_or(0) as usize;
    if id == 0 || size < 2 || n != a.len() || env.get_byte_array_region(&alpha, 0, &mut a).is_err()
    {
        return;
    }
    let alpha = a.iter().map(|&v| f32::from(v as u8) / 255.0).collect();
    t.masks.insert(id, Mask { size, alpha });
}

/// Where the liquid runs and how it does, for the app's recorder.
pub extern "system" fn fluid_status(env: JNIEnv, _c: JClass, h: jlong) -> jstring {
    let text = match obj::<Fluid>(h).map(|t| &t.chip) {
        None | Some(None) => "processor".to_string(),
        Some(Some(Chip::Coming(_))) => "graphics chip being made ready".to_string(),
        Some(Some(Chip::Failed(e))) => format!("graphics chip failed: {e}"),
        Some(Some(Chip::Ready(c))) => {
            let g = c.liquid.grid();
            let mut s = format!(
                "graphics chip: {} steps, {}x{} cells, {} compiled",
                c.steps,
                g[2],
                g[3],
                c.liquid.compiled()
            );
            if let Some(e) = &c.error {
                s += &format!(", error: {e}");
            }
            if let Ok(r) = c.refused.lock() {
                for e in r.iter() {
                    s += &format!(", refused: {}", e.replace('\n', " "));
                }
            }
            s
        }
    };
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

pub fn fluid_sparkles(h: jlong) -> jint {
    obj::<Fluid>(h).map_or(0, |t| match &t.chip {
        Some(Chip::Ready(c)) => c.liquid.sparkle_count() as jint,
        _ => t.core.sparkle_count() as jint,
    })
}

pub extern "system" fn fluid_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Fluid {
        core: FluidCore::new(),
        input: FluidInput::default(),
        out: FluidOutput::default(),
        buf: std::ptr::null_mut(),
        chip: None,
        layer: swipely_layer(),
        shallows: Shallows::of(None),
        masks: HashMap::new(),
        host: None,
    })
}

pub extern "system" fn fluid_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Fluid>(h)
}

pub extern "system" fn fluid_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<Fluid>(h) else { return 0 };
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < SIZE * 4 {
        return 0;
    }
    t.buf = ptr;
    t.write_input();
    1
}

/// The icon mask ([`FluidCore::MASK_N`] square), or none (null).
pub extern "system" fn fluid_region(env: JNIEnv, _c: JClass, h: jlong, mask: JBooleanArray) {
    let Some(t) = obj::<Fluid>(h) else { return };
    if mask.is_null() {
        t.input.region = None;
        return;
    }
    let n = FluidCore::MASK_N * FluidCore::MASK_N;
    let mut v = vec![0u8; n];
    if env
        .get_array_length(&mask)
        .map_or(true, |l| l as usize != n)
        || env.get_boolean_array_region(&mask, 0, &mut v).is_err()
    {
        t.input.region = None;
        return;
    }
    t.input.region = Some(Arc::new(v.into_iter().map(|b| b != 0).collect()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dots_liquid_on_the_graphics_chip_fills_the_apps_buffer_as_the_processors_did() {
        // Swipely 2026-12-15: its goo dot keeps its own look; only its liquid moves on the chip.
        let mut words = vec![0u32; SIZE];
        let mut t = Fluid {
            core: FluidCore::new(),
            input: FluidInput::default(),
            out: FluidOutput::default(),
            buf: words.as_mut_ptr() as *mut u8,
            chip: None,
            layer: swipely_layer(),
            shallows: Shallows::of(None),
            masks: HashMap::new(),
            host: None,
        };
        t.input.cx = 100.0;
        t.input.cy = 100.0;
        t.input.r = 30.0;
        t.input.cells = 24;
        t.input.dt = 1.0 / 60.0;
        t.input.sparkles = 1.0;
        t.input.base_color = 0xCC_20_80_F0u32 as i32;
        t.input.look.ink = 1.0;
        t.input.look.brightness = 1.0;
        t.write_input();
        t.start_chip();
        for _ in 0..10 {
            t.step();
        }
        let Some(Chip::Ready(c)) = &t.chip else {
            panic!("the chip's liquid made");
        };
        assert_eq!(c.error, None);
        assert_eq!(c.steps, 10);
        assert_eq!(t.i(OUT + 17), 24, "its cells");
        let drawn = t.i(OUT + 18);
        assert_eq!(drawn, 0b1111, "every map drawn");
        let w = 26;
        let ink = |k: usize| t.i(MAPS + FluidCore::G * FluidCore::G + 2 * MW + k) as u32;
        let mid = ink(13 * w + 13);
        assert_eq!(
            mid >> 24,
            0xCC,
            "the base liquid's dye, its alpha: {mid:08x}"
        );
        assert!(
            (((mid >> 16) & 0xFF) as i32 - 0x20).abs() <= 2
                && ((mid & 0xFF) as i32 - 0xF0).abs() <= 2,
            "its colour, straight: {mid:08x}"
        );
        assert!(fluid_sparkles_of(&t) > 0, "sparkles carried");
        let liquid = t.i(MAPS + FluidCore::G * FluidCore::G + MW + 13 * w + 13) as u32;
        assert_eq!(
            liquid & 0xFF,
            0x40,
            "the flow map's blue: it glows as the look's own liquid glow (1, a quarter): {liquid:08x}"
        );
    }

    /// A Swipely dot (`r` px round, `n` cells, 2.975 px a dp) with Text depth 0.5 and the swipely
    /// profile's other settings, `settings` over them, stepped on the chip with `icons` (x, y, r
    /// px, outline id) lying on it, outlines `masks` (id, size, alpha): the buffer after `steps`.
    fn dot_with(
        icons: &[[f32; 4]],
        masks: &[(i32, usize, Vec<u8>)],
        settings: &[(&str, f32)],
        steps: usize,
    ) -> (Fluid, Vec<u32>) {
        let mut words = vec![0u32; SIZE];
        let mut vals = engine::host::profile::values("swipely").unwrap();
        for &(name, v) in [("shallow", 0.5)].iter().chain(settings) {
            let k = engine::host::settings::SETTINGS
                .iter()
                .position(|s| s.name == name)
                .unwrap();
            vals[k] = v;
        }
        let mut t = Fluid {
            core: FluidCore::new(),
            input: FluidInput::default(),
            out: FluidOutput::default(),
            buf: words.as_mut_ptr() as *mut u8,
            chip: None,
            layer: swipely_layer(),
            shallows: Shallows::of(Some(&vals)),
            masks: HashMap::new(),
            host: None,
        };
        t.input.cx = 100.0;
        t.input.cy = 100.0;
        t.input.r = 70.0;
        t.input.cells = 48;
        t.input.dt = 1.0 / 60.0;
        t.input.base_color = 0xCC_20_80_F0u32 as i32;
        t.input.look.ink = 1.0;
        t.input.look.brightness = 1.0;
        t.write_input();
        t.put_f(DENSITY, 2.975);
        for (id, size, a) in masks {
            t.masks.insert(
                *id,
                Mask {
                    size: *size,
                    alpha: a.iter().map(|&v| f32::from(v) / 255.0).collect(),
                },
            );
        }
        t.put_i(ICON_N, icons.len() as i32);
        for (k, c) in icons.iter().enumerate() {
            for (j, v) in c[..3].iter().enumerate() {
                t.put_f(ICONS + 4 * k + j, *v);
            }
            t.put_i(ICONS + 4 * k + 3, c[3] as i32);
        }
        t.start_chip();
        for _ in 0..steps {
            t.step();
        }
        (t, words)
    }

    /// How far the dip takes the water down at (`x`, `y`) px, 0 to 255, as the app reads it; 0
    /// off the dip.
    fn dip_at(t: &Fluid, x: f32, y: f32) -> u32 {
        let (cols, rows) = (t.i(DIP + 4) as f32, t.i(DIP + 5) as f32);
        let (i, j) = (
            ((x - t.f(DIP + 1)) / t.f(DIP + 3)).floor(),
            ((y - t.f(DIP + 2)) / t.f(DIP + 3)).floor(),
        );
        if i < 0.0 || j < 0.0 || i >= cols || j >= rows {
            return 0;
        }
        t.i(DIP + DIP_HEAD + j as usize * cols as usize + i as usize) as u32 & 0xFF
    }

    /// A round picture `n` spots square, its alpha 255 within `r` spots of the middle.
    fn round_picture(n: usize, r: f32) -> Vec<u8> {
        (0..n * n)
            .map(|k| {
                let (x, y) = (
                    (k % n) as f32 - (n as f32 - 1.0) / 2.0,
                    (k / n) as f32 - (n as f32 - 1.0) / 2.0,
                );
                if x.hypot(y) < r {
                    255
                } else {
                    0
                }
            })
            .collect()
    }

    #[test]
    fn an_icon_makes_a_dip_for_the_look_and_leaves_the_liquid_as_it_was() {
        // Olex 2026-12-16 on build 615: "Icon - shallow, transition smooth, everything smooth";
        // "icon is basically a dip in liquid, and dip could be created using sdf mask". The
        // liquid's grid is far coarser than an icon's edge: a floor under the liquid came out
        // stepped and rough however smooth its cover. The dip goes to the look instead, to draw
        // at every pixel, and the liquid moves as it would with no icon on it.
        let (bare, _wb) = dot_with(&[], &[], &[], 40);
        let (t, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &[], 40);
        assert_eq!(
            bare.out.height, t.out.height,
            "the liquid is the same with the icon on it"
        );
        assert_eq!(bare.i(DIP + 4), 0, "no icon, no dip");
        assert!(t.i(DIP) > 0, "the dip is handed over");
        assert!(
            (t.f(DIP + 6) - 0.5).abs() < 1e-6,
            "Text depth 0.5: half as deep, {}",
            t.f(DIP + 6)
        );
        assert_eq!(
            dip_at(&t, 100.0, 100.0),
            255,
            "all the way down over the icon"
        );
        assert_eq!(
            dip_at(&t, 100.0 + 70.0, 100.0),
            0,
            "none past its soft edge (24 px past its 24)"
        );
    }

    #[test]
    fn an_icons_dip_eases_back_to_full_depth_smoothly_over_its_soft_edge() {
        // Olex 2026-12-16: "why depth transition is not gradual?" ... "transition smooth,
        // everything smooth". From the icon's edge the dip eases off over Edge softness (the
        // icon's radius at 1), spot by spot, with no step anywhere.
        let (t, _w) = dot_with(
            &[[100.0, 100.0, 24.0, 7.0]],
            &[(7, 32, round_picture(32, 14.0))],
            &[
                ("shallow_grow", 0.0),
                ("shallow_shrink", 0.0),
                ("shallow_soft", 1.0),
            ],
            2,
        );
        let step = t.f(DIP + 3);
        assert!(
            step <= 2.0,
            "spots {step} px apart: finer than the liquid's cells"
        );
        let along: Vec<u32> = (0..(60.0 / step) as usize)
            .map(|k| dip_at(&t, 100.0 + k as f32 * step, 100.0))
            .collect();
        eprintln!("dip along the middle: {along:?}");
        let easing = along.iter().filter(|&&v| v > 0 && v < 255).count() as f32 * step;
        assert!(
            easing >= 20.0,
            "it eases off over {easing} px, not 24 (the icon's radius)"
        );
        // Its steepest a smoothstep's (1.5 times the mean) over 24 px, a spot at a time.
        let most = (1.6 * 255.0 / 24.0 * step).ceil() as u32;
        for w in along.windows(2) {
            assert!(w[1] <= w[0], "it only lessens outward: {along:?}");
            assert!(w[0] - w[1] <= most, "no step over {most}: {along:?}");
        }
    }

    #[test]
    fn a_round_icons_dip_is_as_round_as_it_with_no_grid_in_it() {
        // Olex 2026-12-16 on build 616: "This SDF is drawn like grid?" Its distances were measured
        // to the outline's crossings alone, rippling once a spot. Round an icon's middle, every
        // way, the dip's distance is the same, at its edge and well out in its soft edge alike.
        // A round picture as an app draws one, its edge smoothed (32 spots, as Swipely's).
        let mask = Mask {
            size: 32,
            alpha: (0..32 * 32)
                .map(|k| {
                    let (x, y) = ((k % 32) as f32 - 15.5, (k / 32) as f32 - 15.5);
                    (14.0 - x.hypot(y) + 0.5).clamp(0.0, 1.0)
                })
                .collect(),
        };
        let r = 65.0;
        let made = std::time::Instant::now();
        let z = Zone::of(Some(&mask), r, 18.0, 12.0, r);
        eprintln!("worked out in {:?}", made.elapsed());
        for at in [60.0f32, 75.0, 95.0, 115.0] {
            let d: Vec<f32> = (0..720)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::PI / 360.0;
                    z.distance(at * a.cos(), at * a.sin())
                })
                .collect();
            let (lo, hi) = d
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
            eprintln!("{at} px out: {lo:.2} to {hi:.2}");
            assert!(
                hi - lo < 1.5,
                "{at} px from the middle the distance runs {lo} to {hi}"
            );
            // Ripple: how far it wanders from its neighbours' mean, a spot or so around.
            let most = (0..720)
                .map(|k| (d[k] - 0.5 * (d[(k + 719) % 720] + d[(k + 1) % 720])).abs())
                .fold(0.0, f32::max);
            assert!(most < 0.05, "{at} px out it ripples {most} px");
        }
    }

    #[test]
    fn with_no_soft_edge_an_icons_dip_ends_in_a_clean_line_a_px_wide() {
        // Olex 2026-12-16 on build 616: "still a bit rough when using no smooth edges": the
        // edge was a zone's spot wide (about 4 px), its stairs showing. Every way round the
        // icon it now ends within a px or two, at the same distance.
        let (t, _w) = dot_with(
            &[[100.0, 100.0, 24.0, 0.0]],
            &[],
            &[
                ("shallow_grow", 0.0),
                ("shallow_shrink", 0.0),
                ("shallow_soft", 0.0),
            ],
            2,
        );
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::PI / 8.0;
            let along: Vec<u32> = (0..80)
                .map(|s| {
                    let d = 15.0 + s as f32 * 0.25;
                    dip_at(&t, 100.0 + d * a.cos(), 100.0 + d * a.sin())
                })
                .collect();
            let between = along.iter().filter(|&&v| v > 5 && v < 250).count() as f32 * 0.25;
            let end = along.iter().position(|&v| v < 128).unwrap() as f32 * 0.25 + 15.0;
            assert!(
                between <= 2.5,
                "its edge {between} px wide {k}/16 of the way round: {along:?}"
            );
            assert!(
                (end - 24.0).abs() < 1.0,
                "it ends {end} px out {k}/16 of the way round"
            );
        }
    }

    #[test]
    fn an_icons_dip_takes_its_pictures_shape_with_its_holes_closed() {
        // Olex 2026-12-16: "each icon, use sdf math and grow, holes will naturally close and we
        // will get clean depth mask with shape of an icon ... then we want to shrink it". A ring:
        // its hole closes, its outline stays where the picture's was.
        let n = 32;
        let ring: Vec<u8> = (0..n * n)
            .map(|k| {
                let (x, y) = ((k % n) as f32 - 15.5, (k / n) as f32 - 15.5);
                let d = x.hypot(y);
                if (6.0..14.0).contains(&d) {
                    255
                } else {
                    0
                }
            })
            .collect();
        let (t, _w) = dot_with(
            &[[100.0, 100.0, 32.0, 7.0]],
            &[(7, n, ring)],
            &[
                ("shallow_grow", 4.0),
                ("shallow_shrink", 4.0),
                ("shallow_soft", 0.0),
            ],
            2,
        );
        assert_eq!(dip_at(&t, 100.0, 100.0), 255, "the hole is closed");
        assert_eq!(dip_at(&t, 100.0 + 24.0, 100.0), 255, "on the ring");
        assert_eq!(dip_at(&t, 100.0 + 32.0, 100.0), 0, "past its outline");
    }

    #[test]
    fn an_icons_dip_moves_to_another_at_once_and_is_worked_out_only_when_it_changes() {
        // Olex 2026-12-16: shallows "applied right away without any easing", and "this must be
        // done once right, so that its not heavy".
        let (mut t, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &[], 2);
        let first = t.i(DIP);
        t.step();
        t.step();
        assert_eq!(t.i(DIP), first, "the same icon: not worked out again");
        t.put_f(ICONS, 130.0);
        t.step();
        assert!(t.i(DIP) != first, "a new place: a new dip");
        assert_eq!(
            dip_at(&t, 130.0, 100.0),
            255,
            "at once over the icon's new place"
        );
        assert_eq!(
            dip_at(&t, 100.0 - 40.0, 100.0),
            0,
            "and gone from its old one"
        );
        t.put_i(ICON_N, 0);
        t.step();
        assert_eq!(t.i(DIP + 4), 0, "no icon, no dip");
    }

    #[test]
    fn an_icons_zone_grown_then_shrunk_closes_its_holes_and_keeps_its_shape() {
        // Olex 2026-12-16: "each icon, use sdf math and grow, holes will naturally close and
        // we will get clean depth mask with shape of an icon ... instead of margin we want to
        // grow it, it will merge, and then we want to shrink it, and it will shrink without
        // holes because its already closed them". A ring 32 spots across (its hole 10 spots
        // round, the icon 32 px round: a spot 2 px): its own zone has the hole; grown 12 px
        // and shrunk 12 px the hole is closed and the ring's outer edge stays where it was;
        // shrunk less, a margin is left round it.
        let n = 32;
        let ring: Vec<f32> = (0..n * n)
            .map(|k| {
                let (x, y) = ((k % n) as f32 - 15.5, (k / n) as f32 - 15.5);
                let d = x.hypot(y);
                if (5.0..14.0).contains(&d) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        let m = Mask {
            size: n,
            alpha: ring,
        };
        let own = Zone::of(Some(&m), 32.0, 0.0, 0.0, 0.0);
        assert!(
            own.distance(0.0, 0.0) > 5.0,
            "the ring's own hole: {}",
            own.distance(0.0, 0.0)
        );
        let closed = Zone::of(Some(&m), 32.0, 12.0, 12.0, 0.0);
        assert!(
            closed.distance(0.0, 0.0) < -10.0,
            "grown and shrunk, the hole is closed: {}",
            closed.distance(0.0, 0.0)
        );
        // The outer edge: 14 spots of 2 px from the middle.
        for a in [0.0f32, 0.7, 2.1, 3.9] {
            let (x, y) = (28.0 * a.cos(), 28.0 * a.sin());
            assert!(
                (closed.distance(x, y) - own.distance(x, y)).abs() < 1.5,
                "the outer edge stays: {} against {} at {a}",
                closed.distance(x, y),
                own.distance(x, y)
            );
        }
        let margin = Zone::of(Some(&m), 32.0, 12.0, 4.0, 0.0);
        assert!(
            (margin.distance(28.0, 0.0) + 8.0).abs() < 1.5,
            "grown 8 px more than shrunk: the edge 8 px further out: {}",
            margin.distance(28.0, 0.0)
        );
        // Two zones melt where they meet, round: a smooth minimum is never more than the
        // plain one, and rounds the join by up to a quarter of its reach.
        assert_eq!(smooth_min(3.0, 30.0, 4.0), 3.0);
        assert!((smooth_min(2.0, 2.0, 4.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_apps_settings_make_its_liquid_and_its_look() {
        // Olex 2026-12-16: "align all swipely settings to our new engine ... get rid of
        // incompatible parameters, and just follow coherent pathway". Once the app gives its
        // settings, they are the liquid's base colour, sparkles and pouring, whatever the app's
        // own input said, and the look's uniforms come from them as Oryx's do.
        let mut words = vec![0u32; SIZE];
        let mut vals = engine::host::profile::values("swipely").unwrap();
        let set = |vals: &mut Vec<f32>, name: &str, v: f32| {
            let k = engine::host::settings::SETTINGS
                .iter()
                .position(|s| s.name == name)
                .unwrap();
            vals[k] = v;
        };
        set(&mut vals, "liquid_hue", 120.0);
        set(&mut vals, "liquid_saturation", 1.0);
        set(&mut vals, "liquid_dye", 100.0);
        set(&mut vals, "sparkles", 0.25);
        set(&mut vals, "ink_spread", 2.0);
        set(&mut vals, "glow_depth", 0.3);
        let mut t = Fluid {
            core: FluidCore::new(),
            input: FluidInput::default(),
            out: FluidOutput::default(),
            buf: words.as_mut_ptr() as *mut u8,
            chip: None,
            layer: swipely_layer(),
            shallows: Shallows::of(None),
            masks: HashMap::new(),
            host: None,
        };
        t.input.cx = 100.0;
        t.input.cy = 100.0;
        t.input.r = 30.0;
        t.input.cells = 24;
        t.input.dt = 1.0 / 60.0;
        t.input.sparkles = 0.5;
        // The app's own (old) colour and sparkles: the settings win.
        t.input.base_color = 0xCC_20_80_F0u32 as i32;
        t.input.look.brightness = 1.0;
        t.write_input();
        let mut host = engine::host::Host::default();
        host.vals = vals;
        host.gpu = true;
        t.layer = host.layer();
        t.host = Some(Box::new(host));
        t.step();
        let i = &t.input;
        assert_eq!(
            i.base_color as u32, 0xFF_00_FF_00,
            "Base liquid: full green dye"
        );
        assert_eq!(i.look.brightness, 0.25, "Sparkles");
        assert!(
            (i.look.ink_diffusion - 0.6).abs() < 1e-6,
            "Pouring › Spread"
        );
        assert_eq!(i.sparkles, 0.5, "the app's own share of its sparkles kept");
        let mut host = engine::host::Host::default();
        host.vals.copy_from_slice(&t.host.as_deref().unwrap().vals);
        let v = look_of(host, &["glw", "wdy", "mapSmooth"]);
        assert!(
            (v[0] - 0.7).abs() < 1e-6,
            "Glow › From depth 0.3: glw.x {}",
            v[0]
        );
        assert_eq!(v[4], 1.0, "the maps hold the liquids mixed");
        assert_eq!(v[8], 1.0, "the maps read smooth");
    }

    #[test]
    fn the_dots_liquid_is_pushed_and_its_surface_drifts_as_the_engine_has_it() {
        // Olex 2026-12-16: "Just make it match behavior of oryx win ... remove all effects that
        // swipely has on its own. keep only goo behavior" (how it squashes, wobbles, merges).
        // Once the settings are given, the liquid's drift, the finger's push and the surface
        // liquid are the engine's, stepped as Oryx's host steps them; the app's own drift is
        // dropped, its body's speed kept. The look's extra rows are the water and skin glow.
        let mut words = vec![0u32; SIZE];
        let vals = engine::host::profile::values("swipely").unwrap();
        let mut t = Fluid {
            core: FluidCore::new(),
            input: FluidInput::default(),
            out: FluidOutput::default(),
            buf: words.as_mut_ptr() as *mut u8,
            chip: None,
            layer: swipely_layer(),
            shallows: Shallows::of(None),
            masks: HashMap::new(),
            host: None,
        };
        t.input.cx = 100.0;
        t.input.cy = 100.0;
        t.input.r = 60.0;
        t.input.cells = 24;
        t.input.dt = 1.0 / 60.0;
        t.input.body_vx = 300.0;
        // The app's own drift: the engine's replaces it.
        t.input.drift_x = 9.0;
        t.input.drift_way = 9.0;
        t.input.finger_x = 120.0;
        t.input.finger_y = 100.0;
        t.input.finger_vx = 500.0;
        t.write_input();
        // The same settings stepped as Oryx's host steps its own (no finger, no body: only its
        // own clock), to read the drift it gives.
        let mut host = engine::host::Host::default();
        host.vals = vals.clone();
        host.gpu = true;
        t.layer = host.layer();
        t.host = Some(Box::new(host));
        let mut times = Vec::new();
        for _ in 0..30 {
            t.step();
            times.push(t.f(SURFACE));
        }
        let i = &t.input;
        let st = t.host.as_deref().unwrap().slosh();
        assert_eq!(i.drift_x, st.drift_x, "the drift is the surface liquid's");
        assert_eq!(i.drift_way, st.drift_way);
        assert_ne!(i.drift_x, 9.0, "the app's own drift is dropped");
        assert_eq!(i.body_vx, 300.0, "the body's speed is the app's");
        assert_eq!(i.finger_x, 120.0, "the finger where the app has it");
        assert_eq!(i.finger_vx, 500.0);
        assert!(
            times.windows(2).all(|w| w[1] != w[0]),
            "the surface moves every step: {times:?}"
        );
        assert_eq!(t.f(SURFACE + 4), st.zoom, "the surface handed to the app");
        let names = ["lamp", "surfF"];
        let v = look_of(
            {
                let mut h = engine::host::Host::default();
                h.vals = vals;
                h
            },
            &names,
        );
        assert_eq!(v.len(), 4 * names.len() + 12, "the names', then three rows");
        let host = t.host.as_deref().unwrap();
        let body = host.body();
        assert_eq!(&v[8..12], &[body[0], body[1], body[2], host.dye()]);
        assert_eq!(
            v[12],
            host.skin_glow().strength.max(0.0) * (v[13] > 0.0) as i32 as f32
        );
        assert_eq!(v[19], 1.0);
    }

    fn fluid_sparkles_of(t: &Fluid) -> usize {
        match &t.chip {
            Some(Chip::Ready(c)) => c.liquid.sparkle_count(),
            _ => 0,
        }
    }
}
