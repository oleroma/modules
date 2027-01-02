//! The liquid drawn in an app's shape with one call: the app puts [`Look::splice_liquid`] into its
//! shader, binds [`Goo`]'s two groups and calls `liquidAt(p)`, p in px from the top left of the
//! shape's box. The liquid's colours, its skin's glow, its maps, the text's zone and how far each
//! pixel is from the edge are the engine's; so are `edgeAt(p)`, `depthAt(p, soft)`, `shoalAt(p)` and
//! `stirAt(p)`, for what the app draws of its own round the liquid (look/liquid.wgsl).

use super::liquid::{Shot, Zone};
use super::maps::{self, Bound};
use super::tools::Look;
use std::sync::Arc;

/// The groups of the app's shader that are the engine's: the liquid's maps, and the rest.
pub const GROUPS: [u32; 2] = [1, 2];

/// How far past the shape's box the edge map reaches at each side, px: what an app draws close
/// outside the edge (a shadow) has the true distance there, and about it further out.
/// (`EDGE_PAST` in `look/liquid.wgsl`.)
const PAST: u32 = 24;

/// A shape as the app draws it this frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// Its box, px on the screen.
    pub size: (f32, f32),
    /// Half its thickness, px: how far in its dome rises. Half the box's smaller side, unless a part
    /// of the shape sticks out of it.
    pub half: f32,
    /// Its outline, px from its box's top left, in order round.
    pub outline: &'a [(f32, f32)],
}

/// What draws the liquid on the app's device.
pub struct Goo {
    device: wgpu::Device,
    maps: Bound,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    /// The look's uniforms, the liquid's own (`LIQUID`) and the shape's (`SHAPE`).
    blocks: [wgpu::Buffer; 3],
    edge: Edge,
    zone: wgpu::Texture,
    zone_of: Option<Arc<Zone>>,
    generation: u32,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn group_layout(
    device: &wgpu::Device,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("liquid"),
        entries,
    })
}

fn rest_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let picture = |filterable| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let uniform = || buffer(wgpu::BufferBindingType::Uniform);
    group_layout(
        device,
        &[
            entry(0, uniform()),
            entry(1, uniform()),
            entry(2, uniform()),
            entry(3, picture(false)),
            entry(4, picture(true)),
        ],
    )
}

/// The layouts of [`GROUPS`], for an app that compiles its shader before it has a [`Goo`].
pub fn layouts(device: &wgpu::Device, look: &Look) -> [wgpu::BindGroupLayout; 2] {
    [maps::layout(device, look), rest_layout(device)]
}

fn bytes(floats: &[f32]) -> Vec<u8> {
    floats.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn picture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("liquid"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
    })
}

/// The zone's picture; with no text, one texel with nothing on it.
fn zone_picture(device: &wgpu::Device, queue: &wgpu::Queue, zone: Option<&Zone>) -> wgpu::Texture {
    let nothing = Zone {
        w: 1,
        h: 1,
        cover: vec![0],
    };
    let z = zone.unwrap_or(&nothing);
    let t = picture(
        device,
        (z.w, z.h),
        wgpu::TextureFormat::R8Unorm,
        wgpu::TextureUsages::COPY_DST,
    );
    let rows = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(z.w),
        rows_per_image: None,
    };
    queue.write_texture(t.as_image_copy(), &z.cover, rows, t.size());
    t
}

