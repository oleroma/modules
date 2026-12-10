//! The fluid on the graphics card (feature `gpu`): a stable-fluids solver (Stam) as small fragment
//! passes over full-float grids, for grids far bigger than the processor could step each frame.
//!
//! Each step slows the flow by drag, keeps eddies spinning with the energy smoothing and drag took
//! (never more), adds the app's sources and forces, lets gas rise, slows the flow along walls,
//! carries the flow along itself (sharp, fast gas traced in short hops), makes it incompressible
//! or, with [`Effects::squeeze`], a gas whose pressure rises as it is crushed (one pressure solve
//! by over-relaxed Gauss-Seidel sweeps, implicit so stable at any squeeze) and carries the gas
//! along the flow, packing it where the flow is squeezed.
//! Started as Wall's gas (oleroma/Wall `core/wall/src/gas.rs`). A grid is a rectangle or a ring round a shape (log-polar: fine near the
//! inside, its cells growing outward, joined up round it).
//!
//! The app gives each fluid its WGSL: binding 0 (its own uniforms, whose bytes it hands over in
//! [`Step::uniforms`]) and `fn gas_source(p: vec2<f32>) -> vec4<f32>`, which at a point in design
//! units gives the gas added a second, the force (x, y, design units a second squared) and how
//! solid the point is (0 open to 1 wall). Shaders then read [`Fluid::read`]: density, flow in
//! design units a second, spin.

use std::collections::HashMap;

/// The grid's uniforms, bindings and full-grid triangle; the app's WGSL comes after it.
const HEAD: &str = include_str!("head.wgsl");
/// The passes.
const SOLVER: &str = include_str!("solver.wgsl");

/// The passes, in the order of [`Pass`].
const PASSES: [&str; 10] = [
    "sim_force",
    "sim_advect",
    "sim_div",
    "sim_hold",
    "sim_red",
    "sim_black",
    "sim_project",
    "sim_dye",
    "sim_pack",
    "sim_out",
];

/// One of the solver's passes (its index in [`PASSES`]).
#[derive(Clone, Copy)]
enum Pass {
    Force,
    Advect,
    Div,
    Hold,
    Red,
    Black,
    Project,
    Dye,
    Pack,
    Out,
}

// The grids, by index.
const V: [usize; 2] = [0, 1];
const D: [usize; 2] = [2, 3];
const P: [usize; 2] = [4, 5];
const AUX: usize = 6;
const READ: usize = 7;
const GRIDS: usize = 8;

/// The solver's grids: full floats, so nothing it holds overflows or drifts by rounding. The
/// pressure (now and as the step started) and the gas take only the channels they use: the
/// sweeps read and write the pressure many times a step.
const GRID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const PRESSURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
const GAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The grid shaders read: half floats, which every device filters.
const READ_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Pressure sweeps a step (each a red and a black half), and how far each cell moves past what
/// its neighbours ask (1 is plain Gauss-Seidel; near 2 settles fastest on big grids).
const SWEEPS: usize = 10;
const OVER_RELAX: f32 = 1.7;
/// At most this many steps a frame; a longer gap (the screen was off) skips ahead.
const MAX_STEPS: u32 = 4;
/// The app's uniforms go first in the buffer, up to this many bytes; the grid's own follow.
pub const APP_UNIFORMS_MAX: usize = 512;
/// The grid's own uniforms: seven `vec4<f32>`.
const SIM_BYTES: usize = 112;
const BUFFER_BYTES: usize = APP_UNIFORMS_MAX + SIM_BYTES;
/// Cells across, at least and at most; rows out, the same.
const CELLS_MIN: u32 = 8;
const CELLS_MAX: u32 = 2048;
const ROWS_MAX: f32 = 1024.0;
/// A ring's outer radius is at least this much its inner one.
const RING_MIN_RATIO: f32 = 1.05;
/// Steps a second, at least and at most.
const RATE_MIN: f32 = 1.0;
const RATE_MAX: f32 = 120.0;
/// A gap this long (seconds) starts the clock again instead of catching up.
const GAP_S: f64 = 2.0;

