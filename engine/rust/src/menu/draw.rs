//! The menu drawn on the graphics chip: a [`Frame`]'s dimmed levels each on a picture of its own, then
//! everything in its order onto the app's surface, in one pass over it.

use super::list::{Apart, Frame, Pass, Picture, Quad, Step, SHAPES};
use super::outlines::{Outlines, N, TILES};
use super::tiles::Tile;
use crate::look;
use std::collections::HashMap;

/// The menu is drawn in the look's own space: plain 8 bits a channel, premultiplied.
const PICTURES: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// goo.wgsl's `Pass`, floats: seven rows and the shapes.
const PASS_FLOATS: usize = 7 * 4 + SHAPES * super::list::FLOATS;
/// A dimmed level's picture is made this much bigger than asked, px, so it isn't made again each frame.
const SPARE: u32 = 64;
/// Far off: no finger.
const NOWHERE: f32 = -1e5;

/// The surface pattern's state, as a step of the liquid leaves it: its clock, offset (x, y), warp,
/// zoom, swirl clock, turn (m00, m01, m10, m11) and waves (w1x, w1y, w2x, w2y).
pub type Surface = [f32; 14];

/// The icons' dip in the liquid: its spots, `cols` by `rows` of how far down each takes the water
/// (0..1), its first spot's corner (px) and their spacing (px); `version` changes when it does.
#[derive(Clone, Debug, Default)]
pub struct Dip {
    pub version: i32,
    pub at: [f32; 2],
    pub step: f32,
    pub cols: usize,
    pub rows: usize,
    pub cover: Vec<f32>,
}

/// The dot's liquid as it is now, for the goo to show.
pub struct Water<'a> {
    /// Its flow, dye, height and sparkles, and a number that changes when they are made anew.
    pub maps: [&'a wgpu::Texture; 4],
    pub made: u64,
    /// Its grid's cells across, and how far it reaches each way of the dot, radii.
    pub cells: f32,
    pub reach: f32,
    pub surface: Surface,
    pub dip: &'a Dip,
    /// How much shallower the water is where the dip takes it all the way down now.
    pub shoal: f32,
}

/// A picture quads read, and its group.
struct Read {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// Bytes a buffer takes.
pub trait Plain: Copy {}
impl Plain for f32 {}
impl Plain for Quad {}
impl Plain for Tile {}

fn bytes<T: Plain>(v: &[T]) -> &[u8] {
    // SAFETY: `Plain` types are 32-bit numbers with no padding.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

/// A vertex or uniform buffer grown to what a frame needs.
struct Growing {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
}

impl Growing {
    fn new(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> Growing {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        Growing {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("menu"),
                size,
                usage,
                mapped_at_creation: false,
            }),
            usage,
        }
    }
    /// Holds `data`; true when the buffer had to be made anew.
    fn put(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let grown = data.len() as u64 > self.buffer.size();
        if grown {
            *self = Growing::new(device, (data.len() as u64).next_power_of_two(), self.usage);
        }
        if !data.is_empty() {
            queue.write_buffer(&self.buffer, 0, data);
        }
        grown
    }
}

/// The menu's shaders for one surface format.
struct Pipelines {
    format: wgpu::TextureFormat,
    /// Drawn over, and light only added.
    flat: [wgpu::RenderPipeline; 2],
    goo: [wgpu::RenderPipeline; 2],
}

struct Modules {
    flat: wgpu::ShaderModule,
    goo: wgpu::ShaderModule,
    flat_layout: wgpu::PipelineLayout,
    goo_layout: wgpu::PipelineLayout,
}

/// The binding layouts: what every quad reads, a picture, and what the goo reads.
struct Layouts {
    flat: wgpu::BindGroupLayout,
    picture: wgpu::BindGroupLayout,
    goo: wgpu::BindGroupLayout,
}

/// Draws menus on one graphics device.
pub struct Menu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    cache: Option<wgpu::PipelineCache>,
    layouts: Layouts,
    modules: Modules,
    /// For dimmed levels' pictures, and for the surface when its format is another.
    pipelines: Vec<Pipelines>,
    linear: wgpu::Sampler,
    outlines: [wgpu::TextureView; 2],
    pictures: HashMap<i32, Read>,
    groups: Vec<Read>,
    /// Nothing at all: read where there is no picture and no liquid.
    blank: Read,
    dip: (i32, wgpu::Texture),
    quads: Growing,
    tiles: Growing,
    /// The look's uniforms and goo.wgsl's `Pass`, one after another for each pass.
    looks: Growing,
    passes: Growing,
    screens: Growing,
    /// The groups made for the buffers and maps as they are: the quads', and the goo's with the
    /// liquid's maps it was made for.
    flat_group: Option<wgpu::BindGroup>,
    goo_group: Option<(Option<u64>, wgpu::BindGroup)>,
    numbers: Vec<f32>,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    }
}

