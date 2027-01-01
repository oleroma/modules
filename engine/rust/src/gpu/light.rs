//! The light behind a gas's solid ([`Lamp`], light.wgsl): beams from its rim that show only where
//! there is gas, dimmed by the gas they went through, and scattered on inside it, so a thick cloud
//! glows from within and throws a shadow behind it.
//!
//! It is made to cost little beside the gas: the beams are [`RAYS`] rays, whatever the gas's grid;
//! what scatters is soft, so it is solved on a grid of at most [`CELLS_MOST`] cells; and only the
//! picture it makes ([`Light::shown`]) is as fine as the gas.

use super::{f32_bytes, grid, READ_FORMAT};
use std::collections::HashMap;

/// Rays round the lamp and places along each (written into light.wgsl).
pub const RAYS: usize = 1024;
const PLACES: usize = 256;
/// After how many changes the rim light's bumps come again (written into light.wgsl).
pub const BUMPS_AGAIN: u32 = 256;
/// The most cells the scattered light is solved on: six times as many looked the same, to 4 steps of
/// 8-bit colour, and cost several times as much.
const CELLS_MOST: f32 = 5_000.0;
/// The fewest cells it has each way.
const CELLS_LEAST: f32 = 4.0;
/// The levels whose rays go through the medium itself; the longer are joined from them.
const TRACED: u32 = 2;
/// Each way light goes is solved a quarter turn at a time.
const TURNS: u32 = 4;
/// A workgroup's cells each way, and its rays.
const GROUP: u32 = 8;
const RAYS_GROUP: u32 = 32;
/// Bytes a ray takes: four half floats.
const RAY_BYTES: u64 = 8;

/// The light now, and the gas it goes through. Lengths are design units.
#[derive(Clone, Debug)]
pub struct Lamp {
    /// The light that leaves the rim round it, [`RAYS`] places clockwise from the left, 1 as bright
    /// as white is: the beams' and the rim light's.
    pub rim: Vec<[f32; 2]>,
    /// Its colour, linear.
    pub colour: [f32; 3],
    /// The gas's own colour, linear, where it carries none.
    pub gas: [f32; 3],
    /// How far from the rim the light has faded to half; endless: it only spreads.
    pub falloff: f32,
    /// How far the rim light's edge bulges out and dents in, a share of that, 0..1.
    pub bulge: f32,
    /// How big a bulge is, how much finer ones ride on it (0..1), and how many times each has turned
    /// into another (the bumps come again after [`BUMPS_AGAIN`]).
    pub bump: f32,
    pub detail: f32,
    pub bumps: f32,
    /// Which bumps they are.
    pub seed: u32,
    /// How far light gets through gas as thick as 1 before a third of it is left (1 / e).
    pub reach: f32,
    /// How much of the light the gas stops goes on inside it, 0..1; the rest leaves it.
    pub inside: f32,
    /// How far off the screen the thickest gas stands, for the light to shade it round; 0 flat.
    pub relief: f32,
    /// How thick the dust in the air is, everywhere: beams show in it where there is no gas.
    pub dust: f32,
    /// The gas's grid (left, top, width, height), and the solid (centre and radius) the lamp is
    /// behind.
    pub rect: [f32; 4],
    pub body: [f32; 3],
}

impl Lamp {
    /// The coarse grid's cells each way: square ones, at most [`CELLS_MOST`].
    fn cells(&self) -> [u32; 2] {
        let [w, h] = [self.rect[2].max(1e-3), self.rect[3].max(1e-3)];
        let cell = (w * h / CELLS_MOST).sqrt();
        [w, h].map(|x| (x / cell).floor().max(CELLS_LEAST) as u32)
    }

    fn block(&self, cells: [u32; 2]) -> [f32; 28] {
        let [x, y, w, h] = self.rect;
        let [cx, cy, r] = self.body;
        // As far as the grid's furthest corner.
        let far = (cx - x).max(x + w - cx).hypot((cy - y).max(y + h - cy));
        let [across, down] = cells.map(|n| n as f32);
        let ([lr, lg, lb], [gr, gg, gb]) = (self.colour, self.gas);
        #[rustfmt::skip]
        let block = [
            x, y, w, h,
            cx, cy, r, far.max(r * 1.01),
            lr, lg, lb, self.inside,
            gr, gg, gb, 1.0 / self.reach.max(1e-3),
            across, down, w / across, h / down,
            self.dust, 1.0 / self.falloff.max(1e-3), self.detail, self.seed as f32,
            self.bulge, 1.0 / self.bump.max(1e-3), self.bumps, self.relief,
        ];
        block
    }
}