/// How many steps to run at time `t`, and the time stepped to. The first step, and the one after
/// a gap or a jump back in time, always runs: working it out as `t - (t - dt)` lost it to rounding
/// once `t` grew, and then the gas never started.
fn plan(last: Option<f64>, t: f64, dt: f64) -> (u32, f64) {
    match last {
        Some(last) if t >= last && t - last < GAP_S => {
            let steps = ((t - last) / dt).floor() as u32;
            if steps > MAX_STEPS {
                (MAX_STEPS, t)
            } else {
                (steps, last + f64::from(steps) * dt)
            }
        }
        _ => (1, t),
    }
}

/// What the gas does besides flowing: each 0 is off. [`Fluid::step`] steps with these all off but
/// [`Effects::share`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// How much of the energy drag and the carry's smoothing took that swirl may put back, 0 to 1.
    pub share: f32,
    /// How much the flow can be squeezed, 0 (never: the gas can't pile up) to 1 (as soft as it
    /// goes: its pressure waves move two cells a step). Crushed gas pushes back, the
    /// softer the slower.
    pub squeeze: f32,
    /// How fast flow along a wall slows, a second.
    pub grip: f32,
    /// How fast gas rises along the grid's y (a ring: outward), design units a second² for each
    /// unit of gas.
    pub lift: f32,
    /// How fast the gas blurs, design units² a second.
    pub spread: f32,
    /// How fast the solid spins round the grid's middle, radians a second (above 0 clockwise on
    /// a screen whose y runs down): it drags the gas along its edge by [`Effects::grip`].
    pub spin: f32,
    /// How much the gas feels its grid (and the solid it is round) speed up, slow down and grow,
    /// 0 (it rides along) to 1: it sloshes the other way and flows round the solid.
    pub inertia: f32,
}

impl Default for Effects {
    fn default() -> Effects {
        Effects {
            share: 1.0,
            squeeze: 0.0,
            grip: 0.0,
            lift: 0.0,
            spread: 0.0,
            spin: 0.0,
            inertia: 0.0,
        }
    }
}

/// How soft the flow is to squeeze, 1 / (c dt)² with c its pressure waves' speed in cells a step:
/// 0 at no squeeze, 1/4 at full (waves two cells a step).
fn softness(squeeze: f32) -> f32 {
    let s = squeeze.clamp(0.0, 1.0);
    0.25 * s * s
}

/// One step's settings, from the app.
pub struct Step {
    /// The bytes of the app's binding 0, at most [`APP_UNIFORMS_MAX`].
    pub uniforms: Vec<u8>,
    /// The grid's rectangle in design units.
    pub rect: [f32; 4],
    /// A ring's inner and outer radius, round the rectangle's centre.
    pub ring: Option<[f32; 2]>,
    pub cells: u32,
    pub rate: f32,
    pub swirl: f32,
    pub fade: f32,
    pub drag: f32,
}

impl Step {
    /// The ring's radii as stepped: the inner at least 1, the outer a little past it.
    fn ring(&self) -> Option<[f32; 2]> {
        self.ring.map(|[a, b]| {
            let inner = a.max(1.0);
            [inner, b.max(inner * RING_MIN_RATIO)]
        })
    }

    /// Cells across and rows out. A ring's cells are square: as many rows as a cell's width fits
    /// in the log of the radii's ratio.
    fn size(&self) -> [u32; 2] {
        let cells = self.cells.clamp(CELLS_MIN, CELLS_MAX);
        let rows = match self.ring() {
            Some([a, b]) => (b / a).ln() / std::f32::consts::TAU * cells as f32,
            None => self.rect[3] / self.rect[2].max(1e-3) * cells as f32,
        };
        [cells, rows.round().clamp(CELLS_MIN as f32, ROWS_MAX) as u32]
    }

    /// The grid's own uniforms for a grid `size` stepped every `dt` seconds.
    fn sim_block(&self, e: &Effects, m: &Motion, size: [u32; 2], dt: f32) -> [f32; 28] {
        let r = self.rect;
        let (corner, ring_k) = match self.ring() {
            Some([a, b]) => (
                [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0],
                [1.0, a, b, (b / a).ln()],
            ),
            None => ([r[0], r[1]], [0.0; 4]),
        };
        [
            size[0] as f32,
            size[1] as f32,
            dt,
            r[2] / size[0] as f32,
            corner[0],
            corner[1],
            r[2],
            r[3],
            self.swirl.max(0.0),
            self.fade.max(0.0),
            self.drag.max(0.0),
            e.share.clamp(0.0, 1.0),
            ring_k[0],
            ring_k[1],
            ring_k[2],
            ring_k[3],
            softness(e.squeeze),
            m.grow,
            e.grip.max(0.0),
            e.lift,
            e.spread.max(0.0),
            OVER_RELAX,
            m.moving[0],
            m.moving[1],
            e.spin,
            0.0,
            0.0,
            0.0,
        ]
    }

