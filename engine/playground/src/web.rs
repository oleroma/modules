//! What the page calls: the lab on the browser's WebGPU, drawing onto the page's canvas.

use crate::goo::Stream;
use crate::looks::Look;
use crate::Lab;
use engine::host::rows;
use js_sys::{Promise, Uint8Array};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// The first message a callback of the graphics card gave.
type Kept = Arc<Mutex<Option<String>>>;

fn keep(into: &Kept, message: String) {
    if let Ok(mut first) = into.lock() {
        first.get_or_insert(message);
    }
}

fn kept(from: &Kept) -> Option<String> {
    from.lock().ok().and_then(|m| m.clone())
}

#[wasm_bindgen]
pub struct WebLab {
    lab: Lab,
    device: wgpu::Device,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The first error the graphics card reported.
    card: Kept,
    /// Why the browser took the graphics card away, once it has.
    lost: Kept,
    /// Whether the look's first picture is asked for, and whether it is drawn: the browser compiles
    /// its passes first.
    asked: bool,
    ready: Arc<AtomicBool>,
}

fn failed(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// Opens the lab on `canvas`; what went wrong as text when this browser can't.
#[wasm_bindgen]
pub async fn open(canvas: HtmlCanvasElement) -> Result<WebLab, JsValue> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let (w, h) = (canvas.width().max(1), canvas.height().max(1));
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(failed)?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(failed)?;
    let (device, queue) = adapter
        .request_device(&engine::gpu::clock::timed(&adapter))
        .await
        .map_err(failed)?;
    let (card, lost) = (Kept::default(), Kept::default());
    let into = card.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| keep(&into, e.to_string())));
    let into = lost.clone();
    device.set_device_lost_callback(move |why, message| {
        keep(&into, format!("{message} ({why:?})"));
    });
    let config = surface
        .get_default_config(&adapter, w, h)
        .ok_or_else(|| failed("the graphics card can't draw onto the page"))?;
    surface.configure(&device, &config);
    Ok(WebLab {
        lab: Lab::new(device.clone(), queue, config.format),
        device,
        surface,
        config,
        card,
        lost,
        asked: false,
        ready: Arc::default(),
    })
}

/// The engine's version.
#[wasm_bindgen]
pub fn engine_version() -> String {
    crate::ENGINE.trim().to_owned()
}

/// A setting's slider and the number beside it ([`rows::Slider`]).
#[wasm_bindgen]
pub struct Slider {
    min: f32,
    max: f32,
    step: f32,
    log: bool,
    last: Option<String>,
}

impl Slider {
    fn shown(&self) -> rows::Slider<'_> {
        rows::Slider {
            min: self.min,
            max: self.max,
            step: self.step,
            log: self.log,
            last: self.last.as_deref(),
        }
    }
}

#[wasm_bindgen]
impl Slider {
    #[wasm_bindgen(constructor)]
    pub fn new(min: f32, max: f32, step: f32, log: bool, last: Option<String>) -> Slider {
        Slider {
            min,
            max,
            step,
            log,
            last,
        }
    }

    pub fn stops(&self) -> i32 {
        self.shown().stops()
    }

    pub fn stop(&self, v: f32) -> i32 {
        self.shown().stop(v)
    }

    pub fn value(&self, k: i32) -> f32 {
        self.shown().value(k)
    }

    pub fn text(&self, v: f32) -> String {
        self.shown().text(v)
    }
}

#[wasm_bindgen]
impl WebLab {
    /// Starts look `k` (`Look::ALL`) afresh with its app's values.
    pub fn start(&mut self, k: usize) {
        self.lab
            .start(Look::ALL.get(k).copied().unwrap_or(Look::Swipely));
        self.asked = false;
        self.ready = Arc::default();
    }

    /// Whether the look has a picture on the screen.
    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub fn reset(&mut self) {
        self.lab.reset();
    }

    pub fn settings(&self) -> String {
        self.lab.settings()
    }

    /// `Lab::carried`.
    pub fn carried(&self, names: Vec<String>, vals: Vec<f32>) -> String {
        self.lab.carried(&names, &vals)
    }

    pub fn idle(&self) -> String {
        self.lab.idle()
    }

    pub fn set(&mut self, name: &str, v: f32) -> bool {
        self.lab.set(name, v)
    }

    /// The canvas's size in device px, and device px a CSS px.
    pub fn size(&mut self, w: u32, h: u32, dpr: f32) {
        self.config.width = w.max(1);
        self.config.height = h.max(1);
        self.surface.configure(&self.device, &self.config);
        self.lab.size(w as f32 / dpr, h as f32 / dpr, dpr);
    }