/// What a pass binds: the numbers are light.wgsl's.
type Bound<'a> = (u32, wgpu::BindingResource<'a>);

struct Passes {
    beams: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    trace: wgpu::ComputePipeline,
    extend: wgpu::ComputePipeline,
    top: wgpu::ComputePipeline,
    merge: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
    glow: wgpu::ComputePipeline,
    shown: wgpu::ComputePipeline,
}

/// A pass ready to run.
struct Ready {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    groups: [u32; 2],
}

/// One gas's light: its grids, and its passes bound to them.
struct Lit {
    /// The gas's grid and its colour these passes read.
    of: (wgpu::Texture, Option<wgpu::Texture>),
    cells: [u32; 2],
    lamp: wgpu::Buffer,
    rim: wgpu::Buffer,
    shown: wgpu::Texture,
    passes: Vec<Ready>,
}

/// The lights of the gases on one device, each by its gas's key.
pub struct Light {
    /// Made with the first light.
    passes: Option<Passes>,
    lit: HashMap<String, Lit>,
}

impl Light {
    pub fn new() -> Light {
        Light {
            passes: None,
            lit: HashMap::new(),
        }
    }

    /// The light gas `key` sends to the eye ([`READ_FORMAT`], linear, a texel a cell of its grid), to
    /// add to its picture; none with no lamp.
    pub fn shown(&self, key: &str) -> Option<&wgpu::Texture> {
        self.lit.get(key).map(|l| &l.shown)
    }

    /// Puts gas `key`'s light out.
    pub fn out(&mut self, key: &str) {
        self.lit.remove(key);
    }

