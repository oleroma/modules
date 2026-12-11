//! The Gas scene: the engine's fluid on the graphics card (`engine::gpu`), as Wall's Vinyl runs it.
//! Vinyl's jets burst from the rim of a disc (the record) into the stage's still air, and the gas
//! glows where it is dense, as Vinyl's corona does with "Corona gas: Simulation".
//!
//! As on the phone (the default): the stage is Vinyl's phone screen (1272 × 2800 design units),
//! the record sits where Vinyl puts it on the launcher's first page (big, off the top left) and
//! second (small, centred), a left drag swipes between the pages as on the home screen, and the
//! music plays or pauses: the jets run while it plays and the gas fades and rests after, as
//! Vinyl's do. The engine steps as Wall's does, every frame. Free: the disc sits on the stage and
//! a left drag moves it anywhere.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use engine::gpu::{Effects, Fluid, Step};
use rune::compose::{DeviceKey, Frame};

/// The jets (Vinyl's `gas.wgsl`) and the lab's uniforms for them.
const JETS: &str = include_str!("gas_jets.wgsl");
/// The fluid's key (one gas).
const KEY: &str = "Vinyl jets";

/// One gas setting: its label, range, step and default, and the group it is shown in.
pub struct GasSetting {
    pub group: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub default: f32,
}

/// The settings, by index (`G`). Vinyl's sliders, with Vinyl's ranges and defaults.
pub const GAS: [GasSetting; 18] = [
    // Vinyl's Jets round the rim.
    GasSetting { group: "Jets", label: "Jets round the rim", min: 6.0, max: 120.0, step: 1.0, default: 90.0 },
    // Vinyl's Jet strength, %: how hard they shoot out.
    GasSetting { group: "Jets", label: "Jet strength", min: 0.0, max: 100.0, step: 1.0, default: 50.0 },
    // Vinyl's Jet flicker, %: how fast they flare and die.
    GasSetting { group: "Jets", label: "Jet flicker", min: 0.0, max: 300.0, step: 5.0, default: 100.0 },
    // Vinyl's Turbulence, %: how much they wobble sideways.
    GasSetting { group: "Jets", label: "Turbulence", min: 0.0, max: 100.0, step: 1.0, default: 40.0 },
    // Vinyl's Gas amount, %: how much gas the jets carry.
    GasSetting { group: "Jets", label: "Gas amount", min: 0.0, max: 100.0, step: 1.0, default: 50.0 },
    // Vinyl's Swirls, %: how hard eddies are kept spinning (8 × this at 100 %).
    GasSetting { group: "Gas", label: "Swirls", min: 0.0, max: 100.0, step: 1.0, default: 50.0 },
    // Vinyl's Gas lifetime, %: how slowly the gas fades.
    GasSetting { group: "Gas", label: "Gas lifetime", min: 0.0, max: 100.0, step: 1.0, default: 50.0 },
    // How fast the flow slows, a share a second (Vinyl: 0.1).
    GasSetting { group: "Gas", label: "Drag", min: 0.0, max: 2.0, step: 0.01, default: 0.1 },
    // Cells across the stage (Vinyl: Low 128, Medium 192, High 288).
    GasSetting { group: "Gas", label: "Detail (cells across)", min: 64.0, max: 512.0, step: 16.0, default: 192.0 },
    // The solver's steps a second (Vinyl: 60).
    GasSetting { group: "Gas", label: "Steps a second", min: 30.0, max: 120.0, step: 1.0, default: 60.0 },
    // How bright the gas glows, % (Vinyl's Corona brightness).
    GasSetting { group: "Look", label: "Brightness", min: 0.0, max: 100.0, step: 1.0, default: 70.0 },
    // The disc's diameter, % of the stage's smaller side.
    GasSetting { group: "Look", label: "Disc size", min: 10.0, max: 90.0, step: 1.0, default: 45.0 },
    // How much of the energy drag and smoothing took the swirls may put back, %.
    GasSetting { group: "Effects", label: "Swirl energy", min: 0.0, max: 100.0, step: 1.0, default: 100.0 },
    // How much the flow can be squeezed, %: 0 the gas never piles up, 100 it packs freely.
    GasSetting { group: "Effects", label: "Squeeze", min: 0.0, max: 100.0, step: 1.0, default: 0.0 },
    // How fast flow along the disc's edge slows, %.
    GasSetting { group: "Effects", label: "Grip", min: 0.0, max: 100.0, step: 1.0, default: 10.0 },
    // How fast gas rises outward, % (below 0 it sinks back to the disc).
    GasSetting { group: "Effects", label: "Rise", min: -100.0, max: 100.0, step: 1.0, default: 0.0 },
    // How fast the gas blurs, %.
    GasSetting { group: "Effects", label: "Spread", min: 0.0, max: 100.0, step: 1.0, default: 50.0 },
    // How fast the disc spins, turns a minute (clockwise): its rim drags the gas round by Grip
    // (Vinyl's "Spin speed": 1, while the music plays).
    GasSetting { group: "Effects", label: "Disc spin", min: -60.0, max: 60.0, step: 1.0, default: 1.0 },
];

