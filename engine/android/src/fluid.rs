//! `oleroma.engine.GelFluid`: the goo dot's liquid (swipely's `FluidCore`). Its buffer holds the
//! step's input, then what the step gives, then its four maps, each slot four bytes (an `f32` or an
//! `i32`, as `GelFluid.java` lays them out).
//!
//! On the graphics chip ([`fluid_chip`]) the same input moves the chip's liquid, run by the dot's
//! engine host as every app's is ([`engine::host::Host::run_chip_input`], Goo lab's and Oryx's
//! liquid) and the same output comes back through it: the app draws it with its own goo shader as
//! before. The device is made on a thread of its own, and anew when the phone takes it away; until
//! it is ready a step gives an empty liquid and waits for nothing.

use crate::io::{free, new, shared};
use crate::menu::{look_from, Card, Desk, Stepped};
use engine::fluid::Bucket;
use engine::fluid::{FluidCore, FluidInput, FluidOutput};
use engine::host::{Host, Icon, Shape, DIP_MOST};
use engine::menu::draw::Dip;
use jni::objects::JFloatArray;
use jni::objects::{JBooleanArray, JByteArray, JByteBuffer, JClass, JObjectArray, JString};
use jni::sys::{jboolean, jint, jlong};
use jni::sys::{jfloatArray, jstring};
use jni::JNIEnv;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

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
pub const ICONS_MAX: usize = engine::host::ICONS_MOST;
/// An int: 1 when more steps follow this one this frame, so its maps aren't shown (only the
/// frame's last step's are: [`fluid_maps`]); 0 shows them.
const MAPS_LATER: usize = ICONS + 4 * ICONS_MAX;
pub const IN: usize = MAPS_LATER + 1;
/// The dot's shape that is the icons' mask.
const ICON_SHAPE: i32 = 3;
// Output slots, after the input.
const OUT: usize = IN;
/// The surface liquid after the step (the engine's, as it pushed the liquid): its clock, offset
/// (x, y), warp, zoom, swirl clock, turn (m00, m01, m10, m11) and waves (w1x, w1y, w2x, w2y),
/// what the look's `surf`'s time, `surfM`, `surfK`, `surfD` and `surfW` take.
const SURFACE: usize = OUT + 48;
/// Ints: the newest finished picture of the maps' ring ([`fluid_maps`]), its place (-1 none
/// yet of the liquid as it last started: [`FluidInput::fresh`]), and how many were finished (it changes when a newer one is).
const PIC: usize = OUT + 62;
const PIC_N: usize = OUT + 63;
pub const SCALARS: usize = 64;
pub const MAPS: usize = OUT + SCALARS;
const MW: usize = FluidCore::MAX_W * FluidCore::MAX_W;
pub const MAP_SLOTS: usize = FluidCore::G * FluidCore::G + 3 * MW;
/// The icons' dip ([`Dip`]), for the look to draw at every pixel: its version (an int, up by one
/// each time it changes), where its first spot's corner lies (x, y px), its spots' spacing (px),
/// how many across and down (ints, none 0), how much shallower it takes the water now (the
/// look's `shoal`, written every step as the shallows come in over Rise time), then a free slot;
/// then its spots row by row, `cols` a row, each an ARGB int (alpha 255, red, green and blue how
/// far down it takes the water, 0 to 255).
pub const DIP: usize = MAPS + MAP_SLOTS;
const DIP_HEAD: usize = 8;
pub const SIZE: usize = DIP + DIP_HEAD + DIP_MOST * DIP_MOST;

pub struct Fluid {
    core: FluidCore,
    input: FluidInput,
    out: FluidOutput,
    buf: *mut u8,
    /// The graphics chip, once asked for ([`fluid_chip`]): the liquid on it is the host's.
    chip: Option<Chip>,
    /// The dot's engine host: its settings (the swipely profile's until the app gives its own,
    /// [`fluid_values`]) and, on the graphics chip, the chip's liquid, run as every app's is.
    host: Box<Host>,
    /// The buffers the app gave for the maps' pictures ([`fluid_maps`]): each graphics chip made
    /// takes them on at its first step.
    #[cfg(target_os = "android")]
    maps_buffers: Option<Buffers>,
    /// Why the maps couldn't go to the app's surface (the recorder's status).
    maps_trouble: Option<String>,
    /// Time spent stepping the chip and showing its maps, ns, and the steps (the status's means).
    spent: [u64; 5],
    /// Whether the app gave its settings: from then on everything they say of the liquid and its
    /// look (its base liquid, sparkles, pouring, glow, light) is theirs, the app's input giving
    /// only where the dot is, how it moves and what pours.
    given: bool,
    /// The graphics chips lost ([`OnChip::lost`]) and made anew, and why the last was.
    lost: (u32, String),
    /// The next step starts the liquid anew, whatever the app says ([`fluid_restart`]).
    anew: bool,
    /// The dot's grid now: its cells across, the app's count for a dot of
    /// [`engine::host::perf::DOT_R`] they were made from ([`Fluid::dot_grid`]).
    grid: (i32, i32),
    /// Where the app's menu ([`crate::menu`]) finds the graphics chip and what each step made.
    desk: Arc<Desk>,
    /// The icons' dip as the menu takes it, made anew when the host's is.
    dip: Arc<Dip>,
    /// The outlines of the menu's pictures the host has now.
    outlines: Vec<i32>,
    /// The app gave its icon mask as cells ([`fluid_region`]); else the menu's outline walls an
    /// icon-shaped dot in.
    own_region: bool,
}

/// Runs `f` on the liquid behind `h`, no other thread at it meanwhile: the dot's steps it
/// ([`crate::dot`]) while the app's calls come in.
pub fn with<R>(h: jlong, f: impl FnOnce(&mut Fluid) -> R) -> Option<R> {
    let t = shared::<Mutex<Fluid>>(h)?;
    Some(f(&mut t.lock().unwrap_or_else(|e| e.into_inner())))
}

/// The desk of the liquid behind `h`.
pub fn desk_of(h: jlong) -> Option<Arc<Desk>> {
    with(h, |t| t.desk())
}

/// The graphics chip: being made, made, or why it couldn't be.
enum Chip {
    Coming(Receiver<Result<(OnChip, engine::host::Chip), String>>),
    Ready(OnChip),
    Failed(String),
}

/// What the dot keeps of the graphics chip besides the liquid on it (the host's).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct OnChip {
    queue: wgpu::Queue,
    /// The device takes in the app's hardware buffers ([`crate::maps_out::import`]).
    imports: bool,
    /// Where the liquid's maps go for the app's own renderer ([`fluid_maps`]), once given.
    maps: Option<Box<crate::maps_out::MapsOut>>,
    /// What the graphics chip refused (a pass that didn't compile on this phone's driver), first
    /// few kept.
    refused: Arc<Mutex<Vec<String>>>,
    /// Why the phone took the device away, once it has (its driver started again): nothing runs
    /// on it any more.
    lost: Arc<Mutex<Option<String>>>,
    steps: u64,
}