    /// Lights gas `key`, whose grid is `gas` and which carries `colour`.
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        (gas, colour): (&wgpu::Texture, Option<&wgpu::Texture>),
        lamp: &Lamp,
        times: Option<wgpu::ComputePassTimestampWrites>,
    ) {
        let cells = lamp.cells();
        let fits = |l: &Lit| l.of.0 == *gas && l.of.1.as_ref() == colour && l.cells == cells;
        if !self.lit.get(key).is_some_and(fits) {
            let passes = self.passes.get_or_insert_with(|| Passes::new(device));
            let made = Lit::new(device, queue, passes, (gas, colour), cells, lamp);
            self.lit.insert(key.to_owned(), made);
        }
        let Some(lit) = self.lit.get(key) else { return };
        queue.write_buffer(&lit.lamp, 0, &f32_bytes(&lamp.block(cells)));
        let mut rim = lamp.rim.clone();
        rim.resize(RAYS, [0.0; 2]);
        queue.write_buffer(&lit.rim, 0, &f32_bytes(rim.as_flattened()));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gas light"),
                timestamp_writes: times,
            });
            for r in &lit.passes {
                pass.set_pipeline(&r.pipeline);
                pass.set_bind_group(0, &r.group, &[]);
                pass.dispatch_workgroups(r.groups[0], r.groups[1], 1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

impl Default for Light {
    fn default() -> Self {
        Light::new()
    }
}

impl Passes {
    fn new(device: &wgpu::Device) -> Passes {
        let source = format!(
            "const RAYS: i32 = {RAYS};\nconst PLACES: i32 = {PLACES};\n\
             const AGAIN: i32 = {BUMPS_AGAIN};\n{}",
            include_str!("light.wgsl")
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gas light"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Passes {
            beams: pipeline("cs_beams"),
            fill: pipeline("cs_fill"),
            trace: pipeline("cs_trace"),
            extend: pipeline("cs_extend"),
            top: pipeline("cs_top"),
            merge: pipeline("cs_merge"),
            gather: pipeline("cs_gather"),
            glow: pipeline("cs_glow"),
            shown: pipeline("cs_shown"),
        }
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    bytes: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn ready(
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    bound: &[Bound],
    size: [u32; 2],
    group: [u32; 2],
) -> Ready {
    let entries: Vec<_> = bound
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    Ready {
        pipeline: pipeline.clone(),
        group: device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gas light"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        }),
        groups: [0, 1].map(|k| size[k].div_ceil(group[k])),
    }
}

/// The cells along and across quarter turn `turn` of a grid.
fn turned(cells: [u32; 2], turn: u32) -> [u32; 2] {
    if turn < 2 {
        cells
    } else {
        [cells[1], cells[0]]
    }
}

/// The level whose rays cross `along` cells.
fn top_level(along: u32) -> u32 {
    along.next_power_of_two().trailing_zeros()
}

/// How many rays a row has at level `n`, and how many cones.
fn rays_a_row(along: u32, n: u32) -> u32 {
    along.div_ceil(1 << n) * ((1 << n) + 1)
}
fn cones_a_row(along: u32, n: u32) -> u32 {
    along.div_ceil(1 << n) << n
}

/// The cascades' memory, shared by the four quarter turns: each level's rays, and two levels' cones.
struct Cascades {
    rays: Vec<wgpu::Buffer>,
    cones: [wgpu::Buffer; 2],
    sum: wgpu::Buffer,
}

impl Cascades {
    fn new(device: &wgpu::Device, cells: [u32; 2]) -> Cascades {
        let both = [cells, turned(cells, 2)];
        let most = |a_row: fn(u32, u32) -> u32, n: u32| {
            both.map(|[along, across]| u64::from(a_row(along, n)) * u64::from(across))
                .into_iter()
                .max()
                .unwrap_or(1)
                * RAY_BYTES
        };
        let top = top_level(cells[0].max(cells[1]));
        let storage = |label, bytes| buffer(device, label, bytes, wgpu::BufferUsages::STORAGE);
        let widest = (0..=top).map(|n| most(cones_a_row, n)).max().unwrap_or(1);
        Cascades {
            rays: (0..=top)
                .map(|n| storage("light rays", most(rays_a_row, n)))
                .collect(),
            cones: [0, 1].map(|_| storage("light cones", widest)),
            sum: storage("light sum", u64::from(cells[0] * cells[1]) * 16),
        }
    }

    /// Quarter turn `turn`'s passes over `medium`, cells `cell` big.
    fn turn(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        passes: &Passes,
        (medium, sampler): (&wgpu::TextureView, &wgpu::Sampler),
        turn: u32,
        [along, across]: [u32; 2],
        cell: f32,
    ) -> Vec<Ready> {
        let top = top_level(along);
        let levels: Vec<_> = (0..=top)
            .map(|n| {
                let b = buffer(device, "light level", 32, wgpu::BufferUsages::UNIFORM);
                let words = [turn, n, along, across, cell.to_bits(), 0, 0, 0];
                let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                queue.write_buffer(&b, 0, &bytes);
                b
            })
            .collect();
        let level = |n: u32| (1, levels[n as usize].as_entire_binding());
        let rays = |n: u32| self.rays[n as usize].as_entire_binding();
        let cones = |n: u32| self.cones[(n & 1) as usize].as_entire_binding();
        let pass = |pipeline, bound: &[Bound], wide| {
            ready(device, pipeline, bound, [wide, across], [GROUP; 2])
        };
        let mut all = Vec::new();
        for n in 0..=TRACED.min(top) {
            let through = (5, wgpu::BindingResource::TextureView(medium));
            let smooth = (2, wgpu::BindingResource::Sampler(sampler));
            let bound = [level(n), smooth, through, (13, rays(n))];
            all.push(pass(&passes.trace, &bound, rays_a_row(along, n)));
        }
        for n in TRACED..top {
            let bound = [level(n), (10, rays(n)), (13, rays(n + 1))];
            all.push(pass(&passes.extend, &bound, rays_a_row(along, n + 1)));
        }
        let bound = [level(top), (10, rays(top)), (13, cones(top))];
        all.push(pass(&passes.top, &bound, cones_a_row(along, top)));
        for n in (0..top).rev() {
            let far = (12, cones(n + 1));
            let bound = [
                level(n),
                (10, rays(n)),
                (11, rays(n + 1)),
                far,
                (13, cones(n)),
            ];
            all.push(pass(&passes.merge, &bound, cones_a_row(along, n)));
        }
        let bound = [level(0), (10, cones(0)), (14, self.sum.as_entire_binding())];
        all.push(pass(&passes.gather, &bound, along));
        all
    }
}

impl Lit {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        passes: &Passes,
        (gas, colour): (&wgpu::Texture, Option<&wgpu::Texture>),
        cells: [u32; 2],
        lamp: &Lamp,
    ) -> Lit {
        use wgpu::BindingResource::{Sampler, TextureView};
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let block = lamp.block(cells);
        let cell = block[18];
        let size = [gas.width(), gas.height()];
        let uniform = wgpu::BufferUsages::UNIFORM;
        let storage = wgpu::BufferUsages::STORAGE;
        let numbers = buffer(device, "lamp", size_of_val(&block) as u64, uniform);
        let rim = buffer(device, "lamp rim", (RAYS * 8) as u64, storage);
        let beams = buffer(device, "beams", (RAYS * PLACES * 4) as u64, storage);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let shown = grid(device, size, READ_FORMAT);
        let medium = view(&grid(device, cells, READ_FORMAT));
        // (A new grid is black: the first frame's light has scattered once.)
        let glow = view(&grid(device, cells, READ_FORMAT));
        let none = grid(device, [1, 1], READ_FORMAT);
        let (gas_view, tint, out) = (view(gas), view(colour.unwrap_or(&none)), view(&shown));
        let u = || (0, numbers.as_entire_binding());
        let smooth = || (2, Sampler(&sampler));
        let gas_in = || (3, TextureView(&gas_view));
        let tint_in = || (4, TextureView(&tint));
        let glow_in = || (6, TextureView(&glow));
        let beams_in = || (8, beams.as_entire_binding());
        let square = [GROUP; 2];

        let bound = [
            u(),
            smooth(),
            gas_in(),
            (7, rim.as_entire_binding()),
            (9, beams.as_entire_binding()),
        ];
        let mut all = vec![ready(
            device,
            &passes.beams,
            &bound,
            [RAYS as u32, 1],
            [RAYS_GROUP, 1],
        )];
        let bound = [
            u(),
            smooth(),
            gas_in(),
            tint_in(),
            glow_in(),
            beams_in(),
            (16, TextureView(&medium)),
        ];
        all.push(ready(device, &passes.fill, &bound, cells, square));
        let cascades = Cascades::new(device, cells);
        for turn in 0..TURNS {
            let through = (&medium, &sampler);
            all.extend(cascades.turn(
                (device, queue),
                passes,
                through,
                turn,
                turned(cells, turn),
                cell,
            ));
        }
        let bound = [
            u(),
            (15, cascades.sum.as_entire_binding()),
            (16, TextureView(&glow)),
        ];
        all.push(ready(device, &passes.glow, &bound, cells, square));
        let bound = [
            u(),
            smooth(),
            gas_in(),
            tint_in(),
            glow_in(),
            beams_in(),
            (16, TextureView(&out)),
        ];
        all.push(ready(device, &passes.shown, &bound, size, square));
        Lit {
            of: (gas.clone(), colour.cloned()),
            cells,
            lamp: numbers,
            rim,
            shown,
            passes: all,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scattered_lights_grid_is_square_cells_and_never_too_many() {
        for (w, h) in [
            (427.6, 931.8),
            (1400.0, 900.0),
            (2560.0, 1440.0),
            (900.0, 30.0),
        ] {
            let lamp = Lamp {
                rim: Vec::new(),
                colour: [1.0; 3],
                gas: [1.0; 3],
                falloff: f32::INFINITY,
                bulge: 0.0,
                bump: 1.0,
                detail: 0.0,
                bumps: 0.0,
                seed: 1,
                reach: 100.0,
                inside: 0.5,
                relief: 0.0,
                dust: 0.0,
                rect: [0.0, 0.0, w, h],
                body: [w / 2.0, h / 2.0, 100.0],
            };
            let [across, down] = lamp.cells();
            assert!((across * down) as f32 <= CELLS_MOST, "{across} × {down}");
            let square = (w / across as f32) / (h / down as f32);
            assert!((square - 1.0).abs() < 0.1, "{w} × {h}: {square}");
        }
    }

    #[test]
    fn the_longest_rays_cross_the_grid() {
        for along in [16, 17, 128, 230] {
            let long = 1 << top_level(along);
            assert!(long >= along && long < 2 * along);
        }
    }
}
