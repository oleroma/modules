//! `oleroma.engine.GelChip`: swipely's goo dot drawn by the engine on the graphics chip. The app
//! hands it an `android.view.Surface` (a see-through `SurfaceView` in its overlay, under its
//! icons) and, each frame, where the dot is and what presses it; the engine moves its liquid on
//! the graphics chip (`engine::gpu::liquid`, the same liquid as Goo lab's and Oryx's, through
//! `engine::host`) and draws the dot with the shared look (`engine::look::WGSL`, dot.wgsl round
//! it) straight onto the surface. The frame's times go into the buffer for the app's recorder.
//!
//! The device and the look live as long as the object; the swapchain only while Android gives a
//! surface. Main thread only.
// Off Android only the test draws: the surface's half is Android's.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::io::{free, new, obj, Io};
use engine::gpu::liquid::Liquid;
use engine::host::settings;
use engine::host::{Chip, Host, Shape, Shown};
use engine::pushes::Finger;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jbooleanArray, jfloat, jfloatArray, jint, jlong, jstring};
use jni::JNIEnv;
use std::time::Instant;

/// Out: steps this frame, the grid's cells across and down, then milliseconds: the liquid's
/// input worked out, its steps handed to the graphics chip, the wait for the surface's next
/// picture, the dot drawn and handed over; then frames drawn since attached.
pub const OUT: usize = 10;

/// The dot's look past its edge (its skin glow, its soft rim), as a share of its radius, and a
/// few px more: what the drawing is cut to.
const REACH: f32 = 0.35;
const REACH_PX: f32 = 4.0;
/// The longest gap between frames the liquid takes as one (a longer one: the liquid jumps).
const LONGEST_GAP: f32 = 0.25;
/// The first frame's length, before there's a gap to measure.
const FIRST_GAP: f32 = 1.0 / 60.0;

const SOURCE: &str = include_str!("dot.wgsl");

/// What lives on the graphics chip as long as the object: the device and the look.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: wgpu::Adapter,
    module: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    look_buf: wgpu::Buffer,
    dot_buf: wgpu::Buffer,
    linear: wgpu::Sampler,
    /// The text's cover (none yet: one empty texel).
    text: wgpu::Texture,
    /// The look's group, and the liquid's maps it was made for.
    group: Option<(u64, wgpu::BindGroup)>,
}

struct Attached {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    _window: Window,
}

/// A surface given before the device was ready ([`GelChip::prepare`] still making it): taken on
/// at the first frame after, so the app never waits for the graphics chip.
struct Waiting {
    surface: wgpu::Surface<'static>,
    px: [u32; 2],
    window: Window,
}

/// The native window under a surface, released when dropped (after the surface).
#[cfg(target_os = "android")]
pub struct Window(*mut ndk_sys::ANativeWindow);

/// Surfaces are Android's only: there is no window anywhere else.
#[cfg(not(target_os = "android"))]
pub enum Window {}

// SAFETY: a native window is reference counted, and used and released from any thread.
#[cfg(target_os = "android")]
unsafe impl Send for Window {}

impl Window {
    /// The window under an `android.view.Surface`.
    #[cfg(target_os = "android")]
    pub fn of(env: &JNIEnv, surface: &JObject) -> Result<Window, String> {
        // SAFETY: a live env and a live android.view.Surface for the call.
        let w = unsafe {
            ndk_sys::ANativeWindow_fromSurface(env.get_raw().cast(), surface.as_raw().cast())
        };
        if w.is_null() {
            return Err("no native window for the surface".into());
        }
        Ok(Window(w))
    }

    #[cfg(not(target_os = "android"))]
    pub fn of(_env: &JNIEnv, _surface: &JObject) -> Result<Window, String> {
        Err("surfaces are Android's only".into())
    }
}

/// A surface to draw on `window`, which must outlive it.
#[cfg(target_os = "android")]
pub fn surface_on(
    instance: &wgpu::Instance,
    window: &Window,
) -> Result<wgpu::Surface<'static>, String> {
    use wgpu::rwh::{
        AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    let ptr = std::ptr::NonNull::new(window.0.cast()).ok_or("no native window")?;
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
        raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(ptr)),
    };
    // SAFETY: the caller keeps `window` with the surface and releases it after it.
    unsafe { instance.create_surface_unsafe(target) }.map_err(|e| format!("surface: {e}"))
}

#[cfg(not(target_os = "android"))]
pub fn surface_on(
    _instance: &wgpu::Instance,
    window: &Window,
) -> Result<wgpu::Surface<'static>, String> {
    match *window {}
}

/// `surface`, `px` big, made ready to draw on: see-through, plain 8 bits a channel, a picture for each
/// of the screen's.
pub fn configured(
    surface: &wgpu::Surface<'static>,
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    px: [u32; 2],
) -> Result<wgpu::SurfaceConfiguration, String> {
    let caps = surface.get_capabilities(adapter);
    let plain = |f: &wgpu::TextureFormat| {
        matches!(
            f,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
        )
    };
    let formats = || caps.formats.iter().copied();
    let format = formats()
        .find(plain)
        .or_else(|| formats().find(|f| !f.is_srgb()))
        .ok_or("no plain 8-bit surface format")?;
    // See-through: the window's own blending (Android's swapchains offer Inherit), else
    // premultiplied.
    let alpha = [
        wgpu::CompositeAlphaMode::Inherit,
        wgpu::CompositeAlphaMode::PreMultiplied,
    ]
    .into_iter()
    .find(|m| caps.alpha_modes.contains(m))
    .unwrap_or(caps.alpha_modes[0]);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: px[0].max(1),
        height: px[1].max(1),
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode: alpha,
        view_formats: Vec::new(),
    };
    surface.configure(device, &config);
    Ok(config)
}

