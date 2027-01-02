//! What draws the scenes on the graphics card: the liquid by the engine's look, the gas by its
//! light, as the engine makes it.

use crate::goo::{Goo, Map};
use std::borrow::Cow;

/// The liquid's own part of its shader; the engine's look goes in at its `// @look` line.
const GOO: &str = include_str!("../web/host.wgsl");
const GAS: &str = concat!(
    include_str!("../web/label.wgsl"),
    include_str!("../web/gas.wgsl")
);
/// The host's maps the look reads that are made on the processor: the text's and the dome's.
const ON_PROCESSOR: [usize; 2] = [4, 5];

/// A pass that fills its target with one triangle.
struct Pass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// What a pass's bindings are, in order from 0.
#[derive(Clone, Copy)]
enum Bound {
    Uniform,
    Map,
    Sampler,
}

impl Pass {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        label: &str,
        wgsl: Cow<'static, str>,
        bound: &[Bound],
    ) -> Pass {
        let entries: Vec<_> = (0..)
            .zip(bound)
            .map(|(binding, b)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: match b {
                    Bound::Uniform => wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    Bound::Map => wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    Bound::Sampler => {
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
                    }
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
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
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Pass { pipeline, layout }
    }

    fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        bound: Vec<wgpu::BindingResource>,
    ) {
        let entries: Vec<_> = (0..)
            .zip(bound)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

fn uniform(device: &wgpu::Device, floats: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: (floats * size_of::<f32>()) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn map(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("map"),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// A map made on the processor, on the card: handed over again only when it changed.
struct Copied {
    texture: wgpu::Texture,
    rgba: Vec<u8>,
}

impl Copied {
    fn new(device: &wgpu::Device) -> Copied {
        Copied {
            texture: map(device, 1, 1),
            rgba: Vec::new(),
        }
    }

    fn follow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &Map) {
        let whole = (m.w * m.h * 4) as usize;
        if whole == 0 || m.rgba.len() < whole || m.rgba == self.rgba {
            return;
        }
        if (self.texture.width(), self.texture.height()) != (m.w, m.h) {
            self.texture = map(device, m.w, m.h);
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            &m.rgba[..whole],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(m.w * 4),
                rows_per_image: None,
            },
            self.texture.size(),
        );
        self.rgba.clone_from(&m.rgba);
    }
}

pub struct Paint {
    goo: Pass,
    gas: Pass,
    /// The look's uniforms by name, its block and the shape's own, made with the first picture.
    names: Vec<&'static str>,
    uniforms: Vec<f32>,
    goo_blocks: Option<[wgpu::Buffer; 2]>,
    gas_block: wgpu::Buffer,
    copied: [Copied; 2],
    sampler: wgpu::Sampler,
    /// Stands in for the gas's light and its glare while it has none.
    none: wgpu::Texture,
}

impl Paint {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Paint {
        use Bound::{Map, Sampler, Uniform};
        let look = engine::look::splice(GOO, engine::look::WGSL);
        let goo = [Uniform, Uniform, Map, Map, Map, Map, Sampler, Map, Map];
        Paint {
            goo: Pass::new(device, format, "liquid", look.into(), &goo),
            gas: Pass::new(
                device,
                format,
                "gas",
                format!("{}{GAS}", engine::host::gas::WGSL).into(),
                &[Uniform, Map, Map, Sampler],
            ),
            names: engine::look::wgsl_uniforms(),
            uniforms: Vec::new(),
            goo_blocks: None,
            gas_block: uniform(device, 8),
            copied: [Copied::new(device), Copied::new(device)],
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            none: map(device, 1, 1),
        }
    }

    /// The liquid as its chip left it; nothing before its first step.
    pub fn goo(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        goo: &mut Goo,
        target: &wgpu::TextureView,
    ) {
        goo.uniforms(&self.names, &mut self.uniforms);
        for (copied, k) in self.copied.iter_mut().zip(ON_PROCESSOR) {
            copied.follow(device, queue, &goo.maps[k]);
        }
        let Some(maps) = goo.host.chip().and_then(|c| c.liquid().maps()) else {
            return;
        };
        let look = self.names.len() * 4;
        let own = self.uniforms.len() - look;
        let blocks = self
            .goo_blocks
            .get_or_insert_with(|| [uniform(device, look), uniform(device, own)]);
        queue.write_buffer(&blocks[0], 0, &bytes(&self.uniforms[..look]));
        queue.write_buffer(&blocks[1], 0, &bytes(&self.uniforms[look..]));
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let chip = maps.map(view);
        let made = [&self.copied[0], &self.copied[1]].map(|c| view(&c.texture));
        let mut bound = vec![blocks[0].as_entire_binding(), blocks[1].as_entire_binding()];
        bound.extend(chip.iter().map(wgpu::BindingResource::TextureView));
        bound.push(wgpu::BindingResource::Sampler(&self.sampler));
        bound.extend(made.iter().map(wgpu::BindingResource::TextureView));
        self.goo.draw(device, queue, target, bound);
    }

    /// The gas's light and its glare with the record between them, with `show` (`gas::GasScene::show`).
    pub fn gas(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        grids: crate::gas::Grids,
        show: &[f32],
        target: &wgpu::TextureView,
    ) {
        queue.write_buffer(&self.gas_block, 0, &bytes(show));
        let maps = [grids.light, grids.bloom];
        let views = maps.map(|t| t.unwrap_or(&self.none).create_view(&Default::default()));
        let mut bound = vec![self.gas_block.as_entire_binding()];
        bound.extend(views.iter().map(wgpu::BindingResource::TextureView));
        bound.push(wgpu::BindingResource::Sampler(&self.sampler));
        self.gas.draw(device, queue, target, bound);
    }
}
