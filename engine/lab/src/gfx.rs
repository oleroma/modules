//! The liquid on the graphics card: each frame the engine moves on, its maps go to textures, the
//! shared look (engine::look::WGSL inside the playground's host.wgsl, the very shader the web
//! page runs) draws the picture at real size into a texture of its own, and the compositor paints
//! that texture at the effect slot, each of its pixels a `zoom`-wide square (nearest, unsmoothed).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use playground::goo::{Goo, Stream};
use playground::settings::S;
use rune::compose::{Compositor, DeviceKey, Frame};

/// The effect slot's mark.
pub const SLOT: u32 = 7;

const HOST: &str = include_str!("../../playground/web/host.wgsl");

const PAINT: &str = r#"
struct Place { rect: vec4<f32>, viewport: vec2<f32>, encoded: f32, pad: f32 }
var<immediate> place: Place;
// Where the text's cover picture sits on the picture (uv), whether there is text, one texel down.
struct Words { rect: vec4<f32>, on: f32, down: f32, pad: vec2<f32> }
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;
@group(0) @binding(2) var cover: texture_2d<f32>;
@group(0) @binding(3) var<uniform> words: Words;

struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let at = (place.rect.xy + corner * place.rect.zw) / place.viewport * 2.0 - 1.0;
    return Out(vec4<f32>(at.x, -at.y, 0.0, 1.0), corner);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    var c = textureSample(image, nearest, in.uv).rgb;
    // The letters over the liquid, as the web page's text box draws them: white at 0.92, with a
    // soft shadow a pixel down.
    let t = (in.uv - words.rect.xy) / words.rect.zw;
    let inside = all(t >= vec2<f32>(0.0)) && all(t <= vec2<f32>(1.0));
    let a = textureSample(cover, nearest, t).r;
    let s = textureSample(cover, nearest, t - vec2<f32>(0.0, words.down)).r;
    if (words.on > 0.5 && inside) {
        c = mix(c, vec3<f32>(0.0), 0.35 * s * (1.0 - a));
        c = mix(c, vec3<f32>(1.0), 0.92 * a);
    }
    // The picture is sRGB-encoded; a linear target encodes on write.
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, place.encoded > 0.5), 1.0);
}
"#;

/// What lives on one device.
struct Card {
    key: DeviceKey,
    goo: wgpu::RenderPipeline,
    goo_layout: wgpu::BindGroupLayout,
    look_buf: wgpu::Buffer,
    dot_buf: wgpu::Buffer,
    linear: wgpu::Sampler,
    nearest: wgpu::Sampler,
    maps: [Option<wgpu::Texture>; 5],
    goo_group: Option<wgpu::BindGroup>,
    /// The picture at real size, and the group that paints it (with the text's cover).
    picture: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup)>,
    words_buf: wgpu::Buffer,
    /// The paint group needs making again (a new picture or a new cover texture).
    repaint: bool,
    paint_module: wgpu::ShaderModule,
    paint_layout: wgpu::BindGroupLayout,
    paint: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
}

const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