fn texture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

fn uniform(binding: u32, floats: usize) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: wgpu::BufferSize::new(floats as u64 * 4),
        },
    )
}

const LINEAR: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

/// The look's uniforms, floats.
fn look_floats() -> usize {
    look::wgsl_uniforms().len() * 4
}

impl Layouts {
    fn new(device: &wgpu::Device) -> Layouts {
        let make = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("menu"),
                entries,
            })
        };
        Layouts {
            flat: make(&[uniform(0, 4), entry(6, LINEAR), texture(8), texture(9)]),
            picture: make(&[texture(0)]),
            goo: make(&[
                uniform(0, look_floats()),
                uniform(1, PASS_FLOATS),
                texture(2),
                texture(3),
                texture(4),
                texture(5),
                entry(6, LINEAR),
                texture(7),
                texture(8),
                texture(9),
            ]),
        }
    }
}

const SHAPES_WGSL: &str = include_str!("shapes.wgsl");

/// The goo's shader: its shapes and the engine's look.
pub fn goo_wgsl() -> String {
    look::splice(
        &format!("{SHAPES_WGSL}\n{}", include_str!("goo.wgsl")),
        look::WGSL,
    )
}

/// The rest of the menu's shader.
pub fn flat_wgsl() -> String {
    format!("{SHAPES_WGSL}\n{}", include_str!("flat.wgsl"))
}

impl Modules {
    fn new(device: &wgpu::Device, layouts: &Layouts) -> Modules {
        let module = |name, code: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
        };
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("menu"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        Modules {
            flat: module("menu", flat_wgsl()),
            goo: module("menu goo", goo_wgsl()),
            flat_layout: layout(&[Some(&layouts.flat), Some(&layouts.picture)]),
            goo_layout: layout(&[Some(&layouts.goo)]),
        }
    }
}

const QUAD: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4,
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
const TILE: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Uint32x2, 2 => Float32];

/// Premultiplied light only added, never past full.
const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// What a pipeline draws: its shader, layout and the numbers of one quad.
struct Drawn<'a> {
    module: &'a wgpu::ShaderModule,
    layout: &'a wgpu::PipelineLayout,
    stride: usize,
    attributes: &'a [wgpu::VertexAttribute],
}

impl Pipelines {
    fn new(
        device: &wgpu::Device,
        m: &Modules,
        cache: Option<&wgpu::PipelineCache>,
        format: wgpu::TextureFormat,
    ) -> Pipelines {
        let make = |d: &Drawn, blend: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("menu"),
                layout: Some(d.layout),
                vertex: wgpu::VertexState {
                    module: d.module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: d.stride as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: d.attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: d.module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache,
            })
        };
        let both =
            |d: Drawn| [wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, ADD].map(|b| make(&d, b));
        Pipelines {
            format,
            flat: both(Drawn {
                module: &m.flat,
                layout: &m.flat_layout,
                stride: std::mem::size_of::<Quad>(),
                attributes: &QUAD,
            }),
            goo: both(Drawn {
                module: &m.goo,
                layout: &m.goo_layout,
                stride: std::mem::size_of::<Tile>(),
                attributes: &TILE,
            }),
        }
    }
}