impl OnChip {
    /// A device on the first Vulkan adapter and the liquid on it, its passes compiled by one
    /// small step ([`engine::host::Chip::warm`]).
    fn ready() -> Result<(OnChip, engine::host::Chip, Card), String> {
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
        // With the app's hardware buffers taken in for the maps' pictures, where it can.
        #[cfg(target_os = "android")]
        // SAFETY: a Vulkan adapter (the instance has no other backend).
        let opened = unsafe { crate::maps_out::open_device(&adapter) };
        #[cfg(not(target_os = "android"))]
        let opened: Option<(wgpu::Device, wgpu::Queue)> = None;
        let imports = opened.is_some();
        let (device, queue) = match opened {
            Some(d) => d,
            None => {
                pollster::block_on(adapter.request_device(&engine::gpu::clock::timed(&adapter)))
                    .map_err(|e| format!("device: {e}"))?
            }
        };
        let refused = Arc::new(Mutex::new(Vec::new()));
        let kept = refused.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            if let Ok(mut k) = kept.lock() {
                if k.len() < 4 {
                    k.push(e.to_string().chars().take(400).collect());
                }
            }
        }));
        let lost = Arc::new(Mutex::new(None));
        let why = lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            if let Ok(mut w) = why.lock() {
                w.get_or_insert(format!("{reason:?}: {message}"));
            }
        });
        let mut chip = engine::host::Chip::new(&device);
        chip.warm(&queue)?;
        let card = Card {
            instance,
            adapter,
            device,
            queue: queue.clone(),
        };
        Ok((
            OnChip {
                queue,
                imports,
                maps: None,
                refused,
                lost,
                steps: 0,
            },
            chip,
            card,
        ))
    }
}

/// A host on the swipely profile's settings.
pub fn swipely() -> Host {
    let mut host = Host::default();
    if let Some(v) = engine::host::profile::values("swipely") {
        if v.len() == host.vals.len() {
            host.vals = v;
        }
    }
    host
}

impl Fluid {
    /// A dot with no buffer yet, on the processor, its host on the swipely profile's settings.
    fn new() -> Fluid {
        let host = swipely();
        Fluid {
            core: FluidCore::new(),
            input: FluidInput::default(),
            out: FluidOutput::default(),
            buf: std::ptr::null_mut(),
            chip: None,
            host: Box::new(host),
            #[cfg(target_os = "android")]
            maps_buffers: None,
            maps_trouble: None,
            spent: [0; 5],
            given: false,
            lost: (0, String::new()),
            anew: false,
            grid: (0, 0),
            desk: Arc::default(),
            dip: Arc::default(),
            outlines: Vec::new(),
            own_region: false,
        }
    }

    /// The graphics chip, once it is ready (its liquid then handed to the host); `None` while it
    /// is being made, if it couldn't be or wasn't asked for. One the phone took away is made
    /// anew, and one that couldn't be made is tried again as a liquid starts.
    fn on_chip(&mut self) -> Option<&mut OnChip> {
        match &self.chip {
            Some(Chip::Coming(rx)) => {
                let made = match rx.try_recv() {
                    Ok(made) => made,
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => {
                        Err("the graphics chip's thread ended".into())
                    }
                };
                self.chip = Some(match made {
                    Ok((c, liquid)) => {
                        self.host.attach_chip(liquid);
                        Chip::Ready(c)
                    }
                    Err(e) => Chip::Failed(e),
                });
            }
            Some(Chip::Ready(c)) => {
                let why = c.lost.lock().ok().and_then(|w| w.clone());
                if let Some(why) = why {
                    self.lost = (self.lost.0 + 1, why);
                    self.host.detach_chip();
                    self.maps_trouble = None;
                    self.make_chip();
                }
            }
            Some(Chip::Failed(_)) if self.input.fresh => self.make_chip(),
            _ => {}
        }
        match &mut self.chip {
            Some(Chip::Ready(c)) => Some(c),
            _ => None,
        }
    }

    /// What the last step gave: the chip's liquid's, read back through the host, or the
    /// processor's.
    fn output(&self) -> &FluidOutput {
        match self.chip {
            Some(Chip::Ready(_)) => self.host.out(),
            _ => &self.out,
        }
    }

    /// The app's settings `vals` (the engine's, in their order): the host's from now on (a
    /// bucket taken away turns its liquid in the water back into base liquid, as in every app).
    pub fn give(&mut self, vals: Vec<f32>) {
        if self.given && vals.len() == self.host.vals.len() {
            self.host.set_vals(&vals);
        } else {
            self.host.vals = vals;
        }
        self.host.gpu = true;
        self.given = true;
        let mut host = Host::default();
        host.vals.clone_from(&self.host.vals);
        self.desk.look(look_from(host));
    }
}

/// How far a dot may grow or shrink before its grid is made anew for its size, a share of it: a
/// new grid blurs the liquid a little, so a dot that swells as it moves keeps its own.
const GRID_SLACK: f32 = 0.1;

/// The cells across the grid of a dot `dp` round, for cells as big as Cell size says: `asked` is
/// the app's count for a dot of [`engine::host::perf::DOT_R`] (its level's, braked or not).
/// `was`: the grid it has and the count that was made from, kept while the dot is about as big.
pub(crate) fn dot_grid(was: &mut (i32, i32), asked: i32, dp: f32, fresh: bool) -> i32 {
    let want = (asked as f32 * dp / engine::host::perf::DOT_R)
        .clamp(FluidCore::MIN_N as f32, FluidCore::MAX_N as f32);
    if fresh || was.1 != asked || (want / was.0.max(1) as f32 - 1.0).abs() > GRID_SLACK {
        *was = (want.round() as i32, asked);
    }
    was.0
}

