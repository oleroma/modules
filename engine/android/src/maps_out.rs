//! The liquid's maps handed to the app's own renderer on the graphics chip: the app gives a
//! surface (an `android.media.ImageReader`'s, its buffers ones Android's renderer can sample)
//! and each step the engine copies its maps (flow, dye, height, sparkles) side by side into the
//! surface's next picture, on the chip, and presents it. The app takes each picture as a
//! hardware bitmap and draws its goo from it as it drew from its own bitmaps: nothing of the
//! liquid passes through the processor.
//!
//! The picture is [`WIDTH`] × [`HEIGHT`] texels: each map in its own column of the picture from
//! its top left corner, at [`AT`] across, its own size (the grid's cells, or the glints map's),
//! nothing past it.

use engine::fluid::FluidCore;

/// Where each map starts across the picture (GelFluid's order: glints, height, flow, dye).
pub const AT: [u32; 4] = [3 * COLUMN, 2 * COLUMN, 0, COLUMN];
/// A grid map's column: the widest grid and two clear texels, so a map read between its last
/// texels and past them reads no other map.
pub const COLUMN: u32 = FluidCore::MAX_W as u32 + 2;
pub const WIDTH: u32 = 3 * COLUMN + FluidCore::G as u32;
pub const HEIGHT: u32 = FluidCore::G as u32;

const BLIT: &str = r#"
@group(0) @binding(0) var t_flow: texture_2d<f32>;
@group(0) @binding(1) var t_ink: texture_2d<f32>;
@group(0) @binding(2) var t_height: texture_2d<f32>;
@group(0) @binding(3) var t_glints: texture_2d<f32>;
// Where each starts across: flow, dye, height, glints.
@group(0) @binding(4) var<uniform> at: vec4<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn texel(t: texture_2d<f32>, p: vec2<u32>, x0: u32) -> vec4<f32> {
    let q = vec2<u32>(p.x - x0, p.y);
    let n = textureDimensions(t);
    if (q.x >= n.x || q.y >= n.y) {
        return vec4<f32>(0.0);
    }
    return textureLoad(t, q, 0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<u32>(pos.xy);
    if (p.x >= at.w) {
        return texel(t_glints, p, at.w);
    }
    if (p.x >= at.z) {
        return texel(t_height, p, at.z);
    }
    if (p.x >= at.y) {
        return texel(t_ink, p, at.y);
    }
    return texel(t_flow, p, at.x);
}
"#;

/// The pass that copies the maps side by side into a picture.
pub struct Atlas {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    at: wgpu::Buffer,
    /// The copy's group, and the liquid's maps it was made for.
    group: Option<(u64, wgpu::BindGroup)>,
}

/// The surface the maps go to, and the pass that copies them there.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub struct MapsOut {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    atlas: Atlas,
    /// Pictures presented, and why the last one couldn't be (none: it was).
    pub shown: u64,
    pub trouble: Option<String>,
    /// Time spent getting a picture, drawing into it and presenting it, ns, all told.
    pub spent: [u64; 3],
    /// How pictures are presented.
    pub mode: wgpu::PresentMode,
    #[cfg(target_os = "android")]
    _window: crate::chip::Window,
}

