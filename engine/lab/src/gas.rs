//! The Gas scene: the engine's fluid on the graphics card (`engine::gpu`), as Wall's Vinyl runs it.
//! Vinyl's jets burst from the rim of a disc (the record) into the stage's still air, and the gas
//! glows where it is dense, as Vinyl's corona does with "Corona gas: Simulation". Left drag moves
//! the disc through the air, as the record slides between pages: it pushes the gas aside and
//! leaves its gas behind. The scroll wheel scales it, as the record grows and shrinks between
//! pages.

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

/// The groups the panel shows, in order, as Vinyl's sections. The names the gas shares with the
/// liquid (Cell size, Most cells, Swirl size, Steps a second, Viscosity, Eddies, Slip, Squeeze,
/// Spread) mean the same in both; Gas holds what only a gas has.
pub const GROUPS: [&str; 6] = ["Jets", "Grid", "Flow", "Gas", "Disc", "Look"];

const fn s(group: &'static str, label: &'static str, min: f32, max: f32, step: f32, default: f32) -> GasSetting {
    GasSetting { group, label, min, max, step, default }
}

/// The settings, by index (`G`). Vinyl's sliders, with Vinyl's ranges and defaults.
pub const GAS: [GasSetting; 22] = [
    // How many jets round the rim.
    s("Jets", "Jets round the rim", 6.0, 120.0, 1.0, 90.0),
    // How hard they shoot out, %.
    s("Jets", "Jet strength", 0.0, 100.0, 1.0, 50.0),
    // How wide each jet is, %: 0 thin needles, 100 broad plumes that nearly touch.
    s("Jets", "Jet thickness", 0.0, 100.0, 1.0, 50.0),
    // How fast they flare and die, %.
    s("Jets", "Jet flicker", 0.0, 300.0, 5.0, 100.0),
    // How much they wobble sideways, %.
    s("Jets", "Turbulence", 0.0, 100.0, 1.0, 40.0),
    // How much gas they carry, %.
    s("Jets", "Gas amount", 0.0, 100.0, 1.0, 50.0),
    // One cell's size, px, as the liquid's (Vinyl's 6.6: 192 across its screen).
    s("Grid", "Cell size", 2.0, 40.0, 0.1, 6.6),
    // The cost limit, as the liquid's: the grid never has more cells (a bigger stage gets bigger
    // cells).
    s("Grid", "Most cells", 2000.0, 400000.0, 1000.0, 100000.0),
    // How wide the eddies kept spinning are, cells, as the liquid's.
    s("Grid", "Swirl size", 1.0, 16.0, 0.5, 1.0),
    // How many times a second the gas moves on, at least (a faster screen steps every frame).
    s("Flow", "Steps a second", 30.0, 120.0, 1.0, 60.0),
    // How thick the flow is, %: it drags on itself, so fine swirls smooth out first.
    s("Flow", "Viscosity", 0.0, 100.0, 1.0, 0.0),
    // How hard eddies are kept spinning, % (8 × this at 100 %).
    s("Flow", "Eddies", 0.0, 100.0, 1.0, 50.0),
    // How much of the energy the carry's smoothing took the eddies may put back, %.
    s("Flow", "Swirl energy", 0.0, 100.0, 1.0, 100.0),
    // How freely it slides along the disc's edge, %, as the liquid's (100 % freely).
    s("Flow", "Slip", 0.0, 100.0, 1.0, 90.0),
    // How much the flow can be squeezed, %: 0 the gas never piles up, 100 it packs freely.
    s("Flow", "Squeeze", 0.0, 100.0, 1.0, 0.0),
    // How fast the gas blurs into the air, %.
    s("Flow", "Spread", 0.0, 100.0, 1.0, 50.0),
    // How fast the flow slows, a share a second.
    s("Gas", "Drag", 0.0, 2.0, 0.01, 0.1),
    // How fast gas rises outward, % (below 0 it sinks back to the disc).
    s("Gas", "Rise", -100.0, 100.0, 1.0, 0.0),
    // How slowly the gas fades, %.
    s("Gas", "Gas lifetime", 0.0, 100.0, 1.0, 50.0),
    // The disc's diameter, % of the stage's smaller side.
    s("Disc", "Disc size", 10.0, 90.0, 1.0, 45.0),
    // How fast the disc spins, turns a minute (clockwise): its rim drags the gas round.
    s("Disc", "Disc spin", -60.0, 60.0, 1.0, 1.0),
    // How bright the gas glows, %.
    s("Look", "Brightness", 0.0, 100.0, 1.0, 70.0),
];