impl Card {
    fn new(device: &wgpu::Device, key: DeviceKey, look_floats: usize, dot_floats: usize) -> Card {
        // The look goes in at the host's "// @look" line, whatever its line endings (Windows checkouts use CRLF).
        let code = engine::look::splice(HOST, engine::look::WGSL);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("goo"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let goo_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("goo"),
            entries: &[
                uniform_entry(0),
                uniform_entry(1),
                tex_entry(2),
                tex_entry(3),
                tex_entry(4),
                tex_entry(5),
                entry(
                    6,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                tex_entry(7),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&goo_layout)],
            immediate_size: 0,
        });
        let goo = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("goo"),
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
                targets: &[Some(PICTURE.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let buffer = |size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (size.max(4) * 4) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sampler = |f: wgpu::FilterMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: f,
                min_filter: f,
                ..Default::default()
            })
        };
        let paint_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint"),
            entries: &[
                tex_entry(0),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                tex_entry(2),
                uniform_entry(3),
            ],
        });
        Card {
            key,
            goo,
            goo_layout,
            look_buf: buffer(look_floats),
            dot_buf: buffer(dot_floats),
            linear: sampler(wgpu::FilterMode::Linear),
            nearest: sampler(wgpu::FilterMode::Nearest),
            maps: Default::default(),
            goo_group: None,
            picture: None,
            words_buf: buffer(8),
            repaint: true,
            paint_module: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("paint"),
                source: wgpu::ShaderSource::Wgsl(PAINT.into()),
            }),
            paint_layout,
            paint: HashMap::new(),
        }
    }

    fn paint_for(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> &wgpu::RenderPipeline {
        let (module, bgl) = (&self.paint_module, &self.paint_layout);
        self.paint.entry(format).or_insert_with(|| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(bgl)],
                immediate_size: 32,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("paint"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    /// The engine's maps onto the card, made anew when a size changed.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, goo: &Goo) {
        let mut fresh = self.goo_group.is_none();
        for (k, m) in goo.maps.iter().enumerate() {
            let size = wgpu::Extent3d {
                width: m.w.max(1),
                height: m.h.max(1),
                depth_or_array_layers: 1,
            };
            let remake = self.maps[k]
                .as_ref()
                .is_none_or(|t| t.width() != size.width || t.height() != size.height);
            if remake {
                self.maps[k] = Some(device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                }));
                fresh = true;
            }
            if m.rgba.len() >= (size.width * size.height * 4) as usize {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: self.maps[k].as_ref().unwrap(),
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &m.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(size.width * 4),
                        rows_per_image: None,
                    },
                    size,
                );
            }
        }
        if fresh {
            self.repaint = true;
            let view = |k: usize| {
                self.maps[k]
                    .as_ref()
                    .unwrap()
                    .create_view(&Default::default())
            };
            let views: Vec<wgpu::TextureView> = (0..5).map(view).collect();
            self.goo_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("goo"),
                layout: &self.goo_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.look_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.dot_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&views[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&views[3]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(&self.linear),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(&views[4]),
                    },
                ],
            }));
        }
    }

    /// The look's group with the liquid on the graphics chip's maps (and the text's cover).
    fn gpu_group(&self, device: &wgpu::Device, maps: [&wgpu::Texture; 4]) -> wgpu::BindGroup {
        let views: Vec<wgpu::TextureView> = maps
            .iter()
            .map(|t| t.create_view(&Default::default()))
            .collect();
        let cover = self.maps[4]
            .as_ref()
            .unwrap()
            .create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("goo gpu"),
            layout: &self.goo_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.look_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.dot_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&views[3]),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&self.linear),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&cover),
                },
            ],
        })
    }

    /// The picture's texture, `w` × `h` px, and the group that paints it with the text's cover.
    fn picture(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        let same = self
            .picture
            .as_ref()
            .is_some_and(|(t, _, _)| t.width() == w && t.height() == h);
        if same && !self.repaint {
            return;
        }
        let (t, view) = match self.picture.take() {
            Some((t, view, _)) if same => (t, view),
            _ => {
                let t = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("picture"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: PICTURE,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = t.create_view(&Default::default());
                (t, view)
            }
        };
        let cover = self.maps[4]
            .as_ref()
            .unwrap()
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.paint_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.nearest),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&cover),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.words_buf.as_entire_binding(),
                },
            ],
        });
        self.picture = Some((t, view, group));
        self.repaint = false;
    }
}

/// Moves the liquid on, draws it, and paints it at the slot; Rune draws everything else.
pub struct GooPaint {
    lab: Arc<crate::Lab>,
    names: Vec<&'static str>,
    uniforms: Vec<f32>,
    card: Option<Card>,
    time: f64,
    /// Time since the liquid's last frame, s: it moves on at the frame rate the engine gives
    /// (its Performance level, dropped by the governor when frames run late), not every redraw.
    since: f64,
    /// The screen's rate as the shortest gap between redraws shows it, s, and the rate handed to
    /// the engine, Hz.
    screen: (f64, i32),
    /// What the text's cover picture was made for: text, size, shape and pixel density.
    words: Option<(String, [u32; 4])>,
    /// The Gas scene, drawn in place of the liquid while it is picked.
    gas: crate::gas::GasPaint,
}