/// The settings by name.
#[derive(Clone, Copy)]
pub enum G {
    Bursts,
    Push,
    Flicker,
    Stir,
    Amount,
    Swirl,
    Lifetime,
    Drag,
    Cells,
    Rate,
    Brightness,
    Size,
    Share,
    Squeeze,
    Grip,
    Rise,
    Spread,
    Spin,
}

/// Vinyl's phone screen, design units.
pub const PHONE: (f32, f32) = (1272.0, 2800.0);
/// Vinyl's record on the first page (big) and the second (small): centre and diameter.
const BIG: (f32, f32, f32) = (76.0, 354.0, 2330.0);
const SMALL: (f32, f32, f32) = (636.0, 754.0, 1112.0);

/// What the window and the compositor share about the gas.
pub struct GasScene {
    pub vals: Vec<f32>,
    /// The disc's offset from the stage's middle, design units (free stage).
    pub offset: (f32, f32),
    /// The gas's clock, seconds.
    pub t: f64,
    /// Start the gas afresh on the next frame.
    pub reset: bool,
    /// As on the phone: Vinyl's screen, pages and music.
    pub phone: bool,
    /// The launcher's page, 0 (first) to 1 (second), and the one it settles on.
    pub page: f32,
    pub target: f32,
    /// A swipe in progress: the page where it started.
    pub swiping: Option<f32>,
    /// Whether the music plays.
    pub playing: bool,
    /// Vinyl's `live` (the record on, following the music in about 0.6 s) and `lingering` (the gas
    /// still showing after the music stops).
    live: f32,
    lingering: f32,
    /// The jets' clock (Vinyl's `gasT`): runs while the record is live.
    jets_t: f64,
    /// Where the phone's screen is drawn in the stage's slot, logical pixels: x, y, width, height.
    pub fit: [f32; 4],
}