    /// Where the grid is: its middle (a ring's centre, else its corner) and its scale.
    fn place(&self) -> [f32; 3] {
        let r = self.rect;
        match self.ring() {
            Some([a, _]) => [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, a],
            None => [r[0], r[1], r[2].max(1e-3)],
        }
    }
}

/// One fluid's grids and passes.
struct Sim {
    size: [u32; 2],
    ring: bool,
    views: Vec<wgpu::TextureView>,
    grids: Vec<wgpu::Texture>,
    pipelines: Vec<wgpu::RenderPipeline>,
    uniforms: wgpu::Buffer,
    /// The app's uniforms' size, bytes (its binding's size).
    app_bytes: u64,
    binds: HashMap<(usize, usize), wgpu::BindGroup>,
    v: usize,
    d: usize,
    p: usize,
    /// The time of the last step, seconds.
    last: Option<f64>,
    /// Steps taken, for the status.
    steps: u64,
    /// When the grid was last stepped and where it was then ([`Step::place`]), to tell how it
    /// moves.
    was: Option<(f64, [f32; 3])>,
    /// How it was moving then.
    moving: Motion,
}

/// How the grid moves between frames, as the thing it is round moves and scales; or, a frame on,
/// how that changed (its acceleration).
#[derive(Clone, Copy, Default)]
struct Motion {
    /// Its middle's velocity, design units a second (or its change, a second²).
    moving: [f32; 2],
    /// How fast it grows: its scale's log, a second (or its change, a second²).
    grow: f32,
}

impl Motion {
    /// From where the grid was (`was`, at a time) to where it is (`now`, at `t`). A gap (the first
    /// frame, the screen off) counts as still: the grid jumped, it didn't sweep through the gas.
    fn between(was: Option<(f64, [f32; 3])>, t: f64, now: [f32; 3]) -> Motion {
        match was {
            Some((then, p)) if t > then && t - then < GAP_S => {
                let dt = (t - then) as f32;
                Motion {
                    moving: [(now[0] - p[0]) / dt, (now[1] - p[1]) / dt],
                    grow: (now[2] / p[2].max(1e-6)).max(1e-6).ln() / dt,
                }
            }
            _ => Motion::default(),
        }
    }

    /// The push the gas feels, `inertia` (0 to 1) of the grid's change from moving `before` to
    /// moving `self` over `span` seconds, the other way. None after a gap: it jumped.
    fn felt(&self, before: &Motion, span: Option<f32>, inertia: f32) -> Motion {
        match span {
            Some(dt) if dt > 0.0 => {
                let k = -inertia.clamp(0.0, 1.0) / dt;
                Motion {
                    moving: [
                        k * (self.moving[0] - before.moving[0]),
                        k * (self.moving[1] - before.moving[1]),
                    ],
                    grow: k * (self.grow - before.grow),
                }
            }
            _ => Motion::default(),
        }
    }
}

/// A fluid made for a key: its grids, or why its WGSL didn't compile.
type Made = Result<Sim, String>;

/// The solver's shared parts, and each fluid by key.
pub struct Fluid {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sims: HashMap<String, Made>,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn grid_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl Fluid {
    pub fn new(device: &wgpu::Device) -> Fluid {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluid"),
            entries: &[
                uniform_entry(0),
                uniform_entry(1),
                grid_entry(2),
                grid_entry(4),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluid"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Fluid {
            layout,
            pipeline_layout,
            sims: HashMap::new(),
        }
    }

    /// Each fluid's grid and steps so far, one line each (the key up to its first `|`).
    pub fn status(&self) -> String {
        let mut out: Vec<String> = self
            .sims
            .iter()
            .map(|(key, sim)| {
                let name = key.split('|').next().unwrap_or(key);
                match sim {
                    Ok(s) => format!(
                        "Gas {name}: {}×{} cells{}, {} steps, at {:.1} s",
                        s.size[0],
                        s.size[1],
                        if s.ring { " (ring)" } else { "" },
                        s.steps,
                        s.last.unwrap_or(0.0)
                    ),
                    Err(_) => format!("Gas {name}: didn't compile"),
                }
            })
            .collect();
        out.sort();
        out.join("\n")
    }