#[cfg(target_os = "android")]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: from `ANativeWindow_fromSurface`, released once.
        unsafe { ndk_sys::ANativeWindow_release(self.0) };
    }
}

pub struct GelChip {
    host: Host,
    io: Io<0, OUT>,
    names: Vec<&'static str>,
    uniforms: Vec<f32>,
    instance: wgpu::Instance,
    /// The device being made on another thread ([`GelChip::prepare`]), taken on first need.
    coming: Option<std::sync::mpsc::Receiver<Result<(Card, Chip), String>>>,
    /// A surface waiting for that device.
    waiting: Option<Waiting>,
    card: Option<Card>,
    attached: Option<Attached>,
    /// The last frame's time (ns), the dot's middle (CSS px) and the finger, if any.
    last: Option<i64>,
    dot: Option<(f32, f32)>,
    finger: Option<(f32, f32)>,
    /// A dot is on the surface (a frame with none clears it once).
    shown: bool,
    frames: u32,
    /// When the last frame's input was worked out and its steps handed over.
    times: (Instant, Instant),
    /// How long the last frame waited for the surface's next picture, ms.
    waited: f32,
    /// What went wrong last, for the app's status.
    error: String,
}

/// The graphics driver as the app's surfaces need it.
fn vulkan() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    wgpu::Instance::new(desc)
}

impl GelChip {
    fn new(app: &str) -> GelChip {
        let mut host = Host::default();
        if let Some(v) = engine::host::profile::values(app) {
            if v.len() == host.vals.len() {
                host.vals = v;
            }
        }
        host.gpu = true;
        GelChip {
            host,
            io: Io::default(),
            names: engine::look::wgsl_uniforms(),
            uniforms: Vec::new(),
            instance: vulkan(),
            coming: None,
            waiting: None,
            card: None,
            attached: None,
            last: None,
            dot: None,
            finger: None,
            shown: false,
            frames: 0,
            waited: 0.0,
            times: (Instant::now(), Instant::now()),
            error: String::new(),
        }
    }

    /// The device, the look and the liquid made ready on a thread of their own, so no swipe
    /// waits for them: a phone's graphics chip takes seconds to compile the liquid's passes
    /// (Swipely 2026-12-15, the app frozen 2 s on its first swipe). Once is enough.
    fn prepare(&mut self) {
        if self.card.is_some() || self.coming.is_some() {
            return;
        }
        let (instance, floats) = (self.instance.clone(), self.names.len() * 4);
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("gel-chip".into())
            .spawn(move || {
                let _ = tx.send(Card::ready(&instance, floats));
            });
        if spawned.is_ok() {
            self.coming = Some(rx);
        }
    }

    /// All of it made anew but what the app gave: its settings and its surface, drawn on again once
    /// the new device is ready.
    fn restart(&mut self) {
        let window = self.let_go();
        let had = self.card.take().is_some() || self.coming.take().is_some();
        self.host.restart();
        self.instance = vulkan();
        (self.last, self.dot, self.finger) = (None, None, None);
        self.shown = false;
        self.error.clear();
        if had {
            self.prepare();
        }
        if let Some((window, px)) = window {
            if let Err(e) = self.draw_on(window, px) {
                self.error = e;
            }
        }
    }

    /// Whether the device being made is still on its way (and not taken yet).
    fn still_coming(&mut self) -> bool {
        let Some(rx) = &self.coming else {
            return false;
        };
        match rx.try_recv() {
            Ok(made) => {
                self.coming = None;
                match made {
                    Ok((card, chip)) => self.take(card, chip),
                    Err(e) => self.error = e,
                }
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.coming = None;
                false
            }
        }
    }

    /// A waiting surface taken on once the device is ready.
    fn settle(&mut self) {
        if self.waiting.is_none() || self.still_coming() {
            return;
        }
        let Some(w) = self.waiting.take() else {
            return;
        };
        match self.attach(&w.surface, w.px) {
            Ok(config) => {
                self.attached = Some(Attached {
                    surface: w.surface,
                    config,
                    _window: w.window,
                });
            }
            Err(e) => self.error = e,
        }
    }