/// The settings by name, in [`GAS`]'s order.
#[derive(Clone, Copy)]
pub enum G {
    Bursts,
    Push,
    Thickness,
    Flicker,
    Stir,
    Amount,
    Cell,
    MostCells,
    SwirlSize,
    Rate,
    Viscosity,
    Eddies,
    Share,
    Slip,
    Squeeze,
    Spread,
    Drag,
    Rise,
    Lifetime,
    Size,
    Spin,
    Brightness,
}

/// What the window and the compositor share about the gas.
pub struct GasScene {
    pub vals: Vec<f32>,
    /// The disc's offset from the stage's middle, design units.
    pub offset: (f32, f32),
    /// The gas's clock, seconds.
    pub t: f64,
    /// Start the gas afresh on the next frame.
    pub reset: bool,
}

impl Default for GasScene {
    fn default() -> Self {
        GasScene { vals: GAS.iter().map(|g| g.default).collect(), offset: (0.0, 0.0), t: 0.0, reset: false }
    }
}

impl GasScene {
    pub fn get(&self, g: G) -> f32 {
        self.vals[g as usize]
    }

    /// The disc's centre and diameter on a stage `size` design units big.
    fn disc(&self, size: (f32, f32)) -> (f32, f32, f32) {
        let d = size.0.min(size.1) * self.get(G::Size) / 100.0;
        (size.0 / 2.0 + self.offset.0, size.1 / 2.0 + self.offset.1, d)
    }

    /// The step for the stage `size` big, as Vinyl's scene makes it from its sliders: the stage's
    /// still air, the disc a body moving through it.
    fn step(&self, size: (f32, f32)) -> Step {
        let (cx, cy, d) = self.disc(size);
        let lab = [
            cx,
            cy,
            d,
            1.0,
            (1.0 + (self.get(G::Amount) - 50.0) / 40.0).max(0.1),
            self.get(G::Push) / 50.0,
            self.get(G::Bursts),
            self.get(G::Flicker) / 100.0,
            self.get(G::Stir) / 100.0,
            self.t as f32,
            self.get(G::Thickness) / 100.0,
            0.0,
        ];
        Step {
            uniforms: bytemuck::cast_slice(&lab).to_vec(),
            rect: [0.0, 0.0, size.0, size.1],
            ring: None,
            body: Some([cx, cy, d / 2.0]),
            cells: engine::gpu::cells_across(size.0, size.1, self.get(G::Cell), self.get(G::MostCells)),
            rate: self.get(G::Rate),
            swirl: 8.0 * self.get(G::Eddies) / 100.0,
            fade: 0.05 + 1.2 * (1.0 - self.get(G::Lifetime) / 100.0),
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
            grip: (1.0 - pct(G::Slip)) * 20.0,
            lift: pct(G::Rise) * 2.0 * d,
            spread: pct(G::Spread) * 2e-4 * d * d,
            spin: self.get(G::Spin) * std::f32::consts::TAU / 60.0,
            viscosity: pct(G::Viscosity) * 2e-4 * d * d,
            swirl_size: self.get(G::SwirlSize),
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
        let stage = (slot_rect[2] / scale, slot_rect[3] / scale);
        if !lab.paused.load(Ordering::Relaxed) {
            scene.t += f.dt;
        }
        let step = scene.step(stage);
        let effects = scene.effects(stage);
        let t0 = Instant::now();
        if let Err(e) = card.fluid.step_with(device, queue, KEY, JETS, &step, &effects, scene.t) {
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
            let [x, y, w, h] = site.instance.rect;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gas_setting_shows_in_one_of_the_panel_groups() {
        for g in &GAS {
            assert!(GROUPS.contains(&g.group), "{} is in no shown group ({})", g.label, g.group);
        }
    }
}