impl Default for GasScene {
    fn default() -> Self {
        GasScene {
            vals: GAS.iter().map(|g| g.default).collect(),
            offset: (0.0, 0.0),
            t: 0.0,
            reset: false,
            phone: true,
            page: 1.0,
            target: 1.0,
            swiping: None,
            playing: true,
            live: 1.0,
            lingering: 1.0,
            jets_t: 0.0,
            fit: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

/// Eases `now` towards `to`, closing about two thirds of the gap each `secs` (Wall's `follow`).
fn follow(now: f32, to: f32, secs: f32, dt: f32) -> f32 {
    to + (now - to) * (-dt / secs.max(1e-3)).exp()
}

impl GasScene {
    pub fn get(&self, g: G) -> f32 {
        self.vals[g as usize]
    }

    /// The stage, design units: the phone's screen, or the slot `slot` (logical pixels) free.
    fn stage(&self, slot: (f32, f32)) -> (f32, f32) {
        if self.phone { PHONE } else { slot }
    }

    /// The disc's centre and diameter on a stage `size` design units big.
    fn disc(&self, size: (f32, f32)) -> (f32, f32, f32) {
        if self.phone {
            // Vinyl's: between the pages it slides and grows (`big`, `cx`, `cy`, `d`).
            let big = 1.0 - self.page.clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * big;
            return (mix(SMALL.0, BIG.0), mix(SMALL.1, BIG.1), mix(SMALL.2, BIG.2));
        }
        let d = size.0.min(size.1) * self.get(G::Size) / 100.0;
        (size.0 / 2.0 + self.offset.0, size.1 / 2.0 + self.offset.1, d)
    }

    /// How fast the gas fades, a share a second (Vinyl's `gasFade`).
    fn fade(&self) -> f32 {
        0.05 + 1.2 * (1.0 - self.get(G::Lifetime) / 100.0)
    }

    /// One frame `dt` seconds on: the page settles after a swipe, the music's followers ease, and
    /// the jets' clock runs. False when the gas rests (the phone's gas after the music has stopped
    /// and it has faded).
    fn tick(&mut self, dt: f32) -> bool {
        if !self.phone {
            self.live = 1.0;
            self.lingering = 1.0;
            self.jets_t = self.t;
            return true;
        }
        if self.swiping.is_none() {
            // The launcher's page snap, about a quarter of a second.
            self.page = follow(self.page, self.target, 0.08, dt);
        }
        let on = if self.playing { 1.0 } else { 0.0 };
        self.live = follow(self.live, on, 0.6, dt);
        self.lingering = follow(self.lingering, on, 1.5 / self.fade(), dt);
        let fuel = (self.get(G::Amount) - 50.0) / 40.0;
        self.jets_t += f64::from(dt * self.live * (1.0 + 0.8 * fuel.max(0.0)));
        self.lingering > 0.01
    }

    /// The step for the stage `size` big, as Vinyl's scene makes it from its sliders: the stage's
    /// still air, the disc a body moving through it.
    fn step(&self, size: (f32, f32)) -> Step {
        let (cx, cy, d) = self.disc(size);
        let lab = [
            cx,
            cy,
            d,
            self.live,
            (1.0 + (self.get(G::Amount) - 50.0) / 40.0).max(0.1),
            self.get(G::Push) / 50.0,
            self.get(G::Bursts),
            self.get(G::Flicker) / 100.0,
            self.get(G::Stir) / 100.0,
            self.jets_t as f32,
            0.0,
            0.0,
        ];
        Step {
            uniforms: bytemuck::cast_slice(&lab).to_vec(),
            rect: [0.0, 0.0, size.0, size.1],
            ring: None,
            body: Some([cx, cy, d / 2.0]),
            cells: self.get(G::Cells).round() as u32,
            rate: self.get(G::Rate),
            swirl: 8.0 * self.get(G::Swirl) / 100.0,
            fade: self.fade(),
            drag: self.get(G::Drag),
        }
    }

    /// The effects for the stage `size` big, scaled by the disc so they look the same at any size.
    fn effects(&self, size: (f32, f32)) -> Effects {
        let d = self.disc(size).2;
        let pct = |g| self.get(g) / 100.0;
        Effects {
            share: pct(G::Share),
            squeeze: pct(G::Squeeze),
            grip: pct(G::Grip) * 20.0,
            lift: pct(G::Rise) * 2.0 * d,
            spread: pct(G::Spread) * 2e-4 * d * d,
            spin: self.get(G::Spin) * std::f32::consts::TAU / 60.0 * self.live,
        }
    }
}

/// The gas's glow at the stage: reads the stage's grid between its cells (a cubic B-spline, as Wall's
/// `wall_gas` does) and lights it as Vinyl's corona does with the simulation alone.
const SHOW: &str = r#"
struct Show {
    // where the slot is in the target (px) and the target's size
    rect: vec4<f32>,
    viewport: vec2<f32>,
    encoded: f32,
    brightness: f32,
    // the stage in design units; the disc's centre and diameter
    stage: vec2<f32>,
    pad: vec2<f32>,
    disc: vec4<f32>,
    // unused
    pad2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> show: Show;
@group(0) @binding(1) var gas: texture_2d<f32>;

struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let at = (show.rect.xy + corner * show.rect.zw) / show.viewport * 2.0 - 1.0;
    return Out(vec4<f32>(at.x, -at.y, 0.0, 1.0), corner);
}

fn cell(c: vec2<i32>, n: vec2<i32>) -> vec4<f32> {
    if (c.x < 0 || c.y < 0 || c.x >= n.x || c.y >= n.y) {
        return vec4<f32>(0.0);
    }
    return textureLoad(gas, c, 0);
}

fn gas_at(p: vec2<f32>) -> vec4<f32> {
    let uv = p / show.stage;
    let n = vec2<i32>(textureDimensions(gas));
    let c = uv * vec2<f32>(n) - 0.5;
    let i = vec2<i32>(floor(c));
    let f = c - floor(c);
    let f2 = f * f;
    let f3 = f2 * f;
    let w = array<vec2<f32>, 4>(
        (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0,
        (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0,
        (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0,
        f3 / 6.0,
    );
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        var row = vec4<f32>(0.0);
        for (var x = 0; x < 4; x++) {
            row += cell(i + vec2<i32>(x - 1, y - 1), n) * w[x].x;
        }
        sum += row * w[y].y;
    }
    return sum;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = in.uv * show.stage;
    let q = (p - show.disc.xy) / max(show.disc.z * 0.5, 1.0);
    let r = length(q);
    // Vinyl's corona with the simulation alone: the gas itself is the light.
    let made = 1.0 - exp(-max(gas_at(p).x, 0.0));
    let light = 1.5 * made * made + 0.3 * made;
    let hot = smoothstep(0.5, 1.4, light) * 0.92;
    let tint = mix(vec3<f32>(1.0, 0.62, 0.32), vec3<f32>(1.0), hot);
    let a = clamp(light * show.brightness * smoothstep(0.97, 1.0, r), 0.0, 1.0);
    // The disc: the bare record.
    let disc = 1.0 - smoothstep(0.995, 1.0, r);
    let c = mix(tint * a, vec3<f32>(0.006, 0.006, 0.007), disc);
    return vec4<f32>(select(c, pow(c, vec3<f32>(1.0 / 2.2)), show.encoded > 0.5), 1.0);
}
"#;

/// What lives on one device.
struct Card {
    key: DeviceKey,
    fluid: Fluid,
    module: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    show_buf: wgpu::Buffer,
    pipelines: std::collections::HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
}

impl Card {
    fn new(device: &wgpu::Device, key: DeviceKey) -> Card {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gas show"), source: wgpu::ShaderSource::Wgsl(SHOW.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gas show"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let show_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("gas show"), size: 96, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Card { key, fluid: Fluid::new(device), module, layout, pipeline_layout, show_buf, pipelines: Default::default() }
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        let (module, layout) = (&self.module, &self.pipeline_layout);
        self.pipelines.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("gas show"),
                layout: Some(layout),
                vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        })
    }
}

/// Steps the gas and paints it at the slot; Rune draws everything else.
pub struct GasPaint {
    lab: Arc<crate::Lab>,
    card: Option<Card>,
}

impl GasPaint {
    pub fn new(lab: Arc<crate::Lab>) -> GasPaint {
        GasPaint { lab, card: None }
    }

    pub fn release(&mut self) {
        self.card = None;
    }

    /// One frame of the gas at the effect slot.
    pub fn render<St: 'static>(&mut self, f: &mut Frame<'_, St>, slot_rect: [f32; 4], scale: f32) {
        let lab = self.lab.clone();
        let mut scene = lab.gas.lock().unwrap();
        let (device, queue) = (f.device, f.queue);
        if scene.reset || self.card.as_ref().is_none_or(|c| c.key != f.device_key()) {
            self.card = Some(Card::new(device, f.device_key()));
            scene.reset = false;
            scene.t = 0.0;
        }
        let card = self.card.as_mut().unwrap();
        let slot = (slot_rect[2] / scale, slot_rect[3] / scale);
        let stage = scene.stage(slot);
        // The phone's screen, as big as fits in the slot, centred.
        let fit = if scene.phone {
            let k = (slot.0 / stage.0).min(slot.1 / stage.1);
            let (w, h) = (stage.0 * k, stage.1 * k);
            [(slot.0 - w) / 2.0, (slot.1 - h) / 2.0, w, h]
        } else {
            [0.0, 0.0, slot.0, slot.1]
        };
        scene.fit = fit;
        let mut running = true;
        if !lab.paused.load(Ordering::Relaxed) {
            scene.t += f.dt;
            running = scene.tick(f.dt as f32);
        }
        let step = scene.step(stage);
        let effects = scene.effects(stage);
        let t0 = Instant::now();
        if running
            && let Err(e) = card.fluid.step_with(device, queue, KEY, JETS, &step, &effects, scene.t)
        {
            lab.stats.lock().unwrap().note = e;
        }
        {
            let mut st = lab.stats.lock().unwrap();
            st.frames += 1;
            st.busy += t0.elapsed().as_secs_f64();
            st.gas = card.fluid.status();
        }
        let (cx, cy, d) = scene.disc(stage);
        let brightness = scene.get(G::Brightness) / 100.0;
        drop(scene);
        let Some(grid) = card.fluid.read(KEY) else { return f.draw_ui() };
        let view = grid.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gas show"),
            layout: &card.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: card.show_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            ],
        });
        let clear = f.rt.clear_color();
        f.ui.set_fade_stops(f.rt.fade_stops());
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, f.size);
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != crate::gfx::SLOT {
                return;
            }
            let [x, y, w, _] = site.instance.rect;
            // The phone's screen within the slot (the slot's logical size is `slot`).
            let k = w / slot.0.max(1.0);
            let (x, y, w, h) = (x + fit[0] * k, y + fit[1] * k, fit[2] * k, fit[3] * k);
            let show: [f32; 24] = [
                x - site.origin[0], y - site.origin[1], w, h,
                site.size[0] as f32, site.size[1] as f32, if site.srgb_blend { 1.0 } else { 0.0 }, brightness,
                stage.0, stage.1, 0.0, 0.0,
                cx, cy, d, 0.0,
                0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0,
            ];
            queue.write_buffer(&card.show_buf, 0, bytemuck::cast_slice(&show));
            pass.set_pipeline(card.pipeline(device, site.format));
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..4, 0..1);
        });
    }
}