    pub fn grab(&mut self, x: f32, y: f32) -> bool {
        self.lab.grab(x, y)
    }

    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.lab.drag(dx, dy);
    }

    pub fn release(&mut self) {
        self.lab.release();
    }

    pub fn stir(&mut self, x: f32, y: f32, vx: f32, vy: f32) {
        self.lab.stir(Some(Stream { x, y, vx, vy }));
    }

    pub fn stir_end(&mut self) {
        self.lab.stir(None);
    }

    pub fn tap(&mut self, x: f32, y: f32) {
        self.lab.tap(x, y);
    }

    pub fn playing(&self) -> bool {
        self.lab.playing()
    }

    pub fn play(&mut self, on: bool) -> bool {
        self.lab.play(on)
    }

    /// The next samples of the music, one channel, `rate` a second (`Lab::hear`).
    pub fn hear(&mut self, rate: f32, samples: &[f32]) {
        self.lab.hear(rate, samples);
    }

    /// How far up the page plays its music, 0..1 (`Lab::volume`).
    pub fn volume(&mut self, volume: f32) {
        self.lab.volume(volume);
    }

    /// The liquid thrown as a tab switch throws it.
    pub fn shake(&mut self) {
        self.lab.goo.shake();
    }

    /// A character typed (`added`) or taken away at the caret, CSS px.
    pub fn typed(&mut self, x: f32, y: f32, added: bool) {
        self.lab.goo.typed((x, y), added);
    }

    /// The text in the shape: `w` × `h` device px of cover, centred on the shape.
    pub fn text(&mut self, w: u32, h: u32, cover: &[u8]) {
        self.lab.goo.set_text(w, h, cover);
    }

    /// Where the text goes (`Lab::words`); empty where there is no shape to write on.
    pub fn words(&self) -> Vec<f32> {
        self.lab.words().map_or(Vec::new(), Vec::from)
    }

    /// One of the screen's frames, `dt` seconds after the last, `hz` of them a second: steps the
    /// scene when it `moves`, its time `speed` as fast as the clock's, and draws it, when the
    /// level's frame rate has a picture due.
    pub fn frame(&mut self, dt: f32, speed: f32, hz: f32, moves: bool) -> bool {
        let Some(dt) = self.lab.due(dt, hz) else {
            return false;
        };
        if moves {
            self.lab.step(dt * speed);
        }
        use wgpu::CurrentSurfaceTexture::{Suboptimal, Success};
        let (Success(shown) | Suboptimal(shown)) = self.surface.get_current_texture() else {
            return false;
        };
        self.lab
            .draw(&shown.texture.create_view(&Default::default()));
        self.lab.present(shown);
        if !std::mem::replace(&mut self.asked, true) {
            let ready = self.ready.clone();
            self.lab
                .when_drawn(move || ready.store(true, Ordering::Release));
        }
        true
    }

    /// The scene as it is drawn, as a promise of its pixels (rgba bytes, rows top first): a browser
    /// with no screen (check.js) shows no canvas.
    pub fn picture(&mut self) -> Promise {
        let (w, h) = (self.config.width, self.config.height);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.lab.draw(&texture.create_view(&Default::default()));
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let back = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.lab.copy(&texture, &back, row);
        let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm);
        Promise::new(&mut move |resolve, reject| {
            let kept = back.clone();
            back.slice(..).map_async(wgpu::MapMode::Read, move |_| {
                let Ok(rows) = kept.slice(..).get_mapped_range() else {
                    let _ = reject.call1(&JsValue::NULL, &failed("the picture didn't come back"));
                    return;
                };
                let mut rgba: Vec<u8> = rows
                    .chunks(row as usize)
                    .flat_map(|r| &r[..(w * 4) as usize])
                    .copied()
                    .collect();
                if bgra {
                    rgba.chunks_mut(4).for_each(|p| p.swap(0, 2));
                }
                let _ = resolve.call1(&JsValue::NULL, &Uint8Array::from(&rgba[..]));
            });
        })
    }

    /// `Lab::stats`.
    pub fn stats(&mut self) -> Vec<f32> {
        self.lab.stats().to_vec()
    }

    /// What went wrong, if anything has.
    pub fn error(&self) -> Option<String> {
        self.lab.error().map(str::to_owned).or(kept(&self.card))
    }

    /// Why the browser took the graphics card away (a driver starting again, a phone saving
    /// power), if it has: the page opens the lab again.
    pub fn lost(&self) -> Option<String> {
        kept(&self.lost)
    }
}