    /// The device, on first need, for an adapter that can draw on `surface` (the one being
    /// made by [`GelChip::prepare`], waited for, when there is one).
    fn card(&mut self, surface: &wgpu::Surface<'_>) -> Result<&mut Card, String> {
        if let Some(rx) = self.coming.take() {
            match rx.recv() {
                Ok(Ok((card, chip))) => self.take(card, chip),
                Ok(Err(e)) => self.error = e,
                Err(_) => {}
            }
        }
        if self.card.is_none() {
            let adapter =
                pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(surface),
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                }))
                .map_err(|e| format!("adapter: {e}"))?;
            let (device, queue) =
                pollster::block_on(adapter.request_device(&engine::gpu::clock::timed(&adapter)))
                    .map_err(|e| format!("device: {e}"))?;
            self.host.use_device(&device);
            self.card = Some(Card::new(device, queue, adapter, self.names.len() * 4));
        }
        Ok(self.card.as_mut().unwrap())
    }

    /// The device and the look made ready, and the liquid on it, which the host runs from now on.
    fn take(&mut self, card: Card, chip: Chip) {
        self.host.attach_chip(chip);
        self.card = Some(card);
    }

    fn attach(
        &mut self,
        surface: &wgpu::Surface<'static>,
        px: [u32; 2],
    ) -> Result<wgpu::SurfaceConfiguration, String> {
        let card = self.card(surface)?;
        let config = configured(surface, &card.adapter, &card.device, px)?;
        card.pipeline_for(config.format);
        Ok(config)
    }

    /// The dot's picture onto the surface (`dot` false: a clear one), drawn only inside `cut`
    /// (device px: x, y, width, height). False when the surface gave no picture.
    fn draw(&mut self, dot: bool, cut: [f32; 4]) -> bool {
        self.waited = 0.0;
        let (Some(a), Some(card)) = (&self.attached, &mut self.card) else {
            return false;
        };
        let asked = Instant::now();
        let frame = match a.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                a.surface.configure(&card.device, &a.config);
                return false;
            }
            _ => return false,
        };
        self.waited = asked.elapsed().as_secs_f32() * 1000.0;
        let view = frame.texture.create_view(&Default::default());
        let size = [a.config.width, a.config.height];
        let d = self.names.len() * 4;
        let liquid = self.host.chip().map(|c| c.liquid());
        card.render(
            &view,
            size,
            dot.then(|| self.uniforms.split_at(d)),
            liquid,
            cut,
        );
        card.queue.present(frame);
        self.frames += 1;
        true
    }

    /// Where the dot's picture can reach on the surface, device px (x, y, width, height).
    fn cut(&self, x: f32, y: f32, r: f32, density: f32) -> [f32; 4] {
        let reach = (r * (1.0 + REACH) + REACH_PX) * density;
        [
            x * density - reach,
            y * density - reach,
            2.0 * reach,
            2.0 * reach,
        ]
    }

    /// The liquid moved on by `dt` s with the dot at (`x`, `y`), `r` round, pressed at `f` when
    /// `pressed`, and the look's uniforms made for it: the steps taken.
    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        dt: f32,
        x: f32,
        y: f32,
        r: f32,
        f: (f32, f32),
        pressed: bool,
        density: f32,
    ) -> usize {
        let (fx, fy) = f;
        self.host.dpr = density;
        // The dot moving on the screen: its liquid feels it, carried and sloshing.
        if let Some((px, py)) = self.dot.replace((x, y)) {
            self.host.moved(x - px, y - py);
        }
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: r,
            hy: r,
            rc: r,
        };
        let finger = if pressed {
            let (vx, vy) = match self.finger {
                Some((px, py)) if dt > 0.0 => ((fx - px) / dt, (fy - py) / dt),
                _ => (0.0, 0.0),
            };
            self.finger = Some((fx, fy));
            Some((
                Finger {
                    x: fx - x,
                    y: fy - y,
                    vx,
                    vy,
                },
                (0.0, 0.0),
            ))
        } else {
            self.finger = None;
            None
        };
        let n = self.host.due(dt);
        for _ in 0..n {
            let step = self.host.step_len();
            self.host.step(step, &shape, finger);
        }
        let t1 = Instant::now();
        if let Some(card) = &self.card {
            self.host.run_chip(&card.queue);
        }
        if let Some(e) = self.host.chip().and_then(|c| c.error()) {
            e.clone_into(&mut self.error);
        }
        let t2 = Instant::now();
        self.times = (t1, t2);
        let at = Shown {
            x,
            y,
            pointer: pressed.then_some((fx, fy)),
        };
        self.host
            .uniforms(&self.names, &shape, &at, &mut self.uniforms);
        n
    }

    /// One frame: the dot at (`x`, `y`) on the surface, `r` round, CSS px, pressed at (`fx`, `fy`)
    /// when `pressed`; `r` 0: no dot (the surface cleared once). True while the liquid still moves.
    #[allow(clippy::too_many_arguments)]
    fn frame(
        &mut self,
        now: i64,
        x: f32,
        y: f32,
        r: f32,
        fx: f32,
        fy: f32,
        pressed: bool,
        density: f32,
    ) -> bool {
        self.settle();
        let t0 = Instant::now();
        let dt = self.last.map_or(FIRST_GAP, |l| {
            ((now - l) as f32 * 1e-9).clamp(0.0, LONGEST_GAP)
        });
        self.last = Some(now);
        if r <= 0.0 {
            self.dot = None;
            self.finger = None;
            if self.shown {
                self.shown = !self.draw(false, [0.0; 4]);
            }
            return false;
        }
        let n = self.advance(dt, x, y, r, (fx, fy), pressed, density);
        let (t1, t2) = self.times;
        let cut = self.cut(x, y, r, density);
        let wait = Instant::now();
        let drew = self.draw(true, cut);
        self.shown = drew || self.shown;
        let t3 = Instant::now();
        let grid = self.host.chip().map_or([0.0; 4], |c| c.liquid().grid());
        let waited = self.waited;
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f32() * 1000.0;
        if let Some(o) = self.io.out() {
            o.copy_from_slice(&[
                n as f32,
                grid[2],
                grid[3],
                ms(t0, t1),
                ms(t1, t2),
                waited,
                ms(wait, t3) - waited,
                self.frames as f32,
                self.host.fps() as f32,
                if self.host.braked() { 1.0 } else { 0.0 },
            ]);
        }
        true
    }
}

