//! The light of a gas ([`Lights`], light.wgsl): a [`Lamp`]'s behind the solid in it, which leaves the
//! solid's rim and shows only where there is gas, dimmed by the gas it went through and scattered on
//! inside it, so a thick cloud is lit from within and throws a shadow behind it; and the gas's own
//! [`Glow`].
//!
//! It is made to cost little beside the gas: the straight light is [`RAYS`] rays, whatever the gas's
//! grid; what scatters is soft, so it is solved on a grid of at most [`CELLS_MOST`] cells, and not at all
//! with no scattering; and only the picture ([`Light::shown`]) is as fine as the gas. It is all that is
//! made for the glow alone. The glare round it ([`Bloom`]) is a second, coarse picture, as an app shows it
//! over what stands in front of the gas too.

use super::{f32_bytes, grid, READ_FORMAT};
use std::collections::HashMap;

/// Rays round the lamp and places along each (written into light.wgsl).
pub const RAYS: usize = 1024;
const PLACES: usize = 256;
/// After how many changes the lamp's patches come again (written into light.wgsl).
pub const PATCHES_AGAIN: u32 = 256;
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

/// A gas's light now. Lengths are design units.
#[derive(Clone, Debug)]
pub struct Lights {
    pub lamp: Option<Lamp>,
    pub glow: Option<Glow>,
    /// The gas's own colours where it carries none.
    pub colours: Colours,
    pub bloom: Option<Bloom>,
    /// The gas's grid (left, top, width, height), and the solid in it (centre and radius).
    pub rect: [f32; 4],
    pub body: Option<[f32; 3]>,
}

/// The most colours a gas has of its own.
pub const COLOURS_MOST: usize = 4;

/// A gas's own colours, linear, and how they lie in it.
#[derive(Clone, Debug)]
pub struct Colours {
    /// One to [`COLOURS_MOST`].
    pub all: Vec<[f32; 3]>,
    /// How far they lie apart, 0..1: at 0 it has an even blend of them all, at 1 clouds of each; how big a patch is, and how
    /// many times each has turned into another.
    pub variety: f32,
    pub patch: f32,
    pub turned: f32,
}

/// The glare of the gas's light.
#[derive(Clone, Debug)]
pub struct Bloom {
    /// The share of the light that is spread, and how far.
    pub strength: f32,
    pub size: f32,
}

/// The lamp behind the solid.
#[derive(Clone, Debug)]
pub struct Lamp {
    /// Its light, linear, 1 as bright as white is.
    pub colour: [f32; 3],
    /// How wide it shows itself past the solid's edge.
    pub edge: f32,
    /// How far from the rim the light has faded to half; endless: it only spreads.
    pub reach: f32,
    /// How far light gets through gas as thick as 1 before a third of it is left (1 / e).
    pub through: f32,
    /// How much of the light the gas stops goes on inside it, 0..1; the rest leaves it.
    pub scatter: f32,
    /// How far off the screen the thickest gas stands, for the light to shade it round; 0 flat.
    pub relief: f32,
    /// How thick the dust in the air is, everywhere: the light shows in it where there is no gas.
    pub dust: f32,
    /// How unlike the light is round the rim, in brightness and reach, 0..1; how big a patch of it is;
    /// and how many times each has turned into another (they come again after [`PATCHES_AGAIN`]).
    pub uneven: f32,
    pub patch: f32,
    pub turned: f32,
}

/// The gas's own glow.
#[derive(Clone, Debug)]
pub struct Glow {
    /// 1: as bright as white where the gas is thick.
    pub strength: f32,
    /// How much more the thicker gas glows than there is more of it, 0..1.
    pub depth: f32,
    /// How many times brighter the fastest gas glows, less one, and what is fast (a second).
    pub speed: f32,
    pub fast: f32,
}

/// The numbers of light.wgsl's `Lamp`.
const BLOCK: usize = 52;

impl Lights {
    /// The coarse grid's cells each way: square ones, at most [`CELLS_MOST`].
    fn cells(&self) -> [u32; 2] {
        let [w, h] = [self.rect[2].max(1e-3), self.rect[3].max(1e-3)];
        let cell = (w * h / CELLS_MOST).sqrt();
        [w, h].map(|x| (x / cell).floor().max(CELLS_LEAST) as u32)
    }