/// An empty texture `w` by `h`.
fn empty(
    device: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("menu"),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// A texture `w` texels across holding `data`, its rows from the top.
fn filled(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    format: wgpu::TextureFormat,
    data: &[u8],
) -> wgpu::Texture {
    let row = w * format.block_copy_size(None).unwrap_or(4);
    let h = data.len() as u32 / row.max(1);
    let t = empty(device, w, h, format, wgpu::TextureUsages::COPY_DST);
    write(queue, &t, data, row);
    t
}

/// `data`, `row` bytes a row, into the top left of `t`.
fn write(queue: &wgpu::Queue, t: &wgpu::Texture, data: &[u8], row: u32) {
    let texel = t.format().block_copy_size(None).unwrap_or(4);
    if data.is_empty() || row == 0 {
        return;
    }
    queue.write_texture(
        t.as_image_copy(),
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: row / texel,
            height: data.len() as u32 / row,
            depth_or_array_layers: 1,
        },
    );
}

/// A number as a half float's bytes: 0 or from 2^-14 to 2^15 either way of it (smaller ones are 0).
fn half(v: f32) -> [u8; 2] {
    let b = v.to_bits();
    let sign = (b >> 16) & 0x8000;
    let e = ((b >> 23) & 0xFF) as i32 - 112;
    if e <= 0 {
        return (sign as u16).to_le_bytes();
    }
    let rounded = ((e as u32) << 10 | (b >> 13) & 0x3FF) + ((b >> 12) & 1);
    ((sign | rounded.min(0x7BFF)) as u16).to_le_bytes()
}

fn outline_views(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    icon: &[[f32; 2]],
) -> [wgpu::TextureView; 2] {
    let o = Outlines::new(icon);
    let far: Vec<u8> = o.distances.iter().flat_map(|d| half(*d)).collect();
    let w = (N * TILES) as u32;
    [
        filled(device, queue, w, wgpu::TextureFormat::R16Float, &far),
        filled(device, queue, w, PICTURES, &o.domes),
    ]
    .map(|t| t.create_view(&Default::default()))
}

fn read(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, texture: wgpu::Texture) -> Read {
    let view = texture.create_view(&Default::default());
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("menu picture"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    });
    Read { texture, group }
}