/// Floats as the bytes a buffer takes.
fn bytemuck_f32(v: &[f32]) -> &[u8] {
    // SAFETY: f32 has no padding and any byte pattern of it is a valid u8 slice.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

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
    /// A device on the first Vulkan adapter, with the look's pipeline for the plain 8-bit
    /// format and the liquid's passes compiled (by one small step), ready to draw.
    fn ready(instance: &wgpu::Instance, look_floats: usize) -> Result<(Card, Chip), String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("adapter: {e}"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&engine::gpu::clock::timed(&adapter)))
                .map_err(|e| format!("device: {e}"))?;
        let mut card = Card::new(device, queue, adapter, look_floats);
        card.pipeline_for(wgpu::TextureFormat::Rgba8Unorm);
        let mut chip = Chip::new(&card.device);
        chip.warm(&card.queue)?;
        Ok((card, chip))
    }

    fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        adapter: wgpu::Adapter,
        look_floats: usize,
    ) -> Card {
        let code = engine::look::splice(SOURCE, engine::look::WGSL);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("goo dot"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("goo dot"),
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
        let buffer = |floats: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (floats.max(4) * 4) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let text = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("text"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Card {
            look_buf: buffer(look_floats),
            // host.wgsl's `Dot`: eight vec4s.
            dot_buf: buffer(32),
            module,
            layout,
            pipeline: None,
            linear,
            text,
            group: None,
            device,
            queue,
            adapter,
        }
    }

    /// The look's pipeline for a surface of `format`.
    fn pipeline_for(&mut self, format: wgpu::TextureFormat) {
        if self.pipeline.as_ref().is_some_and(|(f, _)| *f == format) {
            return;
        }
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&self.layout)],
                immediate_size: 0,
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("goo dot"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &self.module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        self.pipeline = Some((format, pipeline));
    }

    /// The dot (`uniforms`: the look's and the dot's own; None: nothing, a clear picture) onto
    /// `view`, `size` px, drawn only inside `cut` (device px: x, y, width, height).
    fn render(
        &mut self,
        view: &wgpu::TextureView,
        size: [u32; 2],
        uniforms: Option<(&[f32], &[f32])>,
        liquid: Option<&Liquid>,
        cut: [f32; 4],
    ) {
        let group = uniforms.and(liquid).and_then(|l| self.group(l));
        if let (Some((look, dot)), Some(_)) = (uniforms, &group) {
            self.queue
                .write_buffer(&self.look_buf, 0, bytemuck_f32(look));
            self.queue.write_buffer(&self.dot_buf, 0, bytemuck_f32(dot));
        }
        let [w, h] = size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("goo dot"),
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
            let x0 = cut[0].floor().clamp(0.0, w as f32) as u32;
            let y0 = cut[1].floor().clamp(0.0, h as f32) as u32;
            let x1 = (cut[0] + cut[2]).ceil().clamp(0.0, w as f32) as u32;
            let y1 = (cut[1] + cut[3]).ceil().clamp(0.0, h as f32) as u32;
            if let (Some(group), Some((_, pipeline))) = (&group, &self.pipeline) {
                if x1 > x0 && y1 > y0 {
                    pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, group, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The look's group on the liquid's maps (made again when the liquid made new ones); None
    /// before its first step.
    fn group(&mut self, liquid: &Liquid) -> Option<wgpu::BindGroup> {
        let made = liquid.made();
        if self.group.as_ref().is_none_or(|(m, _)| *m != made) {
            let maps = liquid.maps()?;
            let views: Vec<wgpu::TextureView> = maps
                .iter()
                .map(|t| t.create_view(&Default::default()))
                .collect();
            let text = self.text.create_view(&Default::default());
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("goo dot"),
                layout: &self.layout,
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
                        resource: wgpu::BindingResource::TextureView(&text),
                    },
                ],
            });
            self.group = Some((made, group));
        }
        self.group.as_ref().map(|(_, g)| g.clone())
    }
}

// ---- JNI ----

pub fn string(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// A chip for the app named `app` (its goo profile: "swipely").
pub extern "system" fn chip_new(mut env: JNIEnv, _c: JClass, app: JString) -> jlong {
    let app = env.get_string(&app).map(String::from).unwrap_or_default();
    new(GelChip::new(&app))
}

pub extern "system" fn chip_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelChip>(h);
}

pub extern "system" fn chip_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    obj::<GelChip>(h).is_some_and(|t| t.io.bind(&env, &buf)) as jboolean
}