/// What the chip's liquid takes besides the app's input. With the app's settings given: its
/// liquid (Base liquid). Before them: the body colour as the base liquid (its alpha its dye).
/// What pours is that liquid, in the item's own colour, or with no item the base liquid pouring
/// back. (Buckets are Goo lab's alone, to test liquids mixing: Olex 2026-12-18.)
fn chip_input(p: &mut FluidInput, host: Option<&mut Host>) {
    let rgb = |c: i32| {
        let c = c as u32;
        [16, 8, 0].map(|s| ((c >> s) & 0xFF) as f32 / 255.0)
    };
    let alpha = |c: i32| (c as u32 >> 24) as f32 / 255.0;
    (p.pour_x, p.pour_y) = (0.0, 0.0);
    let item = p.ink_color;
    match host {
        Some(h) => {
            h.liquids(p);
            p.bucket_count = 0;
        }
        None => {
            // Its glow as the app's look has it: Liquid glow's own (1), as the look gives a
            // liquid not mixed (0 left the goo's whole liquid glow out: Swipely 2026-12-15, a
            // grey dot).
            p.base = Bucket {
                colour: rgb(p.base_color),
                dye: alpha(p.base_color),
                glow: 1.0,
            };
            p.bucket_count = 0;
        }
    }
    let (from, pour) = (0, if item != 0 { item } else { p.base_color });
    p.pour_from = from;
    // The base liquid pours back whole; an item's pour is as strong as Ink opacity says.
    let strength = if item == 0 {
        1.0
    } else {
        p.look.ink.clamp(0.0, 1.0) * alpha(pour)
    };
    let a = (strength * 255.0).round() as u32;
    p.ink_color = if a == 0 {
        0
    } else {
        ((a << 24) | (pour as u32 & 0xFF_FFFF)) as i32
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

    /// The menu's pictures lying on the dot, by the outlines the menu made of them.
    fn pictures_lying(&mut self) -> Vec<Icon> {
        let lying = self
            .desk
            .lying([self.input.cx, self.input.cy, self.input.r]);
        for old in &self.outlines {
            if !lying.iter().any(|(icon, _)| icon.mask == *old) {
                self.host.drop_icon_mask(*old);
            }
        }
        let had = std::mem::take(&mut self.outlines);
        for (icon, outline) in &lying {
            let Some(o) = outline else { continue };
            if !had.contains(&icon.mask) {
                self.host.set_icon_mask(icon.mask, o.size, o.alpha.clone());
            }
            self.outlines.push(icon.mask);
        }
        lying.into_iter().map(|(icon, _)| icon).collect()
    }

    /// The icons lying on the liquid: the app's own, else the menu's.
    fn icons(&mut self) -> Vec<Icon> {
        let n = (self.i(ICON_N).max(0) as usize).min(ICONS_MAX);
        if n == 0 {
            return self.pictures_lying();
        }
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
        for (k, v) in p.parts.iter_mut().enumerate() {
            *v = self.f(PARTS + k);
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
        for (k, v) in p.rim.iter_mut().enumerate() {
            *v = self.f(RIM + k);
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
        for (k, v) in p.parts.iter().enumerate() {
            self.put_f(PARTS + k, *v);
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
        for (k, v) in p.rim.iter().enumerate() {
            self.put_f(RIM + k, *v);
        }
        self.put_i(RIM + 4, p.want_push as i32);
        self.put_f(DENSITY, 1.0);
    }

    fn write_output(&self) {
        let o = self.output();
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
        for (k, v) in o.push.iter().enumerate() {
            self.put_f(OUT + 11 + k, *v);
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
        let pic = match &self.chip {
            Some(Chip::Ready(c)) => c.maps.as_ref().and_then(|m| m.done()),
            _ => None,
        };
        self.put_i(PIC, pic.map_or(-1, |(place, _)| place as i32));
        self.put_i(PIC_N, pic.map_or(0, |(_, n)| n as i32));
        if self.given {
            let surface = self.surface();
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
        let d = self.host.dip();
        if self.i(DIP) != d.version {
            let (version, cols, rows) = (d.version, d.cols, d.rows);
            let head = [d.x0, d.y0, d.step];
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
            self.put_i(DIP, version);
        }
        // How shallow it takes the water now: every step, as the shallows come in over Rise
        // time ([`engine::host::Host::dip_shoal`]).
        self.put_f(DIP + 6, self.host.dip_shoal());
    }
}

impl Fluid {
    /// What the step made, on the menu's desk. Its maps are the step's own: the menu draws on the same
    /// graphics chip, after it.
    fn lay_out(&mut self) {
        let Some(liquid) = self.host.chip().map(|c| c.liquid()) else {
            return;
        };
        let Some(maps) = liquid.maps() else { return };
        let d = self.host.dip();
        if d.version != self.dip.version {
            self.dip = Arc::new(Dip {
                version: d.version,
                at: [d.x0, d.y0],
                step: d.step,
                cols: d.cols,
                rows: d.rows,
                cover: d.cover.clone(),
            });
        }
        let [reach, _, cells, _] = liquid.grid();
        self.desk.water(Some(Stepped {
            maps: maps.map(Clone::clone),
            made: liquid.made(),
            at: std::time::Instant::now(),
            cells,
            reach,
            surface: self.surface(),
            dip: self.dip.clone(),
            shoal: self.host.dip_shoal(),
        }));
    }

    /// The surface liquid now ([`SURFACE`]).
    fn surface(&self) -> [f32; 14] {
        let st = self.host.slosh();
        [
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
        ]
    }

    /// The step's maps into the next of the app's pictures for them, if it gave any.
    fn show_maps(&mut self) {
        // (The dot's own thread has no buffer, and no maps to hold back.)
        let later = !self.buf.is_null() && self.i(MAPS_LATER) != 0;
        let Some(Chip::Ready(c)) = &mut self.chip else {
            return;
        };
        let (Some(out), Some(on)) = (c.maps.as_mut(), self.host.chip_mut()) else {
            return;
        };
        let device = on.device().clone();
        if self.input.fresh {
            out.anew();
        }
        out.show(
            &device,
            &c.queue,
            on.liquid_mut(),
            !later,
            crate::maps_out::FIRST_WAIT,
        );
    }

    /// Whether its steps leave their last commands for the maps' picture to join
    /// ([`engine::gpu::liquid::Liquid::hold`]): while the app took a surface for them.
    fn hold_for_maps(&mut self) {
        let on = matches!(&self.chip, Some(Chip::Ready(c)) if c.maps.is_some());
        if let Some(chip) = self.host.chip_mut() {
            chip.liquid_mut().hold(on);
        }
    }

    /// The app's buffers for the maps taken on by the graphics chip, unless it has them or they
    /// already couldn't be.
    #[cfg(target_os = "android")]
    fn take_maps_buffers(&mut self) {
        if self.maps_trouble.is_none() {
            self.maps_trouble = self.import_maps_buffers().err();
        }
    }

    #[cfg(target_os = "android")]
    fn import_maps_buffers(&mut self) -> Result<(), String> {
        let (Some(Chip::Ready(c)), Some(buffers)) = (&mut self.chip, &self.maps_buffers) else {
            return Ok(());
        };
        if c.maps.is_some() {
            return Ok(());
        }
        let Some(on) = self.host.chip() else {
            return Err("the graphics chip was lost".into());
        };
        if !c.imports {
            return Err("this graphics chip can't take in hardware buffers".into());
        }
        // SAFETY: the app's buffers, held as long as the liquid lives, of the picture's size and format (GelFluid.maps makes them so); the device opened for them.
        let pictures = unsafe { crate::maps_out::import(on.device(), &buffers.0)? };
        c.maps = Some(Box::new(crate::maps_out::MapsOut::new(
            on.device(),
            pictures,
        )));
        Ok(())
    }
}

/// The app's hardware buffers, held (acquired) until dropped.
#[cfg(target_os = "android")]
struct Buffers(Vec<*mut ndk_sys::AHardwareBuffer>);

// SAFETY: an AHardwareBuffer is reference counted and may be used and released from any thread.
#[cfg(target_os = "android")]
unsafe impl Send for Buffers {}

#[cfg(target_os = "android")]
impl Drop for Buffers {
    fn drop(&mut self) {
        for &b in &self.0 {
            // SAFETY: each acquired once in `fluid_maps`.
            unsafe { ndk_sys::AHardwareBuffer_release(b) };
        }
    }
}

/// The app's ring of hardware buffers for the liquid's maps' pictures (`android.hardware.
/// HardwareBuffer`s, [`maps_out`]): from the next step on, each step's maps are drawn into the
/// next of them on the graphics chip, and the step's output says which is the newest finished
/// ([`PIC`]). Null: none any more.
pub extern "system" fn fluid_maps(mut env: JNIEnv, _c: JClass, h: jlong, buffers: JObjectArray) {
    with(h, |t| t.take_maps(&mut env, buffers));
}

impl Fluid {
    fn take_maps(&mut self, env: &mut JNIEnv, buffers: JObjectArray) {
        let t = self;
        if let Some(Chip::Ready(c)) = &mut t.chip {
            c.maps = None;
        }
        t.maps_trouble = None;
        #[cfg(target_os = "android")]
        {
            t.maps_buffers = None;
        }
        if buffers.is_null() {
            return;
        }
        #[cfg(target_os = "android")]
        {
            let n = env.get_array_length(&buffers).unwrap_or(0).max(0) as usize;
            let mut held = Buffers(Vec::with_capacity(n));
            for k in 0..n.min(crate::maps_out::RING) {
                let Ok(o) = env.get_object_array_element(&buffers, k as i32) else {
                    break;
                };
                // SAFETY: a live env and a live android.hardware.HardwareBuffer for the call; the
                // native buffer is acquired so it outlives the Java object.
                let b = unsafe {
                    let b = ndk_sys::AHardwareBuffer_fromHardwareBuffer(
                        env.get_raw().cast(),
                        o.as_raw().cast(),
                    );
                    if !b.is_null() {
                        ndk_sys::AHardwareBuffer_acquire(b);
                    }
                    b
                };
                let _ = env.delete_local_ref(o);
                if b.is_null() {
                    t.maps_trouble = Some("no native buffer for a maps' picture".into());
                    return;
                }
                held.0.push(b);
            }
            t.maps_buffers = Some(held);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = env;
            t.maps_trouble = Some("hardware buffers are Android's only".into());
        }
    }
}

/// One step. A plain native: it hands the graphics chip its work, and waits a few ms for a new
/// liquid's first picture ([`crate::maps_out::FIRST_WAIT`]), which a `@CriticalNative` call may
/// not (the app's garbage collector would wait with it).
pub extern "system" fn fluid_step(_env: JNIEnv, _c: JClass, h: jlong) {
    with(h, Fluid::step);
}

/// The liquid moved on the graphics chip from now on: its device made on a thread of its own
/// (until it is ready the steps give an empty liquid). Once is enough.
pub extern "system" fn fluid_chip(_env: JNIEnv, _c: JClass, h: jlong) {
    with(h, Fluid::start_chip);
}

pub fn fluid_restart(h: jlong) {
    with(h, Fluid::restart);
}

impl Fluid {
    fn start_chip(&mut self) {
        if self.chip.is_none() {
            self.make_chip();
        }
    }

    /// All of it made anew but what the app gave: its settings, the icons' outlines and the buffers
    /// for the maps, which the new graphics chip takes on.
    pub fn restart(&mut self) {
        // (Its textures go before the host's liquid, on the same device.)
        let on_chip = self.chip.take().is_some();
        self.host.restart();
        self.out = FluidOutput::default();
        self.maps_trouble = None;
        self.spent = [0; 5];
        self.lost = (0, String::new());
        self.anew = true;
        if on_chip {
            self.make_chip();
        }
    }

    fn make_chip(&mut self) {
        let (tx, rx) = channel();
        self.desk.card(None);
        let desk = self.desk.clone();
        let spawned = std::thread::Builder::new()
            .name("gel-fluid-chip".into())
            .spawn(move || {
                // (The menu gets ready at once, not at the first step.)
                let _ = tx.send(match OnChip::ready() {
                    Ok((on, liquid, card)) => {
                        desk.card(Some(card));
                        Ok((on, liquid))
                    }
                    Err(e) => {
                        desk.failed(&e);
                        Err(e)
                    }
                });
            });
        self.chip = Some(match spawned {
            Ok(_) => Chip::Coming(rx),
            Err(e) => Chip::Failed(format!("thread: {e}")),
        });
    }

    /// The input as the app's settings have it ([`engine::host::Host::settled`]), once given.
    fn settle(&mut self, px_per_dp: f32) {
        if !self.given {
            return;
        }
        let host = &mut self.host;
        let dp = self.input.r / px_per_dp.max(1e-3);
        let mm = dp.max(1e-3) * engine::material::MM_PER_DIP;
        // The app's own share of the sparkles (its frame budget) is kept.
        let sparkles = self.input.sparkles;
        self.input.cells = dot_grid(&mut self.grid, self.input.cells, dp, self.input.fresh);
        host.settled(&mut self.input, 1.0, mm);
        // The dot's radius is the grid's unit.
        let cell = 2.0 * FluidCore::MIN_R / self.input.cells.max(1) as f32;
        host.widths(&mut self.input, cell);
        self.input.sparkles = sparkles;
    }

    fn step(&mut self) {
        if self.buf.is_null() {
            return;
        }
        self.read_input();
        let icons = self.icons();
        self.run(self.f(DENSITY), &icons);
        self.write_output();
    }

    /// One step of the dot's own thread ([`crate::dot`]): the dot and what moves it as `i` says, px a
    /// dp. What it did is the host's ([`Fluid::did`]).
    pub fn flow(&mut self, i: &FluidInput, px_per_dp: f32) {
        let region = self.input.region.take();
        self.input.clone_from(i);
        self.input.region = region;
        let icons = self.pictures_lying();
        self.run(px_per_dp, &icons);
    }

    /// What the last step did, and the surface liquid after it.
    pub fn did(&self) -> (&FluidOutput, &engine::slosh::Slosh) {
        (self.output(), self.host.slosh())
    }

    pub fn desk(&self) -> Arc<Desk> {
        self.desk.clone()
    }

    /// The settings it runs on, the app's from now on if it gave none yet.
    pub fn values(&mut self) -> Vec<f32> {
        if !self.given {
            self.give(self.host.vals.clone());
        }
        self.host.vals.clone()
    }

    /// Whether its steps move a liquid, or never will: false while its graphics chip is being made.
    pub fn ready(&self) -> bool {
        !matches!(self.chip, Some(Chip::Coming(_)))
    }

    /// A step of the input as it stands, `icons` lying on the liquid.
    fn run(&mut self, px_per_dp: f32, icons: &[Icon]) {
        self.input.fresh |= std::mem::take(&mut self.anew);
        if !self.own_region {
            let masked = self.input.shape == ICON_SHAPE;
            self.input.region = masked.then(|| self.desk.walls()).flatten();
        }
        self.push(px_per_dp);
        self.settle(px_per_dp);
        if self.input.fresh {
            self.desk.water(None);
        }
        if self.chip.is_some() {
            let mut i = self.input.clone();
            chip_input(&mut i, self.given.then_some(&mut *self.host));
            // The icons' dip: the floor under the liquid (and the look's, [`DIP`]).
            self.host.set_icons(icons);
            self.host.lay_icons(&mut i, px_per_dp);
            // The liquid on the chip, what it did read back into the host (the surface liquid
            // following it).
            if let Some(c) = self.on_chip() {
                let queue = c.queue.clone();
                c.steps += 1;
                #[cfg(target_os = "android")]
                self.take_maps_buffers();
                self.hold_for_maps();
                let t0 = std::time::Instant::now();
                let c0 = thread_cpu_ns();
                self.host.run_chip_input(&queue, &i, px_per_dp);
                let t1 = std::time::Instant::now();
                let c1 = thread_cpu_ns();
                self.show_maps();
                self.lay_out();
                self.spent[0] += (t1 - t0).as_nanos() as u64;
                self.spent[1] += t1.elapsed().as_nanos() as u64;
                self.spent[2] += 1;
                self.spent[3] += c1 - c0;
                self.spent[4] += thread_cpu_ns() - c1;
            }
        } else {
            self.core.step(&self.input, &mut self.out);
            if self.given {
                self.host.measured(&self.out);
            }
        }
    }

    /// What moves the liquid, as the engine pushes every app's ([`engine::host::Host::push`], as
    /// Oryx's): its surface's drift and swirls, the finger and the dot's body (its own speed and
    /// speeding up, the app's: how the goo moves is its own), and the surface motion, once the
    /// settings are given. Whether to measure the rim's push stays the app's.
    fn push(&mut self, px_per_dp: f32) {
        if !self.given {
            return;
        }
        let host = &mut self.host;
        let p = &mut self.input;
        let r = engine::pushes::UNIT * px_per_dp.max(1e-3);
        let ticks: Vec<(f32, f32)> = (0..p.tick_n.min(FluidInput::TICKS))
            .map(|k| (p.tick_ax[k], p.tick_ay[k]))
            .collect();
        let body = engine::pushes::Body {
            vx: p.body_vx,
            vy: p.body_vy,
            ticks: &ticks,
        };
        let dot = Shape {
            cx: p.cx,
            cy: p.cy,
            hx: p.r,
            hy: p.r,
            rc: p.r,
        };
        // Only a finger on the dot (up, it is at NaN, which is on nothing).
        let finger =
            dot.holds(p.finger_x - p.cx, p.finger_y - p.cy)
                .then_some(engine::pushes::Finger {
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
    let Some(v) = values_of(&env, &vals) else {
        return 0;
    };
    with(h, |t| t.give(v)).is_some() as jboolean
}

/// The engine's settings `vals`, in their order; None: not those.
pub fn values_of(env: &JNIEnv, vals: &JFloatArray) -> Option<Vec<f32>> {
    let mut v = vec![0f32; engine::host::settings::SETTINGS.len()];
    let n = env.get_array_length(vals).unwrap_or(0) as usize;
    (n == v.len() && env.get_float_array_region(vals, 0, &mut v).is_ok()).then_some(v)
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
pub fn look_of(mut host: engine::host::Host, names: &[&str]) -> Vec<f32> {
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
/// water over it stands shallow in its shape ([`Host::lay_icons`]). Kept until the liquid goes.
pub extern "system" fn fluid_icon_mask(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    id: jint,
    size: jint,
    alpha: JByteArray,
) {
    let size = size.max(0) as usize;
    let mut a = vec![0i8; size * size];
    let n = env.get_array_length(&alpha).unwrap_or(0) as usize;
    if id == 0 || size < 2 || n != a.len() || env.get_byte_array_region(&alpha, 0, &mut a).is_err()
    {
        return;
    }
    let alpha = a.iter().map(|&v| f32::from(v as u8) / 255.0).collect();
    with(h, |t| t.host.set_icon_mask(id, size, alpha));
}

/// Where the liquid runs and how it does, for the app's recorder.
pub extern "system" fn fluid_status(env: JNIEnv, _c: JClass, h: jlong) -> jstring {
    let text = with(h, |t| status_of(t)).unwrap_or_default();
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn status_of(t: &Fluid) -> String {
    match (&t.chip, t.host.chip()) {
        (None, _) => "processor".to_string(),
        (Some(Chip::Coming(_)), _) => "graphics chip being made ready".to_string(),
        (Some(Chip::Failed(e)), _) => format!("graphics chip failed: {e}"),
        (Some(Chip::Ready(_)), None) => "graphics chip lost".to_string(),
        (Some(Chip::Ready(c)), Some(on)) => {
            let l = on.liquid();
            let g = l.grid();
            let mut s = format!(
                "graphics chip: {} steps, {}x{} cells, {} compiled",
                c.steps,
                g[2],
                g[3],
                l.compiled()
            );
            if let Some(e) = on.error() {
                s += &format!(", error: {e}");
            }
            match &c.maps {
                Some(m) => {
                    s += &format!(
                        ", maps drawn {} ({} us each, {} of {} first ones in time)",
                        m.shown,
                        m.spent / m.shown.max(1) / 1000,
                        m.firsts.1,
                        m.firsts.0
                    );
                    if let Some(e) = &m.trouble {
                        s += &format!(" ({e})");
                    }
                }
                None => s += ", maps not given",
            }
            if t.lost.0 > 0 {
                s += &format!(", made anew {} times ({})", t.lost.0, t.lost.1);
            }
            if let Some(e) = &t.maps_trouble {
                s += &format!(", maps: {e}");
            }
            let n = t.spent[2].max(1);
            s += &format!(
                ", mean step {} us (cpu {} us), maps {} us (cpu {} us)",
                t.spent[0] / n / 1000,
                t.spent[3] / n / 1000,
                t.spent[1] / n / 1000,
                t.spent[4] / n / 1000
            );
            if let Ok(r) = c.refused.lock() {
                for e in r.iter() {
                    s += &format!(", refused: {}", e.replace('\n', " "));
                }
            }
            s
        }
    }
}

pub fn fluid_sparkles(h: jlong) -> jint {
    with(h, |t| match (&t.chip, t.host.chip()) {
        (Some(Chip::Ready(_)), Some(c)) => c.liquid().sparkle_count() as jint,
        _ => t.core.sparkle_count() as jint,
    })
    .unwrap_or(0)
}

pub extern "system" fn fluid_new(_env: JNIEnv, _c: JClass) -> jlong {
    new(Mutex::new(Fluid::new()))
}

pub extern "system" fn fluid_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<Mutex<Fluid>>(h)
}

pub extern "system" fn fluid_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let (Ok(ptr), Ok(cap)) = (
        env.get_direct_buffer_address(&buf),
        env.get_direct_buffer_capacity(&buf),
    ) else {
        return 0;
    };
    if cap < SIZE * 4 {
        return 0;
    }
    with(h, |t| {
        t.buf = ptr;
        t.write_input();
    })
    .is_some() as jboolean
}

/// The icon mask ([`FluidCore::MASK_N`] square), or none (null).
pub extern "system" fn fluid_region(env: JNIEnv, _c: JClass, h: jlong, mask: JBooleanArray) {
    let own = !mask.is_null();
    let mut v = vec![0u8; FluidCore::MASK_N * FluidCore::MASK_N];
    let read = own
        && env
            .get_array_length(&mask)
            .is_ok_and(|l| l as usize == v.len())
        && env.get_boolean_array_region(&mask, 0, &mut v).is_ok();
    let region = read.then(|| Arc::new(v.into_iter().map(|b| b != 0).collect()));
    with(h, |t| (t.own_region, t.input.region) = (own, region));
}

/// The processor time this thread has used, ns (0 where it can't be read): what a step costs
/// the processor, waits left out.
fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "android")]
    {
        #[repr(C)]
        struct Timespec {
            s: i64,
            ns: i64,
        }
        extern "C" {
            fn clock_gettime(id: i32, t: *mut Timespec) -> i32;
        }
        const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
        let mut t = Timespec { s: 0, ns: 0 };
        // SAFETY: a valid out pointer for the call.
        if unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return t.s as u64 * 1_000_000_000 + t.ns as u64;
        }
    }
    0
}

/// A plain dot on the graphics chip, 30 px round, its liquid stirred for `steps`, for tests.
#[cfg(test)]
pub fn stirred(words: &mut [u32], steps: usize) -> Fluid {
    let mut t = tests::small_dot(words);
    tests::ready_chip(&mut t);
    for _ in 0..steps {
        t.input.finger_vx = 400.0;
        t.write_input();
        t.step();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dots_liquid_on_the_graphics_chip_keeps_its_maps_there_and_fills_the_apps_readings() {
        // Swipely 2026-12-15: its goo dot keeps its own look; only its liquid moves on the chip.
        let mut words = vec![0u32; SIZE];
        let mut t = Fluid {
            buf: words.as_mut_ptr() as *mut u8,
            ..Fluid::new()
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
        ready_chip(&mut t);
        for _ in 0..10 {
            t.step();
        }
        let Some(Chip::Ready(c)) = &t.chip else {
            panic!("the chip's liquid made");
        };
        assert_eq!(c.steps, 10);
        assert_eq!(t.host.chip().and_then(|c| c.error()), None);
        assert_eq!(t.i(OUT + 17), 24, "its cells");
        assert_eq!(
            t.i(OUT + 18),
            0,
            "no map comes to the buffer: they stay on the chip"
        );
        assert!(
            t.host.chip().and_then(|c| c.liquid().maps()).is_some(),
            "its maps, on the chip"
        );
        assert!(fluid_sparkles_of(&t) > 0, "sparkles carried");
    }

    /// The graphics chip asked for and waited for.
    pub fn ready_chip(t: &mut Fluid) {
        t.start_chip();
        wait_for_chip(t);
    }

    /// Until the graphics chip being made is ready.
    fn wait_for_chip(t: &mut Fluid) {
        for _ in 0..6_000 {
            if t.on_chip().is_some() {
                return;
            }
            if let Some(Chip::Failed(e)) = &t.chip {
                panic!("no graphics chip: {e}");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the graphics chip took too long");
    }

    #[test]
    fn a_dots_cells_are_as_big_as_cell_size_says_whatever_its_size() {
        // Olex 2026-12-24: a dot bigger than 14 dp got bigger cells, and Cell size above 4.5 px
        // did nothing.
        let grid = |cell: f32, dp: f32| {
            let asked = engine::host::perf::Budget {
                level: engine::host::perf::Level::Balanced,
                fps: 60,
                steps: 60,
                detail: cell,
                most_cells: 250_000,
                sparkles: 1.0,
            }
            .dot_cells(engine::host::perf::DOT_R);
            super::dot_grid(&mut (0, 0), asked, dp, true)
        };
        for (cell, dp) in [
            (1.82, 14.0),
            (1.82, 28.0),
            (1.82, 40.0),
            (0.8, 14.0),
            (6.0, 14.0),
        ] {
            let real = 5.2 * dp / grid(cell, dp) as f32;
            assert!(
                (real / cell - 1.0).abs() < 0.05,
                "{cell} px, {dp} dp: {real}"
            );
        }
        // One that swells a little keeps its grid; much bigger, it gets one of its own.
        let mut was = (0, 0);
        assert_eq!(super::dot_grid(&mut was, 40, 14.0, true), 40);
        assert_eq!(super::dot_grid(&mut was, 40, 15.0, false), 40);
        assert_eq!(super::dot_grid(&mut was, 40, 21.0, false), 60);
    }

    /// A plain dot of 24 cells in `words`.
    pub fn small_dot(words: &mut [u32]) -> Fluid {
        let mut t = Fluid {
            buf: words.as_mut_ptr() as *mut u8,
            ..Fluid::new()
        };
        t.input.r = 30.0;
        t.input.cells = 24;
        t.input.dt = 1.0 / 60.0;
        t.input.base_color = 0xCC_20_80_F0u32 as i32;
        t.write_input();
        t
    }

    #[test]
    fn with_the_apps_settings_given_the_look_it_writes_itself_changes_nothing() {
        let mut words = vec![0u32; SIZE];
        let mut t = small_dot(&mut words);
        t.values();
        let mut made = |shift: f32| {
            // (Every slot of the look, the motion, the body's colour and the surface's drift.)
            for k in (LOOK..LOOK + 17).chain(MOTION..MOTION + 9) {
                t.put_f(k, 0.1 + shift);
            }
            t.put_i(BASE, shift as i32);
            for k in 1..4 {
                t.put_f(TICK_N + k, shift);
            }
            t.read_input();
            t.push(1.0);
            t.settle(1.0);
            let mut i = t.input.clone();
            chip_input(&mut i, Some(&mut *t.host));
            i.base_color = 0;
            format!("{i:?}")
        };
        made(0.0);
        let one = made(0.0);
        assert_eq!(one, made(0.7));
    }

    #[test]
    fn the_dots_own_thread_moves_the_liquid_with_no_buffer() {
        let mut t = Fluid::new();
        assert_eq!(t.values().len(), t.host.vals.len());
        ready_chip(&mut t);
        let i = FluidInput {
            cx: 100.0,
            cy: 100.0,
            r: 30.0,
            cells: 24,
            body_vx: 400.0,
            fresh: true,
            ..Default::default()
        };
        for _ in 0..8 {
            t.flow(&i, 1.0);
        }
        assert!(t.ready());
        assert!(t.did().1.energy > 0.0, "its surface stirred");
        assert!(t.host.chip().and_then(|c| c.liquid().maps()).is_some());
    }

    #[test]
    fn a_step_never_waits_for_the_graphics_chip_to_be_made() {
        // Review 2026-12-23, number 4: the first swipe froze until the chip was ready.
        let mut words = vec![0u32; SIZE];
        let mut t = small_dot(&mut words);
        let (made, rx) = channel();
        t.chip = Some(Chip::Coming(rx));
        t.step();
        assert_eq!(t.i(PIC), -1, "no picture yet");
        assert_eq!(t.i(OUT + 18), 0, "nothing drawn");
        assert_eq!(t.f(OUT + 8), 0.0, "a still liquid");
        let ready = OnChip::ready().map(|(on, liquid, _)| (on, liquid));
        made.send(ready).ok().unwrap();
        t.step();
        let Some(Chip::Ready(c)) = &t.chip else {
            panic!("taken on once it is ready");
        };
        assert_eq!(c.steps, 1);
    }

    #[test]
    fn a_graphics_chip_the_phone_took_away_is_made_anew() {
        // Number 27: after the driver started again the liquid stayed gone until the app did too.
        let mut words = vec![0u32; SIZE];
        let mut t = small_dot(&mut words);
        ready_chip(&mut t);
        t.step();
        let device = t.host.chip().unwrap().device().clone();
        device.destroy();
        // It tells of it once its work is over (a real loss: at the next submission).
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        t.step();
        wait_for_chip(&mut t);
        assert_eq!(t.lost.0, 1, "made anew once");
        t.step();
        t.step();
        assert_eq!(t.host.chip().and_then(|c| c.error()), None);
        assert!(t.host.chip().and_then(|c| c.liquid().maps()).is_some());
        assert!(t.output().reach > 0.0);
    }

    #[test]
    fn a_restart_makes_the_graphics_chip_anew_and_the_liquid_starts_as_a_new_one() {
        let run = |t: &mut Fluid| -> Vec<u32> {
            for _ in 0..12 {
                t.input.finger_vx = 400.0;
                t.input.finger_x = 110.0;
                t.input.finger_y = 100.0;
                t.write_input();
                t.step();
                // (Two runs are alike once each step's read-back is waited for.)
                let device = t.host.chip().unwrap().device().clone();
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
            [t.f(OUT + 8), t.output().reach].map(f32::to_bits).to_vec()
        };
        let mut words = vec![0u32; SIZE];
        let mut t = small_dot(&mut words);
        ready_chip(&mut t);
        let first = run(&mut t);
        let old = t.host.chip().unwrap().device().clone();
        t.restart();
        assert!(t.host.chip().is_none(), "the old one is gone");
        t.step();
        assert_eq!(t.i(PIC), -1, "no picture yet, and no wait");
        wait_for_chip(&mut t);
        // The new one has a device of its own: it goes on with the old one gone.
        old.destroy();
        assert_eq!(run(&mut t), first, "as a new liquid");
        assert_eq!(t.lost.0, 0);
    }

    #[test]
    fn a_graphics_chip_that_couldnt_be_made_is_tried_again_at_the_next_swipe() {
        let mut words = vec![0u32; SIZE];
        let mut t = small_dot(&mut words);
        t.chip = Some(Chip::Failed("no device now".into()));
        t.put_i(TICK_N + 7, 0);
        t.step();
        assert!(matches!(t.chip, Some(Chip::Failed(_))), "not mid-swipe");
        t.put_i(TICK_N + 7, 1);
        t.step();
        assert!(!matches!(t.chip, Some(Chip::Failed(_))));
        wait_for_chip(&mut t);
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
            buf: words.as_mut_ptr() as *mut u8,
            ..Fluid::new()
        };
        t.host.vals = vals;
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
            let alpha = a.iter().map(|&v| f32::from(v) / 255.0).collect();
            t.host.set_icon_mask(*id, *size, alpha);
        }
        t.put_i(ICON_N, icons.len() as i32);
        for (k, c) in icons.iter().enumerate() {
            for (j, v) in c[..3].iter().enumerate() {
                t.put_f(ICONS + 4 * k + j, *v);
            }
            t.put_i(ICONS + 4 * k + 3, c[3] as i32);
        }
        ready_chip(&mut t);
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
    fn at_depth_1_an_icon_leaves_the_liquid_as_it_was() {
        // Olex 2026-12-17: "if depth is 1 that means depth for or text and icons is disbled
        // completely".
        let (bare, _wb) = dot_with(&[], &[], &[("shallow", 1.0)], 40);
        let (t, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &[("shallow", 1.0)], 40);
        assert_eq!(
            bare.output().height,
            t.output().height,
            "the liquid is the same with the icon on it"
        );
        assert_eq!(t.i(DIP + 4), 0, "and no dip");
    }

    #[test]
    fn an_icon_makes_a_dip_for_the_look_and_the_same_floor_for_the_liquid() {
        // Olex 2026-12-16 on build 615: "Icon - shallow, transition smooth, everything smooth";
        // "icon is basically a dip in liquid, and dip could be created using sdf mask". The dip
        // goes to the look, to draw at every pixel; and (2026-12-17: "where depth is 0, water
        // cant pass there", for text and icons alike) the same picture is the floor under the
        // liquid, in radii from the dot's middle, as deep as Depth.
        let (bare, _wb) = dot_with(&[], &[], &[], 40);
        let (t, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &[], 40);
        let mut p = t.input.clone();
        let mut sh = Host::default();
        let set = |h: &mut Host, name: &str, v: f32| {
            let k = engine::host::settings::SETTINGS
                .iter()
                .position(|s| s.name == name)
                .unwrap();
            h.vals[k] = v;
        };
        set(&mut sh, "shallow", 0.5);
        set(&mut sh, "shallow_soft", 1.0);
        set(&mut sh, "shallow_margin", 0.0);
        sh.set_icons(&[Icon {
            x: 100.0,
            y: 100.0,
            r: 24.0,
            mask: 0,
        }]);
        sh.lay_icons(&mut p, 2.975);
        let f = p.floor.clone().expect("the icon lays a floor");
        assert_eq!(p.shallow, 0.5, "as deep as Depth");
        assert_eq!(f.cover, sh.dip().cover, "the floor is the dip");
        assert!(
            (f.x0 - (sh.dip().x0 - p.cx) / p.r).abs() < 1e-6
                && (f.step - sh.dip().step / p.r).abs() < 1e-6,
            "laid where the dip is"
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
        // everything smooth". From the icon's edge the dip eases off over Depth slope (the
        // icon's radius at 1), spot by spot, with no step anywhere.
        let (t, _w) = dot_with(
            &[[100.0, 100.0, 24.0, 7.0]],
            &[(7, 32, round_picture(32, 14.0))],
            &[("shallow_merge", 0.0), ("shallow_soft", 1.0)],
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
    fn with_no_soft_edge_an_icons_dip_ends_in_a_clean_line_a_px_wide() {
        // Olex 2026-12-16 on build 616: "still a bit rough when using no smooth edges": the
        // edge was a zone's spot wide (about 4 px), its stairs showing. Every way round the
        // icon it now ends within a px or two, at the same distance.
        let (t, _w) = dot_with(
            &[[100.0, 100.0, 24.0, 0.0]],
            &[],
            &[
                ("shallow_merge", 0.0),
                ("shallow_soft", 0.0),
                ("shallow_margin", 0.0),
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
                ("shallow_merge", 4.0),
                ("shallow_soft", 0.0),
                ("shallow_margin", 0.0),
            ],
            2,
        );
        assert_eq!(dip_at(&t, 100.0, 100.0), 255, "the hole is closed");
        assert_eq!(dip_at(&t, 100.0 + 24.0, 100.0), 255, "on the ring");
        assert_eq!(dip_at(&t, 100.0 + 32.0, 100.0), 0, "past its outline");
    }

    #[test]
    fn an_icons_dip_comes_in_over_rise_time_once_the_liquid_starts_and_for_each_new_icon() {
        // Olex 2026-12-18: "on initial swipe liquid sloshes all around our dot and then our depth
        // around icon or text gets applied gradually squeezing out the liquid", and "shallow
        // area actually grows and not spawns all together ... It starts from shrinked icon and
        // then grown to its full size with margin". The drawn dip (its `shoal`, every step) and
        // the floor under the liquid come in together over Shallows › Rise time, the dip's area
        // growing out from the icon's middle; once in, it is worked out no more.
        let rise = [("shallow", 0.5), ("shallow_rise", 0.5)];
        let (mut t, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &rise, 1);
        let full = 0.5;
        let first = t.f(DIP + 6);
        assert!(first > 0.0 && first < 0.1 * full, "just started: {first}");
        let edge = |t: &Fluid| dip_at(t, 100.0 + 20.0, 100.0);
        assert_eq!(
            edge(&t),
            0,
            "just started: the area hasn't reached the icon's edge"
        );
        for _ in 1..30 {
            t.step();
        }
        let at_rise = t.f(DIP + 6) / full;
        assert!((at_rise - 0.632).abs() < 0.03, "after Rise time: {at_rise}");
        let mid = dip_at(&t, 100.0, 100.0);
        assert!(mid > 0, "grown out from the middle");
        for _ in 0..300 {
            t.step();
        }
        assert_eq!(t.f(DIP + 6), full, "in: as deep as Depth");
        assert_eq!(edge(&t), 255, "grown to the whole icon");
        let version = t.i(DIP);
        t.step();
        assert_eq!(t.i(DIP), version, "in: worked out no more");
        // Olex 2026-12-18: "it should raise on each item activation in swipely. So each next
        // icon starts from full depth and then reaches its shallow depth with rise time".
        t.put_f(ICONS, 104.0);
        t.step();
        assert_eq!(t.f(DIP + 6), full, "the same icon moved a little: still in");
        t.put_f(ICONS, 150.0);
        t.step();
        let next = t.f(DIP + 6);
        assert!(
            next < 0.1 * full,
            "the next icon starts from full depth: {next}"
        );
        for _ in 0..330 {
            t.step();
        }
        assert_eq!(t.f(DIP + 6), full, "and sinks to Depth");
        let (now, _w) = dot_with(&[[100.0, 100.0, 24.0, 0.0]], &[], &[], 1);
        assert_eq!(now.f(DIP + 6), full, "Rise time 0: at once");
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
            buf: words.as_mut_ptr() as *mut u8,
            ..Fluid::new()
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
        t.give(vals);
        t.step();
        let i = &t.input;
        assert_eq!(
            i.base_color as u32, 0xFF_00_FF_00,
            "Base liquid: full green dye"
        );
        assert_eq!(i.look.brightness, 0.25, "Sparkles");
        assert!(
            // 2 mm² a second on a 30 dp ripple.
            (i.look.ink_diffusion - 2f32.sqrt() / (30.0 * engine::material::MM_PER_DIP)).abs()
                < 1e-5,
            "Pouring › Spread: {}",
            i.look.ink_diffusion
        );
        assert_eq!(i.sparkles, 0.5, "the app's own share of its sparkles kept");
        let mut host = engine::host::Host::default();
        host.vals.copy_from_slice(&t.host.vals);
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
        let mut vals = engine::host::profile::values("swipely").unwrap();
        // Moving › Drift on (0 by default since engine 0.48: a liquid left alone rests).
        vals[engine::host::settings::S::DRIFT as usize] = 4.0;
        let mut t = Fluid {
            buf: words.as_mut_ptr() as *mut u8,
            ..Fluid::new()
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
        t.give(vals.clone());
        let mut times = Vec::new();
        for _ in 0..30 {
            t.step();
            times.push(t.f(SURFACE));
        }
        let i = &t.input;
        let st = &t.host.slosh();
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
        let host = &t.host;
        let body = host.body();
        assert_eq!(&v[8..12], &[body[0], body[1], body[2], host.dye()]);
        assert_eq!(
            v[12],
            host.skin_glow().strength.max(0.0) * (v[13] > 0.0) as i32 as f32
        );
        assert_eq!(v[19], 1.0);
    }

    #[test]
    fn an_item_pours_the_liquid_in_its_own_colour_and_no_buckets_go_to_the_liquid() {
        // Olex 2026-12-18: "leave buckets for goolab only". Swipely has its one liquid: an item
        // pours it in the item's own colour, however many buckets the settings hold.
        let mut host = Host::default();
        host.set("buckets", 3.0);
        host.set("ink_bucket", 2.0);
        let item = 0xFF_20_C0_40u32 as i32; // green
        let mut p = FluidInput {
            ink_color: item,
            ..FluidInput::default()
        };
        p.look.ink = 0.5;
        chip_input(&mut p, Some(&mut host));
        assert_eq!((p.bucket_count, p.pour_from), (0, 0));
        assert_eq!(p.ink_color as u32 & 0xFF_FFFF, item as u32 & 0xFF_FFFF);
        assert_eq!(
            p.ink_color as u32 >> 24,
            128,
            "as strong as Ink opacity says"
        );
        assert_eq!(p.base.colour, host.base_bucket().colour, "the app's liquid");
        // No item: the base liquid pours back.
        let mut r = FluidInput::default();
        chip_input(&mut r, Some(&mut host));
        assert_eq!(r.pour_from, 0);
    }

    fn fluid_sparkles_of(t: &Fluid) -> usize {
        match (&t.chip, t.host.chip()) {
            (Some(Chip::Ready(_)), Some(c)) => c.liquid().sparkle_count(),
            _ => 0,
        }
    }
}