impl Goo {
    /// For `look`, of the engine in use. Its maps are empty until the first are shown.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, look: &Look) -> Result<Goo, String> {
        if look.liquid.is_empty() {
            return Err("the engine draws no whole liquid: older than 0.81".into());
        }
        let block = |floats: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("liquid"),
                size: 4 * floats as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let blocks = [
            block(4 * look.uniforms.len()),
            block(look.liquid_floats.max(4)),
            block(4),
        ];
        let layout = rest_layout(device);
        let edge = Edge::new(device);
        let zone = zone_picture(device, queue, None);
        let group = rest_group(device, &layout, &blocks, &edge.map, &zone);
        Ok(Goo {
            device: device.clone(),
            maps: Bound::new(device, queue, look),
            layout,
            group,
            blocks,
            edge,
            zone,
            zone_of: None,
            generation: look.generation,
        })
    }

    /// Shows the liquid as `shot` has it, in the shape `frame`, in what is drawn with `encoder`
    /// (submitted to `queue` next). Before the pass it's drawn in.
    pub fn show(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        shot: &Shot,
        frame: &Frame,
    ) -> Result<(), String> {
        if shot.generation != self.generation {
            return Err("the liquid is another engine's than the look".into());
        }
        if let Some(maps) = &shot.maps {
            self.maps.show(queue, encoder, maps)?;
        }
        let shape = [frame.size.0, frame.size.1, frame.half.max(1.0), 0.0];
        for (block, floats) in self
            .blocks
            .iter()
            .zip([&shot.look, &shot.liquid, &shape[..]])
        {
            if 4 * floats.len() as u64 != block.size() {
                return Err("the liquid's numbers aren't the look's".into());
            }
            queue.write_buffer(block, 0, &bytes(floats));
        }
        let mut anew = self.edge.follow(&self.device, queue, encoder, frame);
        let same = match (&self.zone_of, &shot.zone) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            self.zone = zone_picture(&self.device, queue, shot.zone.as_deref());
            self.zone_of = shot.zone.clone();
            anew = true;
        }
        if anew {
            self.group = rest_group(
                &self.device,
                &self.layout,
                &self.blocks,
                &self.edge.map,
                &self.zone,
            );
        }
        Ok(())
    }

    /// The layouts of [`GROUPS`].
    pub fn layouts(&self) -> [&wgpu::BindGroupLayout; 2] {
        [self.maps.layout(), &self.layout]
    }

    /// Sets [`GROUPS`] in a pass.
    pub fn bind(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(GROUPS[0], self.maps.group(), &[]);
        pass.set_bind_group(GROUPS[1], &self.group, &[]);
    }
}

fn rest_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &[wgpu::Buffer; 3],
    edge: &wgpu::Texture,
    zone: &wgpu::Texture,
) -> wgpu::BindGroup {
    let views = [edge, zone].map(|t| t.create_view(&Default::default()));
    let mut entries: Vec<_> = blocks
        .iter()
        .map(|b| b.as_entire_binding())
        .chain(views.iter().map(wgpu::BindingResource::TextureView))
        .enumerate()
        .map(|(k, resource)| wgpu::BindGroupEntry {
            binding: k as u32,
            resource,
        })
        .collect();
    entries.sort_by_key(|e| e.binding);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("liquid"),
        layout,
        entries: &entries,
    })
}

/// The edge map: drawn anew whenever the shape changes, in the same frame.
struct Edge {
    map: wgpu::Texture,
    draw: wgpu::RenderPipeline,
    points: wgpu::BindGroupLayout,
    /// The outline it's of, as [`edge.wgsl`] takes it, and the map's size.
    of: (Vec<f32>, (u32, u32)),
}

const EDGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

impl Edge {
    fn new(device: &wgpu::Device) -> Edge {
        let points = group_layout(
            device,
            &[entry(
                0,
                buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            )],
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("edge"),
            source: wgpu::ShaderSource::Wgsl(include_str!("edge.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("edge"),
            bind_group_layouts: &[Some(&points)],
            immediate_size: 0,
        });
        let draw = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("edge"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(EDGE_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let size = (1, 1);
        Edge {
            map: picture(
                device,
                size,
                EDGE_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
            draw,
            points,
            of: (Vec::new(), size),
        }
    }

    /// Draws the map of `frame`'s outline, unless it's the one it is of. True: the map is another
    /// texture now.
    fn follow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) -> bool {
        let most = device.limits().max_texture_dimension_2d;
        let side = |v: f32| (v.max(0.0).ceil() as u32 + 2 * PAST).min(most);
        let size = (side(frame.size.0), side(frame.size.1));
        let (w, h) = frame.size;
        // (An outline of no area is the box's.)
        let whole = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
        let outline = match frame.outline.len() {
            0..=2 => &whole[..],
            _ => frame.outline,
        };
        let past = PAST as f32;
        let floats: Vec<f32> = [(past, past)]
            .iter()
            .chain(outline)
            .flat_map(|&(x, y)| [x, y])
            .collect();
        if self.of.0 == floats && self.of.1 == size {
            return false;
        }
        let anew = self.of.1 != size;
        if anew {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            self.map = picture(device, size, EDGE_FORMAT, usage);
        }
        let points = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline"),
            size: 4 * floats.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&points, 0, &bytes(&floats));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("outline"),
            layout: &self.points,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: points.as_entire_binding(),
            }],
        });
        let view = self.map.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("edge"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.draw);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        self.of = (floats, size);
        anew
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_reads_the_edges_map_where_it_is_drawn() {
        let said = format!("const EDGE_PAST: f32 = {:.1};", super::PAST);
        assert!(include_str!("../look/liquid.wgsl").contains(&said));
    }
}