/// Draws onto `surface`, `w` × `h` px, from now on: "" when it can, else why not.
pub extern "system" fn chip_attach(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    surface: JObject,
    w: jint,
    ht: jint,
) -> jstring {
    let Some(t) = obj::<GelChip>(h) else {
        return string(&env, "no chip");
    };
    t.attached = None;
    let px = [w.max(1) as u32, ht.max(1) as u32];
    let r = Window::of(&env, &surface).and_then(|w| t.draw_on(w, px));
    if let Err(e) = &r {
        t.error = e.clone();
    }
    string(&env, r.err().as_deref().unwrap_or(""))
}

impl GelChip {
    /// Draws onto `window`, `px` big, from now on, or as soon as the device being made is ready.
    fn draw_on(&mut self, window: Window, px: [u32; 2]) -> Result<(), String> {
        let surface = surface_on(&self.instance, &window)?;
        self.waiting = None;
        if self.still_coming() {
            self.waiting = Some(Waiting {
                surface,
                px,
                window,
            });
            return Ok(());
        }
        let config = self.attach(&surface, px)?;
        self.attached = Some(Attached {
            surface,
            config,
            _window: window,
        });
        Ok(())
    }

    /// The window it draws on or waits to, and its size, the engine's surface on it gone.
    fn let_go(&mut self) -> Option<(Window, [u32; 2])> {
        if let Some(a) = self.attached.take() {
            return Some((a._window, [a.config.width, a.config.height]));
        }
        self.waiting.take().map(|w| (w.window, w.px))
    }
}

/// The surface is going away: stop drawing on it (the device and the liquid stay).
pub extern "system" fn chip_detach(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = obj::<GelChip>(h) {
        t.attached = None;
        t.waiting = None;
        t.shown = false;
    }
}

pub fn chip_restart(h: jlong) {
    if let Some(t) = obj::<GelChip>(h) {
        t.restart();
    }
}

/// Sets a setting by its engine name (Goo lab's); false when there's none.
pub extern "system" fn chip_set(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    name: JString,
    v: jfloat,
) -> jboolean {
    let name = env.get_string(&name).map(String::from).unwrap_or_default();
    obj::<GelChip>(h).is_some_and(|t| t.host.set(&name, v)) as jboolean
}

/// The graphics chip made ready on a thread of its own (`GelChip::prepare`): the app calls it
/// as it starts, long before the first swipe.
pub extern "system" fn chip_prepare(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = obj::<GelChip>(h) {
        t.prepare();
    }
}

/// Every setting as Goo lab lists them (`engine::host::settings::json_with`), each one's default
/// app `app`'s own (its profile): what the app's settings page shows.
pub extern "system" fn chip_settings(mut env: JNIEnv, _c: JClass, app: JString) -> jstring {
    let app = env.get_string(&app).map(String::from).unwrap_or_default();
    let idle = engine::host::profile::idle(&app);
    string(&env, &settings::json_for(&app_values(&app), idle))
}

/// The settings app `app` saved with any engine, `vals` by their `names`, as this one has them
/// (`engine::host::saved::restore`), as JSON: `vals` (one a setting), `became` (what older ones are
/// now, by name) and `gone` (those older ones' names). Null without such an app.
pub extern "system" fn chip_restore(
    mut env: JNIEnv,
    _c: JClass,
    app: JString,
    names: JObjectArray,
    vals: JFloatArray,
) -> jstring {
    let app = env.get_string(&app).map(String::from).unwrap_or_default();
    let restored =
        keyed(&mut env, &names, &vals).and_then(|saved| engine::host::saved::restore(&app, &saved));
    restored.map_or(std::ptr::null_mut(), |r| string(&env, &r.json()))
}

/// App `app`'s own value of every setting: its profile, else the engine's defaults.
fn app_values(app: &str) -> Vec<f32> {
    let made: Vec<f32> = settings::SETTINGS.iter().map(|s| s.default).collect();
    engine::host::profile::values(app)
        .filter(|v| v.len() == made.len())
        .unwrap_or(made)
}

/// App `app`'s value of every setting made from its own settings: its profile, each of `keys`
/// (the app's own setting names, as its [`engine::host::profile::keys`] table has them) read
/// from the app's value of it in `vals` (`profile::from_app`). So an app's liquid on the
/// graphics chip runs as its own settings say (Swipely's Viscosity step, Flow index,
/// Compressibility), not as Goo lab lays them out. Null when the counts differ.
pub extern "system" fn chip_app_values(
    mut env: JNIEnv,
    _c: JClass,
    app: JString,
    keys: JObjectArray,
    vals: JFloatArray,
) -> jfloatArray {
    let app = env.get_string(&app).map(String::from).unwrap_or_default();
    let Some(keyed) = keyed(&mut env, &keys, &vals) else {
        return std::ptr::null_mut();
    };
    let out = with_app(&app, &keyed);
    env.new_float_array(out.len() as i32)
        .and_then(|a| env.set_float_array_region(&a, 0, &out).map(|()| a))
        .map_or(std::ptr::null_mut(), |a| a.into_raw())
}