    fn block(&self, cells: [u32; 2]) -> [f32; BLOCK] {
        let [x, y, w, h] = self.rect;
        let [cx, cy, r] = self.body.unwrap_or([x + w / 2.0, y + h / 2.0, 0.0]);
        // As far as the grid's furthest corner.
        let far = (cx - x).max(x + w - cx).hypot((cy - y).max(y + h - cy));
        let [across, down] = cells.map(|n| n as f32);
        let over = |x: f32| 1.0 / x.max(1e-3);
        let mut block = [0.0; BLOCK];
        block[..8].copy_from_slice(&[x, y, w, h, cx, cy, r, far.max(r * 1.01)]);
        let c = &self.colours;
        for (k, rgb) in c.all.iter().take(COLOURS_MOST).enumerate() {
            block[12 + 4 * k..15 + 4 * k].copy_from_slice(&oklab(*rgb));
        }
        let mut count = c.all.len().min(COLOURS_MOST);
        if c.variety <= 0.0 && count > 1 {
            // (One blend everywhere: worked out here, not in every cell.)
            let mean =
                |i: usize| (0..count).map(|k| block[12 + 4 * k + i]).sum::<f32>() / count as f32;
            let blend = [0, 1, 2].map(mean);
            block[12..15].copy_from_slice(&blend);
            count = 1;
        }
        block[28..32].copy_from_slice(&[c.variety, over(c.patch), c.turned, count as f32]);
        block[32..36].copy_from_slice(&[across, down, w / across, h / down]);
        if let Some(l) = &self.lamp {
            let [lr, lg, lb] = l.colour;
            block[8..12].copy_from_slice(&[lr, lg, lb, l.scatter]);
            block[15] = over(l.through);
            block[36..40].copy_from_slice(&[l.dust, over(l.reach), l.edge, l.relief]);
            block[40..43].copy_from_slice(&[l.uneven, over(l.patch), l.turned]);
        }
        if let Some(g) = &self.glow {
            block[44..48].copy_from_slice(&[g.strength, g.depth, g.speed, over(g.fast)]);
        }
        if let Some(b) = &self.bloom {
            block[48..50].copy_from_slice(&[b.strength, b.size / (w / across)]);
        }
        block
    }

    /// Whether pass `w` has anything to do for this light.
    fn needs(&self, w: Work) -> bool {
        match (w, &self.lamp) {
            (Work::Shown, _) => true,
            (Work::Bloom, _) => self.bloom.is_some(),
            (Work::Straight, lamp) => lamp.is_some(),
            (Work::Scattered, lamp) => lamp.as_ref().is_some_and(|l| l.scatter > 0.0),
        }
    }
}

/// Linear sRGB as OKLab, as light.wgsl's `oklab`.
fn oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let cone = |x: f32, y: f32, z: f32| (x * r + y * g + z * b).max(0.0).cbrt();
    let l = cone(0.412_221_47, 0.536_332_55, 0.051_445_993);
    let m = cone(0.211_903_5, 0.680_699_5, 0.107_396_96);
    let s = cone(0.088_302_46, 0.281_718_85, 0.629_978_7);
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// What a pass is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Straight,
    Scattered,
    Shown,
    Bloom,
}

/// How an app reads a gas's light: its shader's functions.
pub const READ_WGSL: &str = include_str!("gas_read.wgsl");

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
    seen: wgpu::ComputePipeline,
    across: wgpu::ComputePipeline,
    down: wgpu::ComputePipeline,
}

/// A pass ready to run.
struct Ready {
    work: Work,
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    groups: [u32; 2],
}

/// One gas's light: its grids, and its passes bound to them.
struct Lit {
    /// The gas's grid and its colour these passes read.
    of: (wgpu::Texture, Option<wgpu::Texture>),
    cells: [u32; 2],
    lights: wgpu::Buffer,
    shown: wgpu::Texture,
    bloom: wgpu::Texture,
    blooms: bool,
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

    /// The light gas `key` sends to the eye ([`READ_FORMAT`], linear, a texel a cell of its grid), for
    /// the app to show; none with no light.
    pub fn shown(&self, key: &str) -> Option<&wgpu::Texture> {
        self.lit.get(key).map(|l| &l.shown)
    }