impl Menu {
    /// On `device`, for a surface of `format`; `cache` keeps the compiled shaders. The app's own icon
    /// outline comes with [`Menu::outline`].
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        cache: Option<wgpu::PipelineCache>,
    ) -> Menu {
        let layouts = Layouts::new(device);
        let modules = Modules::new(device, &layouts);
        let blank = empty(device, 1, 1, PICTURES, wgpu::TextureUsages::empty());
        let (uniforms, vertices) = (wgpu::BufferUsages::UNIFORM, wgpu::BufferUsages::VERTEX);
        const ROOM: u64 = 16 * 1024;
        let growing = |usage| Growing::new(device, ROOM, usage);
        let mut menu = Menu {
            blank: read(device, &layouts.picture, blank),
            linear: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            outlines: outline_views(device, queue, &[]),
            pictures: HashMap::new(),
            groups: Vec::new(),
            dip: (
                0,
                empty(
                    device,
                    1,
                    1,
                    wgpu::TextureFormat::R8Unorm,
                    wgpu::TextureUsages::COPY_DST,
                ),
            ),
            quads: growing(vertices),
            tiles: growing(vertices),
            looks: growing(uniforms),
            passes: growing(uniforms),
            screens: growing(uniforms),
            flat_group: None,
            goo_group: None,
            numbers: Vec::new(),
            pipelines: Vec::new(),
            device: device.clone(),
            queue: queue.clone(),
            cache,
            layouts,
            modules,
        };
        menu.pipelines_for(PICTURES);
        menu.pipelines_for(format);
        menu
    }

    /// Where its shaders for a surface of `format` are, made on first need.
    fn pipelines_for(&mut self, format: wgpu::TextureFormat) -> usize {
        let at = self.pipelines.iter().position(|p| p.format == format);
        at.unwrap_or_else(|| {
            let made = Pipelines::new(&self.device, &self.modules, self.cache.as_ref(), format);
            self.pipelines.push(made);
            self.pipelines.len() - 1
        })
    }

    /// The compiled shaders, to keep for the next start.
    pub fn compiled(&self) -> Option<Vec<u8>> {
        self.cache.as_ref()?.get_data()
    }

    /// The icon mask's outline (radii round its middle, a closed line; none: a circle). Slow: on a change only.
    pub fn outline(&mut self, icon: &[[f32; 2]]) {
        self.outlines = outline_views(&self.device, &self.queue, icon);
        (self.flat_group, self.goo_group) = (None, None);
    }

    /// Picture `id`: `w` texels across, premultiplied RGBA from the top.
    pub fn picture(&mut self, id: i32, w: u32, rgba: &[u8]) {
        let t = filled(&self.device, &self.queue, w, PICTURES, rgba);
        self.pictures
            .insert(id, read(&self.device, &self.layouts.picture, t));
    }

    /// Picture `id` isn't needed any more.
    pub fn forget(&mut self, id: i32) {
        self.pictures.remove(&id);
    }

    /// Pictures held, and their bytes.
    pub fn held(&self) -> (usize, u64) {
        let size = |r: &Read| u64::from(r.texture.width()) * u64::from(r.texture.height()) * 4;
        (
            self.pictures.len(),
            self.pictures.values().chain(&self.groups).map(size).sum(),
        )
    }

    /// `frame` onto `view` (`size` px, of `format`), over nothing: what the menu leaves clear shows the
    /// app under it. `look`: the look's uniforms as the settings make them ([`look::wgsl_uniforms`]' order).
    pub fn draw(
        &mut self,
        view: &wgpu::TextureView,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        frame: &Frame,
        look: &[f32],
        water: Option<&Water>,
    ) -> wgpu::CommandBuffer {
        let surface = self.pipelines_for(format);
        self.fill(size, frame, look, water);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (k, g) in frame.groups[..frame.group_n].iter().enumerate() {
            let to = self.groups[k].texture.create_view(&Default::default());
            self.pass(&mut encoder, &to, &g.steps, k + 1, 0);
        }
        self.pass(&mut encoder, view, &frame.steps, 0, surface);
        encoder.finish()
    }

    /// Everything `frame` reads, on the graphics chip.
    fn fill(&mut self, size: [u32; 2], frame: &Frame, look: &[f32], water: Option<&Water>) {
        let (device, queue) = (self.device.clone(), self.queue.clone());
        for (k, g) in frame.groups[..frame.group_n].iter().enumerate() {
            self.room_for(k, g);
        }
        self.quads.put(&device, &queue, bytes(&frame.quads));
        self.tiles.put(&device, &queue, bytes(&frame.tiles));
        let passes = &frame.passes[..frame.pass_n];
        let mut n = std::mem::take(&mut self.numbers);

        n.clear();
        let step = self.stride(4) / 4;
        let mut screen = |w: u32, h: u32| {
            n.extend([
                w as f32,
                h as f32,
                1.0 / w.max(1) as f32,
                1.0 / h.max(1) as f32,
            ]);
            n.resize(n.len().next_multiple_of(step), 0.0);
        };
        screen(size[0], size[1]);
        for r in &self.groups[..frame.group_n] {
            screen(r.texture.width(), r.texture.height());
        }
        if self.screens.put(&device, &queue, bytes(&n)) {
            self.flat_group = None;
        }

        n.clear();
        let step = self.stride(look_floats()) / 4;
        for p in passes {
            let from = n.len();
            n.extend_from_slice(look);
            n.resize(from + look_floats(), 0.0);
            for (k, name) in look::wgsl_uniforms().into_iter().enumerate() {
                let at = from + 4 * k;
                seen(name, p, water, &mut n[at..at + 4]);
            }
            n.resize(from + step, 0.0);
        }
        let mut grown = self.looks.put(&device, &queue, bytes(&n));

        n.clear();
        let step = self.stride(PASS_FLOATS) / 4;
        for p in passes {
            let from = n.len();
            pass_numbers(p, size, water, &mut n);
            n.resize(from + step, 0.0);
        }
        grown |= self.passes.put(&device, &queue, bytes(&n));
        self.numbers = n;
        grown |= self.lay_dip(water);
        self.bind(water, grown);
    }

    /// How far apart a uniform block of `floats` lies from the next, bytes.
    fn stride(&self, floats: usize) -> usize {
        let least = self.device.limits().min_uniform_buffer_offset_alignment as usize;
        (floats * 4).next_multiple_of(least)
    }

    /// Group `k`'s picture, big enough for `g`.
    fn room_for(&mut self, k: usize, g: &Apart) {
        let holds = |r: &Read| r.texture.width() >= g.size[0] && r.texture.height() >= g.size[1];
        if self.groups.get(k).is_some_and(holds) {
            return;
        }
        let [w, h] = g.size.map(|v| v.next_multiple_of(SPARE));
        let t = empty(
            &self.device,
            w,
            h,
            PICTURES,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let made = read(&self.device, &self.layouts.picture, t);
        if k < self.groups.len() {
            self.groups[k] = made;
        } else {
            self.groups.push(made);
        }
    }

    /// The icons' dip, when it is new; true when its texture is another.
    fn lay_dip(&mut self, water: Option<&Water>) -> bool {
        let Some(d) = water
            .map(|w| w.dip)
            .filter(|d| d.version != self.dip.0 && d.cols > 0)
        else {
            return false;
        };
        let data: Vec<u8> = d
            .cover
            .iter()
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        self.dip.0 = d.version;
        let (w, h) = (d.cols as u32, d.rows as u32);
        let fits = self.dip.1.width() == w && self.dip.1.height() == h;
        if fits {
            write(&self.queue, &self.dip.1, &data, w);
        } else {
            self.dip.1 = filled(
                &self.device,
                &self.queue,
                w,
                wgpu::TextureFormat::R8Unorm,
                &data,
            );
        }
        !fits
    }

    /// The groups for the buffers and maps as they are now; `grown`: some are new.
    fn bind(&mut self, water: Option<&Water>, grown: bool) {
        fn part(buffer: &wgpu::Buffer, floats: usize) -> wgpu::BindingResource<'_> {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(floats as u64 * 4),
            })
        }
        let view = |v| wgpu::BindingResource::TextureView(v);
        let at = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let sampler = || wgpu::BindingResource::Sampler(&self.linear);
        if self.flat_group.is_none() {
            self.flat_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("menu"),
                layout: &self.layouts.flat,
                entries: &[
                    at(0, part(&self.screens.buffer, 4)),
                    at(6, sampler()),
                    at(8, view(&self.outlines[0])),
                    at(9, view(&self.outlines[1])),
                ],
            }));
        }
        let made = water.map(|w| w.made);
        if !grown && self.goo_group.as_ref().is_some_and(|(m, _)| *m == made) {
            return;
        }
        let maps = water.map_or([&self.blank.texture; 4], |w| w.maps);
        let maps = maps.map(|t| t.create_view(&Default::default()));
        let dip = self.dip.1.create_view(&Default::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("menu goo"),
            layout: &self.layouts.goo,
            entries: &[
                at(0, part(&self.looks.buffer, look_floats())),
                at(1, part(&self.passes.buffer, PASS_FLOATS)),
                at(2, view(&maps[0])),
                at(3, view(&maps[1])),
                at(4, view(&maps[2])),
                at(5, view(&maps[3])),
                at(6, sampler()),
                at(7, view(&dip)),
                at(8, view(&self.outlines[0])),
                at(9, view(&self.outlines[1])),
            ],
        });
        self.goo_group = Some((made, group));
    }

    /// `steps` onto `view`, cleared first; `target`: which of the screens' sizes it is.
    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        steps: &[Step],
        target: usize,
        pipelines: usize,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("menu"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let p = &self.pipelines[pipelines];
        let screen = (target * self.stride(4)) as u32;
        for s in steps {
            match *s {
                Step::Quads {
                    from,
                    to,
                    picture,
                    add,
                } => {
                    let shown = match picture {
                        Picture::None => Some(&self.blank),
                        Picture::App(id) => self.pictures.get(&id),
                        Picture::Group(k) => self.groups.get(k),
                    };
                    pass.set_pipeline(&p.flat[add as usize]);
                    pass.set_bind_group(0, self.flat_group.as_ref(), &[screen]);
                    // A picture the app never gave draws nothing; the shapes drawn with it still do.
                    pass.set_bind_group(1, &shown.unwrap_or(&self.blank).group, &[]);
                    pass.set_vertex_buffer(0, self.quads.buffer.slice(..));
                    pass.draw(0..4, from as u32..to as u32);
                }
                Step::Goo {
                    pass: k,
                    from,
                    to,
                    add,
                } => {
                    let at = [look_floats(), PASS_FLOATS].map(|f| (k * self.stride(f)) as u32);
                    pass.set_pipeline(&p.goo[add as usize]);
                    pass.set_bind_group(0, self.goo_group.as_ref().map(|(_, g)| g), &at);
                    pass.set_vertex_buffer(0, self.tiles.buffer.slice(..));
                    pass.draw(0..4, from as u32..to as u32);
                }
            }
        }
    }
}