/// Each of `keys` with its number in `vals`; `None` when the counts differ.
fn keyed(env: &mut JNIEnv, keys: &JObjectArray, vals: &JFloatArray) -> Option<Vec<(String, f32)>> {
    let n = env.get_array_length(keys).ok()?;
    let mut v = vec![0.0; n as usize];
    if env.get_array_length(vals).ok()? != n {
        return None;
    }
    env.get_float_array_region(vals, 0, &mut v).ok()?;
    let mut keyed = Vec::with_capacity(v.len());
    for (k, x) in v.into_iter().enumerate() {
        let key = JString::from(env.get_object_array_element(keys, k as i32).ok()?);
        let name = env.get_string(&key).map(String::from).unwrap_or_default();
        keyed.push((name, x));
    }
    Some(keyed)
}

/// [`app_values`] with each of the app's own settings `keyed` (name, value in its units) read in.
fn with_app(app: &str, keyed: &[(String, f32)]) -> Vec<f32> {
    let mut out = app_values(app);
    for (key, v) in keyed {
        if let Some((i, x)) = engine::host::profile::from_app(app, key, *v) {
            if i < out.len() {
                out[i] = x;
            }
        }
    }
    out
}

/// A float array's numbers, when it holds one for every setting.
fn values_of(env: &JNIEnv, vals: &JFloatArray) -> Option<Vec<f32>> {
    let n = env.get_array_length(vals).ok()? as usize;
    if n != settings::SETTINGS.len() {
        return None;
    }
    let mut out = vec![0.0; n];
    env.get_float_array_region(vals, 0, &mut out).ok()?;
    Some(out)
}

/// Whether each setting does anything with the settings `vals` (`settings::shown`): the page
/// hides the rest. Null when `vals` isn't one number a setting.
pub extern "system" fn chip_shown(env: JNIEnv, _c: JClass, vals: JFloatArray) -> jbooleanArray {
    let Some(v) = values_of(&env, &vals) else {
        return std::ptr::null_mut();
    };
    let shown: Vec<u8> = (0..v.len()).map(|i| settings::shown(i, &v) as u8).collect();
    env.new_boolean_array(shown.len() as i32)
        .and_then(|a| env.set_boolean_array_region(&a, 0, &shown).map(|()| a))
        .map_or(std::ptr::null_mut(), |a| a.into_raw())
}

/// Every setting at once, as the app's page saved them (`Host::set_vals`: a bucket taken away
/// leaves the water as Goo lab's Remove does). False when `vals` isn't one number a setting.
pub extern "system" fn chip_values(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    vals: JFloatArray,
) -> jboolean {
    let Some(v) = values_of(&env, &vals) else {
        return 0;
    };
    obj::<GelChip>(h).is_some_and(|t| {
        t.host.set_vals(&v);
        true
    }) as jboolean
}

/// The device, the grid and what went wrong last, for the app's status.
pub extern "system" fn chip_status(env: JNIEnv, _c: JClass, h: jlong) -> jstring {
    let Some(t) = obj::<GelChip>(h) else {
        return string(&env, "");
    };
    let none = if t.coming.is_some() {
        "the graphics chip still being made ready"
    } else {
        "no device yet"
    };
    let card = t.card.as_ref().map_or(none.to_owned(), |c| {
        let i = c.adapter.get_info();
        let fmt = t.attached.as_ref().map_or("not attached".to_owned(), |a| {
            format!("{:?} {:?}", a.config.format, a.config.alpha_mode)
        });
        let liquid = t
            .host
            .chip()
            .map_or("no liquid yet".to_owned(), |c| c.liquid().status());
        format!("{} on {:?}, {} · {}", i.name, i.backend, fmt, liquid)
    });
    let s = if t.error.is_empty() {
        card
    } else {
        format!("{card} · {}", t.error)
    };
    string(&env, &s)
}

/// One frame (see `GelChip::frame`). 1 while a dot is drawn, else 0.
#[allow(clippy::too_many_arguments)]
pub fn chip_frame(
    h: jlong,
    now: jlong,
    x: jfloat,
    y: jfloat,
    r: jfloat,
    fx: jfloat,
    fy: jfloat,
    pressed: jboolean,
    density: jfloat,
) -> jint {
    obj::<GelChip>(h).map_or(0, |t| {
        t.frame(now, x, y, r, fx, fy, pressed != 0, density) as jint
    })
}

/// A pour of `argb` at (`x`, `y`) from the dot's middle, CSS px.
pub fn chip_pour(h: jlong, x: jfloat, y: jfloat, r: jfloat, argb: jint) {
    if let Some(t) = obj::<GelChip>(h) {
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: r,
            hy: r,
            rc: r,
        };
        t.host.pour(&shape, (x, y), argb);
    }
}

/// The system's power mode (`mode`: 0 battery saver, 1 normal, 2 performance, 3 the app's own
/// frame cap `cap`) and the screen's rate, Hz: what the frame rate aims at ([`Host::set_power`]).
pub fn chip_power(h: jlong, mode: jint, cap: jint, hz: jint) {
    if let Some(t) = obj::<GelChip>(h) {
        t.host.set_power(engine::governor::Mode::of(mode, cap), hz);
    }
}