fn tex(binding: u32) -> wgpu::BindGroupLayoutEntry {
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

/// The pictures' format: the bytes as the maps hold them.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Atlas {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquid maps out"),
            source: wgpu::ShaderSource::Wgsl(BLIT.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("liquid maps out"),
            entries: &[
                tex(0),
                tex(1),
                tex(2),
                tex(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("liquid maps out"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquid maps out"),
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
                targets: &[Some(FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let at = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("liquid maps out"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Atlas {
            pipeline,
            layout,
            at,
            group: None,
        }
    }

    /// The liquid's `maps` (flow, dye, height, glints, as [`Liquid::maps`] has them, `made`
    /// counting them made anew) side by side onto `view` ([`WIDTH`] × [`HEIGHT`]), recorded
    /// into `encoder`.
    ///
    /// [`Liquid::maps`]: engine::gpu::liquid::Liquid::maps
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        maps: [&wgpu::Texture; 4],
        made: u64,
        view: &wgpu::TextureView,
    ) {
        if self.group.as_ref().is_none_or(|(m, _)| *m != made) {
            let views: Vec<wgpu::TextureView> = maps
                .iter()
                .map(|t| t.create_view(&Default::default()))
                .collect();
            let at = [AT[2], AT[3], AT[1], AT[0]];
            queue.write_buffer(
                &self.at,
                0,
                &at.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
            );
            fn entry(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
                wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(v),
                }
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("liquid maps out"),
                layout: &self.layout,
                entries: &[
                    entry(0, &views[0]),
                    entry(1, &views[1]),
                    entry(2, &views[2]),
                    entry(3, &views[3]),
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.at.as_entire_binding(),
                    },
                ],
            });
            self.group = Some((made, group));
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("liquid maps out"),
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
            if let Some((_, group)) = &self.group {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl MapsOut {
    /// The maps' way onto `surface` for `device` on `adapter`: plain 8-bit RGBA ([`FORMAT`]),
    /// the newest picture shown at once.
    pub fn new(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        #[cfg(target_os = "android")] window: crate::chip::Window,
    ) -> Result<MapsOut, String> {
        let caps = surface.get_capabilities(adapter);
        if !caps.formats.contains(&FORMAT) {
            return Err(format!(
                "the maps' surface takes no Rgba8Unorm: {:?}",
                caps.formats
            ));
        }
        // The app takes pictures as they come: the newest replaces any not yet taken, and the
        // engine never waits for the app.
        let present_mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::Fifo);
        let alpha_mode = [
            wgpu::CompositeAlphaMode::Inherit,
            wgpu::CompositeAlphaMode::PreMultiplied,
            wgpu::CompositeAlphaMode::PostMultiplied,
        ]
        .into_iter()
        .find(|m| caps.alpha_modes.contains(m))
        .unwrap_or(caps.alpha_modes[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: FORMAT,
            width: WIDTH,
            height: HEIGHT,
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(device, &config);
        Ok(MapsOut {
            surface,
            config,
            atlas: Atlas::new(device),
            shown: 0,
            trouble: None,
            spent: [0; 3],
            mode: present_mode,
            #[cfg(target_os = "android")]
            _window: window,
        })
    }

    /// The last step of `liquid` submitted ([`Liquid::submit_held`]), with its maps drawn into
    /// the surface's next picture in the same submission and presented when `show` (the frame's
    /// last step). False when no picture was drawn ([`MapsOut::trouble`] says why, if it was
    /// asked for).
    ///
    /// [`Liquid::submit_held`]: engine::gpu::liquid::Liquid::submit_held
    pub fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        liquid: &mut engine::gpu::liquid::Liquid,
        show: bool,
    ) -> bool {
        if !show || liquid.maps().is_none() {
            liquid.submit_held(queue);
            return false;
        }
        let t0 = std::time::Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                liquid.submit_held(queue);
                self.surface.configure(device, &self.config);
                self.trouble = Some("the surface was outdated: configured again".into());
                return false;
            }
            _ => {
                liquid.submit_held(queue);
                self.trouble = Some("no picture to draw into".into());
                return false;
            }
        };
        let t1 = std::time::Instant::now();
        let view = frame.texture.create_view(&Default::default());
        if let Some((encoder, maps, made)) = liquid.held() {
            self.atlas.record(device, queue, encoder, maps, made, &view);
        } else {
            // Its commands went already: the maps on their own.
            let mut encoder = device.create_command_encoder(&Default::default());
            if let Some(maps) = liquid.maps() {
                self.atlas
                    .record(device, queue, &mut encoder, maps, liquid.made(), &view);
            }
            queue.submit([encoder.finish()]);
        }
        liquid.submit_held(queue);
        let t2 = std::time::Instant::now();
        queue.present(frame);
        self.spent[0] += (t1 - t0).as_nanos() as u64;
        self.spent[1] += (t2 - t1).as_nanos() as u64;
        self.spent[2] += t2.elapsed().as_nanos() as u64;
        self.shown += 1;
        self.trouble = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::host::{Host, Shape};
    use engine::pushes::Finger;

    fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<Vec<[u8; 4]>> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).div_ceil(256) * 256;
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut e = device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            t.size(),
        );
        queue.submit([e.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the copy");
        let d = buf.slice(..).get_mapped_range().expect("mapped");
        (0..h as usize)
            .map(|j| {
                (0..w as usize)
                    .map(|i| {
                        let a = j * row as usize + 4 * i;
                        [d[a], d[a + 1], d[a + 2], d[a + 3]]
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn each_map_lands_in_its_own_column_of_the_picture_as_it_is() {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no Vulkan device here: nothing to draw");
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
        // A stirred dot with sparkles, as Swipely's.
        let mut host = Host::default();
        host.gpu = true;
        host.vals = engine::host::profile::values("swipely").unwrap();
        let mut liquid = engine::gpu::liquid::Liquid::new(&device);
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 45.0,
            hy: 45.0,
            rc: 45.0,
        };
        for k in 0..20 {
            let finger = Finger {
                x: 20.0,
                y: -10.0 + k as f32,
                vx: 0.0,
                vy: 600.0,
            };
            let len = host.step_len();
            host.step(len, &shape, Some((finger, (0.0, 0.0))));
            let layer = host.layer();
            for i in host.take_fed() {
                liquid.step(&device, &queue, &i, &layer).unwrap();
            }
        }
        let picture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut atlas = Atlas::new(&device);
        let mut encoder = device.create_command_encoder(&Default::default());
        atlas.record(
            &device,
            &queue,
            &mut encoder,
            liquid.maps().expect("its maps"),
            liquid.made(),
            &picture.create_view(&Default::default()),
        );
        queue.submit([encoder.finish()]);
        let got = read(&device, &queue, &picture);
        let maps = liquid.maps().unwrap();
        // GelFluid's order: glints, height, flow, dye; liquid.maps(): flow, dye, height, glints.
        for (map, at) in [
            (maps[0], AT[2]),
            (maps[1], AT[3]),
            (maps[2], AT[1]),
            (maps[3], AT[0]),
        ] {
            let want = read(&device, &queue, map);
            let (w, h) = (want[0].len(), want.len());
            for j in 0..HEIGHT as usize {
                for i in 0..(w + 2).min(WIDTH as usize - at as usize) {
                    let px = got[j][at as usize + i];
                    if i < w && j < h {
                        assert_eq!(
                            px, want[j][i],
                            "map at {at}: texel {i}, {j} as the chip drew it"
                        );
                    } else {
                        assert_eq!(px, [0; 4], "map at {at}: nothing past it ({i}, {j})");
                    }
                }
            }
        }
        let lit = got.iter().flatten().filter(|p| p[2] > 0).count();
        assert!(lit > 0, "the picture holds something");
    }
}