impl GooPaint {
    pub fn new(lab: Arc<crate::Lab>) -> GooPaint {
        GooPaint {
            gas: crate::gas::GasPaint::new(lab.clone()),
            lab,
            names: engine::look::wgsl_uniforms(),
            uniforms: Vec::new(),
            card: None,
            time: 0.0,
            since: 0.0,
            screen: (1.0, 0),
            words: None,
        }
    }

    /// The text's cover picture made again when the text, its size, the shape or the density changed.
    fn words(&mut self, goo: &mut Goo) {
        let text = self.lab.words.lock().unwrap().clone();
        let b = goo.shape();
        let size = goo.get(S::TEXT_SIZE);
        let key = [
            size.to_bits(),
            b.hx.to_bits(),
            b.hy.to_bits(),
            goo.dpr.to_bits(),
        ];
        if self
            .words
            .as_ref()
            .is_some_and(|(t, k)| *t == text && *k == key)
        {
            return;
        }
        let (w, h, cover) = crate::words::cover(&text, size, b.hx, b.hy, goo.dpr);
        goo.set_text(w, h, &cover);
        self.words = Some((text, key));
    }
}

impl<St: 'static> Compositor<St> for GooPaint {
    fn features(&self) -> wgpu::Features {
        wgpu::Features::IMMEDIATES
    }

    fn render(&mut self, f: &mut Frame<'_, St>) {
        let Some(slot) = f.effect_slot(SLOT) else {
            return f.draw_ui();
        };
        let [_, _, sw, sh] = slot.rect;
        let scale = slot.scale.max(0.5);
        if self.lab.showing_gas.load(Ordering::Relaxed) {
            return self.gas.render(f, slot.rect, scale);
        }
        let lab = self.lab.clone();
        let mut goo = lab.goo.lock().unwrap();
        let zoom = goo.get(S::ZOOM).round().max(1.0);
        // The picture at real size: the slot's device pixels over the zoom.
        let (pw, ph) = (
            ((sw / zoom).ceil() as u32).max(1),
            ((sh / zoom).ceil() as u32).max(1),
        );
        goo.size = (pw as f32 / scale, ph as f32 / scale);
        goo.dpr = scale;
        // Until the mouse first moves it, a stream of ink circles round to show it alive.
        self.time += f.dt;
        if self.time < 1.5 {
            let (cx, cy) = (goo.size.0 / 2.0, goo.size.1 / 2.0);
            let a = self.time as f32 * 5.0;
            goo.stream_at(Some(Stream {
                x: cx + 120.0 * a.cos(),
                y: cy + 12.0 * a.sin(),
                vx: -600.0 * a.sin(),
                vy: 60.0 * a.cos(),
            }));
        } else if self.time - f.dt < 1.5 {
            goo.stream_at(None);
        }
        goo.host.use_device(f.device);
        // The screen's rate (gaps under 1/360 s are the display link catching up, not the screen).
        if f.dt > 1.0 / 360.0 && f.dt < self.screen.0 {
            self.screen.0 = f.dt;
        }
        let hz = (1.0 / self.screen.0).round() as i32;
        if hz != self.screen.1 {
            self.screen.1 = hz;
            // A PC: plugged in, so the system's power mode is the normal one.
            goo.host.set_power(engine::governor::Mode::Normal, hz);
        }
        self.since += f.dt;
        // A liquid frame once the engine's frame time has come (within half a redraw).
        let due = self.since + 0.5 * f.dt >= 1.0 / goo.host.fps().max(1) as f64;
        if lab.paused.load(Ordering::Relaxed) {
            self.since = 0.0;
        } else if due {
            let (t0, n) = (Instant::now(), goo.steps);
            goo.advance(self.since as f32);
            goo.host.run_chip(f.queue);
            let work = t0.elapsed().as_secs_f32() * 1000.0;
            goo.host.frame_time(work, self.since as f32 * 1000.0);
            self.since = 0.0;
            let note = goo
                .host
                .chip()
                .and_then(|c| c.error())
                .unwrap_or_default()
                .to_owned();
            let mut st = lab.stats.lock().unwrap();
            st.frames += 1;
            st.steps += goo.steps - n;
            st.busy += t0.elapsed().as_secs_f64();
            if !note.is_empty() {
                st.note = note;
            }
        }
        {
            let mut st = lab.stats.lock().unwrap();
            st.ripple = goo.ripple();
            st.cell_asked = goo.cell();
            st.cell = goo.cell_in_use();
            st.asked = goo.ripple_asked();
            st.grid = (goo.out().cells_x, goo.out().cells_y);
            st.chip = false;
            if let Some(liquid) = goo.host.chip().map(|c| c.liquid()) {
                let [_, _, nx, ny] = liquid.grid();
                st.grid = (nx as i32, ny as i32);
                st.chip = true;
                if nx > 0.0 {
                    st.cell = liquid.cell() * st.ripple;
                }
            }
        }
        self.words(&mut goo);
        goo.uniforms(&self.names, &mut self.uniforms);
        let look_floats = self.names.len() * 4;
        // On the graphics chip, the look reads the liquid's own maps (the host put its grid in
        // the uniforms).
        let chip_maps = goo
            .host
            .chip()
            .and_then(|c| c.liquid().maps())
            .map(|m| m.map(|t| t.clone()));
        let (device, queue) = (f.device, f.queue);
        if self.card.as_ref().is_none_or(|c| c.key != f.device_key()) {
            self.card = Some(Card::new(
                device,
                f.device_key(),
                look_floats,
                self.uniforms.len() - look_floats,
            ));
        }
        let card = self.card.as_mut().unwrap();
        card.upload(device, queue, &goo);
        // Where the text's cover sits on the picture: centred on the shape as it is shown.
        let [x, y, hx, hy, _] = goo.shown_box();
        let (gw, gh) = goo.size;
        let ch = goo.maps[4].h.max(1) as f32;
        let words = [
            (x - hx) / gw,
            (y - hy) / gh,
            2.0 * hx / gw,
            2.0 * hy / gh,
            if goo.maps[4].w * goo.maps[4].h > 1 {
                1.0
            } else {
                0.0
            },
            1.0 / ch,
            0.0,
            0.0,
        ];
        queue.write_buffer(&card.words_buf, 0, bytemuck::cast_slice(&words));
        drop(goo);
        card.picture(device, pw, ph);
        queue.write_buffer(
            &card.look_buf,
            0,
            bytemuck::cast_slice(&self.uniforms[..look_floats]),
        );
        queue.write_buffer(
            &card.dot_buf,
            0,
            bytemuck::cast_slice(&self.uniforms[look_floats..]),
        );
        {
            let (_, view, _) = card.picture.as_ref().unwrap();
            let mut pass = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("goo"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&card.goo);
            match chip_maps.as_ref() {
                Some(maps) => pass.set_bind_group(0, &card.gpu_group(device, maps.each_ref()), &[]),
                None => pass.set_bind_group(0, card.goo_group.as_ref(), &[]),
            }
            pass.draw(0..3, 0..1);
        }
        let clear = f.rt.clear_color();
        f.ui.set_fade_stops(f.rt.fade_stops());
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, f.size);
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != SLOT {
                return;
            }
            let [x, y, _, _] = site.instance.rect;
            // Whole zoom-wide squares: the picture's own pixels, blown up.
            let (w, h) = (pw as f32 * zoom, ph as f32 * zoom);
            let place = [
                x - site.origin[0],
                y - site.origin[1],
                w,
                h,
                site.size[0] as f32,
                site.size[1] as f32,
                if site.srgb_blend { 1.0 } else { 0.0 },
                0.0,
            ];
            pass.set_pipeline(card.paint_for(device, site.format));
            pass.set_bind_group(0, &card.picture.as_ref().unwrap().2, &[]);
            pass.set_immediates(0, bytemuck::cast_slice(&place));
            pass.draw(0..4, 0..1);
        });
    }

    fn release_gpu(&mut self) {
        self.card = None;
        self.gas.release();
    }

    fn animating(&self) -> bool {
        true
    }
}