/// A frame ended: the app's work took `work` ms and came `interval` ms after the last
/// ([`Host::frame_time`]). The frame rate to draw at now.
pub fn chip_pace(h: jlong, work: jfloat, interval: jfloat) -> jint {
    obj::<GelChip>(h).map_or(60, |t| {
        t.host.frame_time(work, interval);
        t.host.fps()
    })
}

/// What the settings `vals` come to in a dot `dp` round, where that isn't the number set
/// (`Host::note`, for a dot): JSON, a setting's name and its note. `mode` as [`chip_budget`]'s.
pub extern "system" fn chip_notes(
    env: JNIEnv,
    _c: JClass,
    vals: JFloatArray,
    mode: jint,
    dp: jfloat,
) -> jstring {
    let notes = values_of(&env, &vals).map_or(Vec::new(), |v| dot_notes(&v, mode, dp));
    let notes: Vec<String> = notes
        .iter()
        .map(|(s, note)| format!("\"{}\":\"{note}\"", settings::SETTINGS[*s as usize].name))
        .collect();
    string(&env, &format!("{{{}}}", notes.join(",")))
}

fn dot_notes(v: &[f32], mode: i32, dp: f32) -> Vec<(settings::S, String)> {
    use engine::fluid::FluidCore;
    use engine::host::perf;
    let level = perf::Level::of(v, engine::governor::Mode::of(mode, 60));
    let b = perf::budget(v, level);
    let cells = crate::fluid::dot_grid(&mut (0, 0), b.dot_cells(perf::DOT_R), dp, true);
    let cell = 2.0 * FluidCore::MIN_R * dp / cells as f32;
    let mut notes = Vec::new();
    // Whole cells across make them a few hundredths bigger or smaller.
    if cell > b.detail * 1.05 {
        let why = format!(
            "{cell:.2} px now: at most {} cells across",
            FluidCore::MAX_N
        );
        notes.push((level.cell_size(), why));
    }
    let px = |s: settings::S| (s, format!("{:.1} px", v[s as usize] * cell));
    notes.extend(settings::IN_CELLS.map(px));
    if b.sparkles != 1.0 {
        let n = v[settings::S::SPARKLE_COUNT as usize] * b.sparkles;
        notes.push((settings::S::SPARKLE_COUNT, format!("{n:.0} at this level")));
    }
    notes
}

/// What the performance level spends, from the settings `vals` alone (no host, nothing
/// allocated): the level Power picks, or with Follow system the one the system's power mode
/// `mode` (`GelChip.BATTERY`..) means. `out` (8 floats, or 9): the level as `frame::quality` numbers
/// it, frame cap, liquid steps a second, sparkles share, the liquid's cells across a dot at the
/// level's cell size, rim lobes, liquid rim (1/0), idle frame rate, whether the
/// governor may brake (1/0). False if the count is wrong.
pub extern "system" fn chip_budget(
    mut env: JNIEnv,
    _c: JClass,
    vals: JFloatArray,
    mode: jint,
    out: JFloatArray,
) -> jboolean {
    // SAFETY: `vals` is a live float[] for this call; nothing else touches it meanwhile.
    let Ok(v) = (unsafe { env.get_array_elements(&vals, jni::objects::ReleaseMode::NoCopyBack) })
    else {
        return 0;
    };
    if v.len() != settings::SETTINGS.len() {
        return 0;
    }
    let level = engine::host::perf::Level::of(&v, engine::governor::Mode::of(mode, 60));
    let b = engine::host::perf::budget(&v, level);
    let cells = b.dot_cells(engine::host::perf::DOT_R);
    let brake = v[settings::S::BRAKE as usize];
    drop(v);
    let q = b.quality(cells);
    let o = [
        level.quality_mode() as f32,
        q.fps_cap as f32,
        q.liquid_hz as f32,
        q.sparkles,
        q.liquid_cells as f32,
        q.rim_lobes as f32,
        q.liquid_rim as i32 as f32,
        q.idle_fps as f32,
        (brake > 0.5) as i32 as f32,
    ];
    let n = env.get_array_length(&out).unwrap_or(0).clamp(8, 9) as usize;
    env.set_float_array_region(&out, 0, &o[..n]).is_ok() as jboolean
}