    /// The grid shaders read for fluid `key` (density, flow, spin), once it has stepped.
    pub fn read(&self, key: &str) -> Option<&wgpu::Texture> {
        let sim = self.sims.get(key)?.as_ref().ok()?;
        sim.last.map(|_| &sim.grids[READ])
    }

    /// Steps fluid `key` up to time `t` (seconds) with no [`Effects`] but swirl's. `wgsl` is the
    /// app's part of its shader. The error, the first time its shader doesn't compile.
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        wgsl: &str,
        s: &Step,
        t: f64,
    ) -> Result<(), String> {
        self.step_with(device, queue, key, wgsl, s, &Effects::default(), t)
    }

    /// [`Fluid::step`] with effects `e`.
    #[allow(clippy::too_many_arguments)]
    pub fn step_with(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        wgsl: &str,
        s: &Step,
        e: &Effects,
        t: f64,
    ) -> Result<(), String> {
        let size = s.size();
        let ring = s.ring().is_some();
        let fresh = !matches!(self.sims.get(key),
            Some(Ok(sim)) if sim.size == size && sim.ring == ring);
        if fresh && !matches!(self.sims.get(key), Some(Err(_))) {
            let made = self.make(device, key, wgsl, size, ring, s.uniforms.len());
            let failed = made.as_ref().err().cloned();
            self.sims.insert(key.to_owned(), made);
            if let Some(e) = failed {
                return Err(e);
            }
        }
        let Some(Ok(sim)) = self.sims.get_mut(key) else {
            return Ok(());
        };
        let dt = 1.0 / f64::from(s.rate.clamp(RATE_MIN, RATE_MAX));
        let (steps, last) = plan(sim.last, t, dt);
        if steps == 0 {
            return Ok(());
        }
        sim.last = Some(last);
        sim.steps += u64::from(steps);
        let place = s.place();
        let moving = Motion::between(sim.was, t, place);
        let span = match sim.was {
            Some((then, _)) if t > then && t - then < GAP_S => Some((t - then) as f32),
            _ => None,
        };
        let motion = moving.felt(&sim.moving, span, e.inertia);
        sim.was = Some((t, place));
        sim.moving = moving;

        let mut bytes = vec![0u8; BUFFER_BYTES];
        let n = s.uniforms.len().min(APP_UNIFORMS_MAX);
        bytes[..n].copy_from_slice(&s.uniforms[..n]);
        for (i, v) in s.sim_block(e, &motion, size, dt as f32).iter().enumerate() {
            let at = APP_UNIFORMS_MAX + i * 4;
            bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        queue.write_buffer(&sim.uniforms, 0, &bytes);

        let mut run = Run {
            device,
            layout: &self.layout,
            encoder: device.create_command_encoder(&Default::default()),
        };
        for _ in 0..steps {
            sim.step_once(&mut run, softness(e.squeeze) > 0.0);
        }
        run.pass(sim, Pass::Out, D[sim.d], V[sim.v], READ);
        queue.submit([run.encoder.finish()]);
        Ok(())
    }

    fn make(
        &self,
        device: &wgpu::Device,
        key: &str,
        wgsl: &str,
        size: [u32; 2],
        ring: bool,
        app_bytes: usize,
    ) -> Made {
        let code = format!("{HEAD}\n{wgsl}\n{SOLVER}");
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(key),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let pipelines: Vec<wgpu::RenderPipeline> = PASSES
            .iter()
            .map(|fs| {
                let format = match *fs {
                    "sim_out" => READ_FORMAT,
                    "sim_hold" | "sim_red" | "sim_black" => PRESSURE_FORMAT,
                    "sim_dye" | "sim_pack" => GAS_FORMAT,
                    _ => GRID_FORMAT,
                };
                self.pipeline(device, &module, fs, format)
            })
            .collect();
        if let Some(e) = pollster_block_on(scope.pop()) {
            return Err(format!("fluid {key} didn't compile: {e}"));
        }
        let grids: Vec<wgpu::Texture> = (0..GRIDS)
            .map(|i| {
                grid(
                    device,
                    size,
                    match i {
                        READ => READ_FORMAT,
                        _ if P.contains(&i) => PRESSURE_FORMAT,
                        _ if D.contains(&i) => GAS_FORMAT,
                        _ => GRID_FORMAT,
                    },
                )
            })
            .collect();
        let views = grids
            .iter()
            .map(|g| g.create_view(&Default::default()))
            .collect();
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fluid"),
            size: BUFFER_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // A binding's size is a whole number of 16-byte rows.
        let app_bytes = (app_bytes.clamp(16, APP_UNIFORMS_MAX) as u64).div_ceil(16) * 16;
        Ok(Sim {
            size,
            ring,
            views,
            grids,
            pipelines,
            uniforms,
            app_bytes,
            binds: HashMap::new(),
            v: 0,
            d: 0,
            p: 0,
            last: None,
            steps: 0,
            was: None,
            moving: Motion::default(),
        })
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        fs: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("sim_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn grid(device: &wgpu::Device, size: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fluid grid"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        // Copied out too: tests read the grid back.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Waits for a future that is ready at once (wgpu's error scopes on native).
fn pollster_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut f = std::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = f.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

/// What a frame's passes are recorded with.
struct Run<'a> {
    device: &'a wgpu::Device,
    layout: &'a wgpu::BindGroupLayout,
    encoder: wgpu::CommandEncoder,
}

impl Sim {
    /// One step: forces, the flow carried, divergence, the pressure solved, the flow made
    /// incompressible (or pushed by its pressure), the gas carried, and packed where squeezable.
    fn step_once(&mut self, run: &mut Run, soft: bool) {
        let (v, d) = (self.v, self.d);
        run.pass(self, Pass::Force, V[v], AUX, V[1 - v]);
        run.pass(self, Pass::Advect, V[1 - v], AUX, V[v]);
        run.pass(self, Pass::Div, V[v], D[d], AUX);
        run.pass(self, Pass::Hold, P[self.p], V[v], P[1 - self.p]);
        self.p = 1 - self.p;
        for _ in 0..SWEEPS {
            let p = self.p;
            run.pass(self, Pass::Red, P[p], AUX, P[1 - p]);
            run.pass(self, Pass::Black, P[1 - p], AUX, P[p]);
        }
        run.pass(self, Pass::Project, V[v], P[self.p], V[1 - v]);
        self.v = 1 - v;
        run.pass(self, Pass::Dye, D[d], V[self.v], D[1 - d]);
        if soft {
            run.pass(self, Pass::Pack, D[1 - d], P[self.p], D[d]);
        } else {
            self.d = 1 - d;
        }
    }
}

impl Run<'_> {
    /// Pass `which` from grids `a` and `b` into grid `into`.
    fn pass(&mut self, sim: &mut Sim, which: Pass, a: usize, b: usize, into: usize) {
        let (uniforms, views, app_bytes) = (&sim.uniforms, &sim.views, sim.app_bytes);
        let (device, layout) = (self.device, self.layout);
        let bind = sim.binds.entry((a, b)).or_insert_with(|| {
            let block = |offset, size| {
                wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: uniforms,
                    offset,
                    size: wgpu::BufferSize::new(size),
                })
            };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fluid"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: block(0, app_bytes),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: block(APP_UNIFORMS_MAX as u64, SIM_BYTES as u64),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[a]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&views[b]),
                    },
                ],
            })
        });
        let mut pass = self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(PASSES[which as usize]),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &sim.views[into],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&sim.pipelines[which as usize]);
        pass.set_bind_group(0, &*bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gas_starts_whenever_it_is_first_stepped() {
        // Late in the wallpaper's life the first step was lost to rounding, every frame.
        for i in 0..10_000 {
            let t = 100.0 + f64::from(i) * 0.0137;
            assert_eq!(plan(None, t, 1.0 / 60.0), (1, t), "at {t} s");
            assert_eq!(
                plan(Some(t - 5.0), t, 1.0 / 60.0),
                (1, t),
                "after a gap, at {t} s"
            );
        }
    }

    #[test]
    fn the_gas_steps_at_its_own_rate_and_skips_ahead_after_a_stall() {
        let dt = 0.25;
        assert_eq!(plan(Some(10.0), 10.1, dt), (0, 10.0));
        assert_eq!(plan(Some(10.0), 10.6, dt), (2, 10.5));
        assert_eq!(plan(Some(10.0), 11.9, dt), (MAX_STEPS, 11.9));
        assert_eq!(
            plan(Some(10.0), 9.0, dt),
            (1, 9.0),
            "back in time starts again"
        );
    }
}
