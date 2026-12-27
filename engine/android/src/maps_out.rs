//! The liquid's maps handed to the app's own renderer on the graphics chip: the app gives a
//! ring of hardware buffers ([`RING`] of them, ones Android's renderer can sample), the engine
//! imports them as its own textures, and each step it copies its maps (flow, dye, height,
//! sparkles) side by side into the ring's next buffer, in the step's own submission. Once that
//! submission is done it says which buffer is the newest finished ([`MapsOut::done`]); the app
//! draws its goo from that one, wrapped once as a hardware bitmap. Nothing of the liquid passes
//! through the processor, and nothing is presented. A liquid that starts anew leaves the pictures
//! of the last one behind ([`MapsOut::anew`]).
//!
//! The picture is [`WIDTH`] × [`HEIGHT`] texels: each map in its own column of the picture from
//! its top left corner, at [`AT`] across, its own size (the grid's cells, or the glints map's),
//! nothing past it.

use engine::fluid::FluidCore;
use std::time::Duration;

/// Where each map starts across the picture (GelFluid's order: glints, height, flow, dye).
pub const AT: [u32; 4] = [3 * COLUMN, 2 * COLUMN, 0, COLUMN];
/// A grid map's column: the widest grid and two clear texels, so a map read between its last
/// texels and past them reads no other map.
pub const COLUMN: u32 = FluidCore::MAX_W as u32 + 2;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const WIDTH: u32 = 3 * COLUMN + FluidCore::G as u32;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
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

/// The buffers the app takes pictures from, a ring.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const RING: usize = 8;

/// How long the first picture of a liquid that starts anew is waited for: half a frame at 120 Hz.
/// The app has no older one to show meanwhile, and the liquid's thread has the rest of the frame.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const FIRST_WAIT: Duration = Duration::from_millis(4);

/// The ring of pictures the maps go to, and the pass that copies them there.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub struct MapsOut {
    pictures: Vec<(wgpu::Texture, wgpu::TextureView)>,
    atlas: Atlas,
    /// Pictures drawn, the ring's next, and the newest finished: its place in the ring and
    /// how many were finished, (count << 8) | place (none yet: 0).
    pub shown: u64,
    /// The liquid shown now started with this picture (they count from 1).
    from: u64,
    /// The liquids whose first picture was waited for, and how many of them had it in time.
    pub firsts: (u64, u64),
    next: usize,
    done: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub trouble: Option<String>,
    /// Time spent drawing pictures and submitting the steps with them, ns, all told.
    pub spent: u64,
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
    /// The maps' way into `pictures`, the app's buffers as `device`'s textures ([`WIDTH`] ×
    /// [`HEIGHT`], [`FORMAT`], a ring).
    pub fn new(device: &wgpu::Device, pictures: Vec<wgpu::Texture>) -> MapsOut {
        MapsOut {
            pictures: pictures
                .into_iter()
                .map(|t| {
                    let v = t.create_view(&Default::default());
                    (t, v)
                })
                .collect(),
            atlas: Atlas::new(device),
            shown: 0,
            from: 1,
            firsts: (0, 0),
            next: 0,
            done: Default::default(),
            trouble: None,
            spent: 0,
        }
    }

    /// The liquid starts anew: the pictures drawn so far are of one that is gone.
    pub fn anew(&mut self) {
        self.from = self.shown + 1;
    }

    /// The newest finished picture of the liquid shown now: its place in the ring and how many
    /// were finished, or none.
    pub fn done(&self) -> Option<(usize, u64)> {
        let d = self.done.load(std::sync::atomic::Ordering::Acquire);
        let (place, count) = ((d & 0xFF) as usize, d >> 8);
        (count >= self.from).then_some((place, count))
    }

    /// The last step of `liquid` submitted ([`Liquid::submit_held`]), with its maps drawn into
    /// the ring's next picture in the same submission when `show` (the frame's last step). The
    /// first picture of a liquid is waited for up to `first_wait` ([`FIRST_WAIT`]). False when no
    /// picture was drawn: a liquid at rest ([`Liquid::rests`]) keeps its last.
    ///
    /// [`Liquid::submit_held`]: engine::gpu::liquid::Liquid::submit_held
    /// [`Liquid::rests`]: engine::gpu::liquid::Liquid::rests
    pub fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        liquid: &mut engine::gpu::liquid::Liquid,
        show: bool,
        first_wait: Duration,
    ) -> bool {
        let drawn = liquid.rests() && self.done().is_some();
        if !show || drawn || self.pictures.is_empty() || liquid.maps().is_none() {
            liquid.submit_held(queue);
            return false;
        }
        let t0 = std::time::Instant::now();
        let place = self.next;
        self.next = (place + 1) % self.pictures.len();
        let view = &self.pictures[place].1;
        if let Some((encoder, maps, made)) = liquid.held() {
            self.atlas.record(device, queue, encoder, maps, made, view);
            liquid.submit_held(queue);
        } else {
            // Its commands went already: the maps on their own.
            let mut encoder = device.create_command_encoder(&Default::default());
            if let Some(maps) = liquid.maps() {
                self.atlas
                    .record(device, queue, &mut encoder, maps, liquid.made(), view);
            }
            queue.submit([encoder.finish()]);
        }
        self.shown += 1;
        let done = self.done.clone();
        let mark = (self.shown << 8) | place as u64;
        queue.on_submitted_work_done(move || {
            done.store(mark, std::sync::atomic::Ordering::Release);
        });
        if self.shown == self.from {
            // Out of time: the app has none yet, and gets it with the next step.
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(first_wait),
            });
            self.firsts.0 += 1;
            self.firsts.1 += u64::from(self.done().is_some());
        }
        self.spent += t0.elapsed().as_nanos() as u64;
        self.trouble = None;
        true
    }
}