/// A picture's pixels, RGBA, `64 * n` px wide, for tests.
#[cfg(test)]
pub fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (target.width(), target.height());
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (w * h * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([e.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy");
    let out = buf.slice(..).get_mapped_range().expect("mapped").to_vec();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dots_settings_say_what_they_come_to() {
        let mut v = app_values("swipely");
        v[settings::S::POWER as usize] = 2.0;
        v[settings::S::FINGER_WIDTH as usize] = 10.0;
        v[settings::S::SNAP_SWIRL as usize] = 5.0;
        v[settings::S::BALANCED_SPARKLES as usize] = 0.5;
        let note = |v: &[f32], s: settings::S| {
            let all = dot_notes(v, 1, 14.0);
            all.into_iter()
                .find(|n| n.0 as usize == s as usize)
                .map(|n| n.1)
        };
        let cell = settings::S::DETAIL;
        assert_eq!(note(&v, cell), None, "its cells are as big as set");
        assert_eq!(note(&v, settings::S::FINGER_WIDTH).unwrap(), "18.2 px");
        assert_eq!(note(&v, settings::S::SNAP_SWIRL).unwrap(), "9.1 px");
        assert!(note(&v, settings::S::SPARKLE_COUNT).is_some());
        // So fine that the dot's biggest grid can't hold it.
        v[cell as usize] = 0.5;
        assert_eq!(
            note(&v, cell).unwrap(),
            "0.59 px now: at most 124 cells across"
        );
    }

    #[test]
    fn an_apps_own_viscosity_flow_and_compressibility_set_its_liquid() {
        // Swipely 2026-12-15: its liquid on the chip runs as its own Goo settings say, not as
        // Goo lab lays them out.
        let profile = app_values("swipely");
        let at = |name: &str| {
            settings::SETTINGS
                .iter()
                .position(|s| s.name == name)
                .unwrap()
        };
        let own = with_app(
            "swipely",
            &[
                ("goo_viscosity_step".into(), 80.0),
                ("goo_flow_index".into(), 150.0),
                ("goo_compress_pct".into(), 100.0),
            ],
        );
        assert!(
            own[at("nu")] > profile[at("nu")],
            "a thicker step, a thicker liquid"
        );
        assert!((own[at("flow")] - 1.5).abs() < 1e-4);
        assert!(
            own[at("wave")] < profile[at("wave")],
            "softer, slower waves"
        );
        assert_eq!(
            own[at("depth")],
            profile[at("depth")],
            "the rest the profile's"
        );
    }

    /// A device to draw on (Vulkan: on Linux without a graphics card, Mesa's lavapipe); None
    /// where there's none, and the test says so.
    fn card(t: &mut GelChip) -> bool {
        let Ok(adapter) = pollster::block_on(t.instance.request_adapter(&Default::default()))
        else {
            eprintln!("no Vulkan device here: the dot isn't drawn");
            return false;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
        t.host.use_device(&device);
        let mut card = Card::new(device, queue, adapter, t.names.len() * 4);
        card.pipeline_for(wgpu::TextureFormat::Rgba8Unorm);
        t.card = Some(card);
        true
    }

    #[test]
    fn the_chip_is_made_ready_on_its_own_thread_with_the_liquid_compiled() {
        let mut t = GelChip::new("swipely");
        if pollster::block_on(t.instance.request_adapter(&Default::default())).is_err() {
            eprintln!("no Vulkan device here: nothing to make ready");
            return;
        }
        t.prepare();
        let card = t.coming.take().expect("being made").recv().expect("made");
        let (card, chip) = card.expect("a device");
        assert_eq!(
            chip.liquid().compiled(),
            1,
            "the liquid's passes compiled before any swipe"
        );
        assert!(card.pipeline.is_some(), "and the look's");
    }

    #[test]
    fn the_dot_is_drawn_round_its_middle_and_nothing_past_it() {
        let mut t = GelChip::new("swipely");
        if !card(&mut t) {
            return;
        }
        let (w, h, density) = (256u32, 256u32, 2.0f32);
        let (x, y, r) = (60.0, 60.0, 30.0);
        let target = t
            .card
            .as_ref()
            .unwrap()
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
        let view = target.create_view(&Default::default());
        // A finger stirring it for half a second.
        for k in 0..30 {
            let a = k as f32 * 0.4;
            let n = t.advance(
                1.0 / 60.0,
                x,
                y,
                r,
                (x + 15.0 * a.cos(), y + 15.0 * a.sin()),
                true,
                density,
            );
            assert!(n >= 1, "a frame of a 60th of a second steps the liquid");
        }
        assert!(t.error.is_empty(), "the liquid: {}", t.error);
        let d = t.names.len() * 4;
        let cut = t.cut(x, y, r, density);
        let (look, dot) = t.uniforms.split_at(d);
        let card = t.card.as_mut().unwrap();
        let liquid = t.host.chip().map(|c| c.liquid());
        card.render(&view, [w, h], Some((look, dot)), liquid, cut);
        let px = pixels(&card.device, &card.queue, &target);
        if let Ok(dir) = std::env::var("CHIP_DOT_PPM") {
            let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
            px.chunks(4).for_each(|p| ppm.extend_from_slice(&p[..3]));
            std::fs::write(format!("{dir}/dot.ppm"), ppm).unwrap();
            let mut a = format!("P5 {w} {h} 255\n").into_bytes();
            px.chunks(4).for_each(|p| a.push(p[3]));
            std::fs::write(format!("{dir}/dot-alpha.pgm"), a).unwrap();
        }
        let alpha = |x: f32, y: f32| {
            px[(((y * density) as u32 * w + (x * density) as u32) * 4 + 3) as usize]
        };
        // The finger circling the middle pushed the water out from under it: clear there, the
        // dyed water heaped round it.
        assert!(
            alpha(x + 0.8 * r, y) > 100,
            "dyed water inside its edge: {}",
            alpha(x + 0.8 * r, y)
        );
        assert!(
            alpha(x, y) < alpha(x + 0.8 * r, y),
            "thinner under the finger"
        );
        assert_eq!(alpha(x + 2.0 * r, y + 2.0 * r), 0, "nothing far past it");
        // Premultiplied: no channel above its alpha.
        assert!(px
            .chunks(4)
            .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
    }
}