    /// The glare of that light ([`Bloom`]), on a coarse grid over the same place, while there is any.
    pub fn bloom(&self, key: &str) -> Option<&wgpu::Texture> {
        self.lit.get(key).filter(|l| l.blooms).map(|l| &l.bloom)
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
        lights: &Lights,
    ) {
        let cells = lights.cells();
        let fits = |l: &Lit| l.of.0 == *gas && l.of.1.as_ref() == colour && l.cells == cells;
        if !self.lit.get(key).is_some_and(fits) {
            let passes = self.passes.get_or_insert_with(|| Passes::new(device));
            let made = Lit::new(device, queue, passes, (gas, colour), cells, lights);
            self.lit.insert(key.to_owned(), made);
        }
        let Some(lit) = self.lit.get_mut(key) else {
            return;
        };
        lit.blooms = lights.bloom.is_some();
        queue.write_buffer(&lit.lights, 0, &f32_bytes(&lights.block(cells)));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gas light"),
                timestamp_writes: None,
            });
            for r in lit.passes.iter().filter(|r| lights.needs(r.work)) {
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
             const AGAIN: i32 = {PATCHES_AGAIN};\n{}{READ_WGSL}",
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
            seen: pipeline("cs_seen"),
            across: pipeline("cs_across"),
            down: pipeline("cs_down"),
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
    work: Work,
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
        work,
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
            ready(
                device,
                Work::Scattered,
                pipeline,
                bound,
                [wide, across],
                [GROUP; 2],
            )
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

/// The glare of the light in `shown`, and its passes: that light on the coarse grid, spread across and
/// then down it.
fn blooming(
    device: &wgpu::Device,
    passes: &Passes,
    (numbers, sampler): (&wgpu::Buffer, &wgpu::Sampler),
    shown: &wgpu::TextureView,
    cells: [u32; 2],
) -> (wgpu::Texture, Vec<Ready>) {
    use wgpu::BindingResource::{Sampler, TextureView};
    let bloom = grid(device, cells, READ_FORMAT);
    let [seen, across] =
        [0, 1].map(|_| grid(device, cells, READ_FORMAT).create_view(&Default::default()));
    let spread = [
        (&passes.seen, shown, &seen),
        (&passes.across, &seen, &across),
        (
            &passes.down,
            &across,
            &bloom.create_view(&Default::default()),
        ),
    ];
    let made = spread.into_iter().enumerate().map(|(k, (pass, from, to))| {
        let numbers = (0, numbers.as_entire_binding());
        let mut bound = vec![numbers, (5, TextureView(from)), (16, TextureView(to))];
        if k == 0 {
            bound.push((2, Sampler(sampler)));
        }
        ready(device, Work::Bloom, pass, &bound, cells, [GROUP; 2])
    });
    let made = made.collect();
    (bloom, made)
}

impl Lit {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        passes: &Passes,
        (gas, colour): (&wgpu::Texture, Option<&wgpu::Texture>),
        cells: [u32; 2],
        lights: &Lights,
    ) -> Lit {
        use wgpu::BindingResource::{Sampler, TextureView};
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let block = lights.block(cells);
        let cell = block[34];
        let size = [gas.width(), gas.height()];
        let uniform = wgpu::BufferUsages::UNIFORM;
        let storage = wgpu::BufferUsages::STORAGE;
        let numbers = buffer(device, "gas lights", size_of_val(&block) as u64, uniform);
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
        let pass = |work, pipeline, bound: &[Bound], size| {
            ready(device, work, pipeline, bound, size, [GROUP; 2])
        };

        let bound = [u(), smooth(), gas_in(), (9, beams.as_entire_binding())];
        let mut all = vec![ready(
            device,
            Work::Straight,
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
        all.push(pass(Work::Scattered, &passes.fill, &bound, cells));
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
        all.push(pass(Work::Scattered, &passes.glow, &bound, cells));
        let bound = [
            u(),
            smooth(),
            gas_in(),
            tint_in(),
            glow_in(),
            beams_in(),
            (16, TextureView(&out)),
        ];
        all.push(pass(Work::Shown, &passes.shown, &bound, size));
        let (bloom, spread) = blooming(device, passes, (&numbers, &sampler), &out, cells);
        all.extend(spread);
        Lit {
            of: (gas.clone(), colour.cloned()),
            cells,
            lights: numbers,
            shown,
            bloom,
            blooms: false,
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
            let lights = Lights {
                lamp: None,
                glow: None,
                colours: Colours {
                    all: vec![[1.0; 3]],
                    variety: 0.0,
                    patch: 1.0,
                    turned: 0.0,
                },
                bloom: None,
                rect: [0.0, 0.0, w, h],
                body: None,
            };
            let [across, down] = lights.cells();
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