/// The app's hardware buffers as textures of `device`, through Vulkan's Android hardware
/// buffer import (the device opened with it: [`open_device`]): each [`WIDTH`] × [`HEIGHT`]
/// RGBA 8 bits, made for sampling and drawing into.
///
/// # Safety
/// Each buffer must be a live `AHardwareBuffer` of that size and format, and `device` one
/// [`open_device`] made.
#[cfg(target_os = "android")]
pub unsafe fn import(
    device: &wgpu::Device,
    buffers: &[*mut ndk_sys::AHardwareBuffer],
) -> Result<Vec<wgpu::Texture>, String> {
    use ash::vk;
    use wgpu::hal::api::Vulkan;
    let hal_desc = wgpu::hal::TextureDescriptor {
        label: Some("liquid maps picture"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUses::COLOR_TARGET | wgpu::TextureUses::RESOURCE,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: vec![],
    };
    let desc = wgpu::TextureDescriptor {
        label: Some("liquid maps picture"),
        size: hal_desc.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    let mut out = Vec::with_capacity(buffers.len());
    for &buffer in buffers {
        // SAFETY: the device is wgpu's Vulkan one ([`open_device`]); every handle made here
        // goes to wgpu, which destroys the image and frees its memory with the texture.
        let hal_texture = unsafe {
            let Some(hal) = device.as_hal::<Vulkan>() else {
                return Err("not a Vulkan device".into());
            };
            let raw = hal.raw_device();
            let instance = hal.shared_instance().raw_instance();
            let ahb =
                ash::android::external_memory_android_hardware_buffer::Device::new(instance, raw);
            let mut props = vk::AndroidHardwareBufferPropertiesANDROID::default();
            ahb.get_android_hardware_buffer_properties(buffer.cast(), &mut props)
                .map_err(|e| format!("buffer properties: {e}"))?;
            let mut external = vk::ExternalMemoryImageCreateInfo::default()
                .handle_types(vk::ExternalMemoryHandleTypeFlags::ANDROID_HARDWARE_BUFFER_ANDROID);
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R8G8B8A8_UNORM)
                .extent(vk::Extent3D {
                    width: WIDTH,
                    height: HEIGHT,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .push_next(&mut external);
            let image = raw
                .create_image(&info, None)
                .map_err(|e| format!("image: {e}"))?;
            let mut import =
                vk::ImportAndroidHardwareBufferInfoANDROID::default().buffer(buffer.cast());
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
            let kind = props.memory_type_bits.trailing_zeros();
            let alloc = vk::MemoryAllocateInfo::default()
                .allocation_size(props.allocation_size)
                .memory_type_index(kind)
                .push_next(&mut import)
                .push_next(&mut dedicated);
            let memory = match raw.allocate_memory(&alloc, None) {
                Ok(m) => m,
                Err(e) => {
                    raw.destroy_image(image, None);
                    return Err(format!("memory: {e}"));
                }
            };
            if let Err(e) = raw.bind_image_memory(image, memory, 0) {
                raw.destroy_image(image, None);
                raw.free_memory(memory, None);
                return Err(format!("bind: {e}"));
            }
            hal.texture_from_raw(
                image,
                &hal_desc,
                None,
                wgpu::hal::vulkan::TextureMemory::Dedicated(memory),
            )
        };
        // SAFETY: the texture is this device's, made with `desc`'s size, format and uses.
        out.push(unsafe {
            device.create_texture_from_hal::<Vulkan>(
                hal_texture,
                &desc,
                wgpu::TextureUses::UNINITIALIZED,
            )
        });
    }
    Ok(out)
}

/// The device and queue of `adapter`, with Vulkan's Android hardware buffer import on
/// ([`import`]); none where the adapter can't.
///
/// # Safety
/// `adapter` must be a Vulkan adapter.
#[cfg(target_os = "android")]
pub unsafe fn open_device(adapter: &wgpu::Adapter) -> Option<(wgpu::Device, wgpu::Queue)> {
    use wgpu::hal::api::Vulkan;
    let wanted = [
        ash::android::external_memory_android_hardware_buffer::NAME,
        ash::ext::queue_family_foreign::NAME,
    ];
    let desc = engine::gpu::clock::timed(adapter);
    // SAFETY: wgpu's own adapter, opened once with its own features and limits.
    let open = unsafe {
        let hal = adapter.as_hal::<Vulkan>()?;
        let instance = hal.shared_instance().raw_instance();
        let have = instance
            .enumerate_device_extension_properties(hal.raw_physical_device())
            .ok()?;
        let has = |n: &std::ffi::CStr| have.iter().any(|e| e.extension_name_as_c_str() == Ok(n));
        if !wanted.iter().all(|n| has(n)) {
            return None;
        }
        hal.open_with_callback(
            desc.required_features,
            &desc.required_limits,
            &desc.memory_hints,
            Some(Box::new(move |args| {
                for n in wanted {
                    if !args.extensions.contains(&n) {
                        args.extensions.push(n);
                    }
                }
            })),
        )
        .ok()?
    };
    // SAFETY: the device was opened from this adapter just now.
    unsafe { adapter.create_device_from_hal(open, &desc) }.ok()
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

    /// A device to draw with; none where there is no Vulkan.
    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no Vulkan device here: nothing to draw");
            return None;
        };
        Some(pollster::block_on(adapter.request_device(&Default::default())).expect("a device"))
    }

    fn picture(device: &wgpu::Device) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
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
        })
    }

    #[test]
    fn a_swipe_never_shows_the_last_ones_liquid() {
        // Review 2026-12-23, number 9: a swipe's first frames showed the liquid of the one before.
        let Some((device, queue)) = device() else {
            return;
        };
        let long = Duration::from_secs(20);
        let mut host = Host::default();
        host.gpu = true;
        let mut liquid = engine::gpu::liquid::Liquid::new(&device);
        liquid.hold(true);
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 45.0,
            hy: 45.0,
            rc: 45.0,
        };
        let mut out = MapsOut::new(&device, (0..RING).map(|_| picture(&device)).collect());
        let mut step = |out: &mut MapsOut, show: bool, wait: Duration| {
            let len = host.step_len();
            host.step(len, &shape, None);
            let layer = host.layer();
            for i in host.take_fed() {
                liquid.step(&device, &queue, &i, &layer).unwrap();
            }
            out.show(&device, &queue, &mut liquid, show, wait);
        };
        assert_eq!(out.done(), None);
        step(&mut out, true, long);
        assert_eq!(
            out.done(),
            Some((0, 1)),
            "a liquid's first is there at once"
        );
        for _ in 0..3 {
            step(&mut out, true, long);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert_eq!(out.done(), Some((3, 4)));

        // The next swipe: its first step's maps aren't the frame's last.
        out.anew();
        assert_eq!(out.done(), None, "the last swipe's are gone");
        step(&mut out, false, long);
        assert_eq!(out.done(), None);
        step(&mut out, true, long);
        assert_eq!(out.done(), Some((4, 5)), "its own first");
        assert_eq!(out.firsts, (2, 2));

        // One the chip has no time for: none, never an old one, until it is done.
        out.anew();
        step(&mut out, true, Duration::ZERO);
        assert!(matches!(out.done(), None | Some((5, 6))));
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert_eq!(out.done(), Some((5, 6)));

        // Left alone the liquid comes to rest, and its picture is drawn no more.
        let shown = (0..400)
            .map(|_| {
                step(&mut out, true, long);
                out.shown
            })
            .collect::<Vec<_>>();
        assert!(shown[0] > 6 && shown[399] < 400, "{:?}", shown[399]);
        assert_eq!(shown[398], shown[399]);
    }

    #[test]
    fn each_map_lands_in_its_own_column_of_the_picture_as_it_is() {
        let Some((device, queue)) = device() else {
            return;
        };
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
        let picture = picture(&device);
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