/// The look's uniform `name` where the pass says more than the settings: where its dot and finger
/// are, and its liquid (none: still, clear and flat).
fn seen(name: &str, p: &Pass, water: Option<&Water>, v: &mut [f32]) {
    let water = water.filter(|_| p.liquid[2] > 0.0);
    let s = water.map_or(
        [
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ],
        |w| w.surface,
    );
    let finger = p.finger.unwrap_or_default();
    match (name, water) {
        ("surf", _) => v[3] = s[0],
        ("surfM", _) => v[..3].copy_from_slice(&s[1..4]),
        ("surfK", _) => v[..2].copy_from_slice(&s[4..6]),
        ("surfD", _) => v.copy_from_slice(&s[6..10]),
        ("surfW", _) => v.copy_from_slice(&s[10..14]),
        // The settings say whether the surface rings round the finger, by a finger that is near or far.
        ("surfF", _) => {
            let on = v[0] > NOWHERE / 10.0 && p.finger.is_some();
            v[..2].copy_from_slice(&if on { finger } else { [NOWHERE; 2] });
        }
        ("fxF", _) => v[..2].copy_from_slice(&finger),
        ("glowOver", _) => v[0] = p.glow_over as i32 as f32,
        ("flowK", Some(_)) => v[..3].copy_from_slice(&p.liquid),
        ("flowS", Some(w)) => v[2] = w.reach,
        ("flowAge", Some(_)) => v[0] = p.age,
        ("shoal", Some(w)) => v[0] = w.shoal,
        ("flowK", None) => v[..3].copy_from_slice(&[0.0, 0.0, 1.0]),
        ("flowS", None) => v[..3].copy_from_slice(&[0.0, 1.0, 2.6]),
        ("liqK" | "hgtK" | "mapSmooth" | "shoal" | "flowAge", None) => v.fill(0.0),
        _ => {}
    }
}

/// goo.wgsl's `Pass`.
fn pass_numbers(p: &Pass, size: [u32; 2], water: Option<&Water>, out: &mut Vec<f32>) {
    let [w, h] = size.map(|v| v.max(1) as f32);
    out.extend([w, h, 1.0 / w, 1.0 / h]);
    out.extend([p.merge, p.blend, p.edge_soft, p.dot_soft]);
    out.extend([water.map_or(1.0, |w| w.cells), 0.0, 0.0, 0.0]);
    match water.map(|w| w.dip).filter(|d| d.cols > 0 && d.step > 0.0) {
        Some(d) => out.extend([
            d.at[0],
            d.at[1],
            1.0 / d.step,
            1.0,
            d.cols as f32,
            d.rows as f32,
            0.0,
            0.0,
        ]),
        None => out.extend([0.0; 8]),
    }
    out.extend(p.rim_at);
    out.extend(p.rim);
    out.extend_from_slice(&p.shapes);
}
