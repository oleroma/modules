//! Goo lab in a web page (WebAssembly and WebGPU): the engine's liquid and gas, live on the
//! graphics card as the apps run them, every setting of the engine on a slider, starting from each
//! app's look. [`Lab`] is the lab on any device; `web` is what the page (web/index.html) calls.

pub mod gas;
pub mod goo;
pub mod looks;
mod paint;
#[cfg(target_arch = "wasm32")]
mod web;

use engine::governor::Mode;
use engine::host::gas::Gases;
use engine::host::settings::{self, Setting, S, SETTINGS};
use engine::work::{self, Count, Work};
use gas::GasScene;
use goo::{Goo, Stream};
use looks::Look;
use paint::Paint;

/// The engine this lab runs.
pub const ENGINE: &str = include_str!("../../VERSION");

pub struct Lab {
    device: wgpu::Device,
    queue: wgpu::Queue,
    look: Look,
    pub goo: Goo,
    pub gas: GasScene,
    gases: Gases,
    paint: Paint,
    dpr: f32,
    /// Time since the last picture, s: a level's frame rate may be under the screen's.
    waited: f32,
    /// What the gas last failed with.
    error: Option<String>,
    /// The engine's work when [`Lab::stats`] last read it.
    counted: Work,
}

impl Lab {
    /// The lab on `device`, its pictures drawn in `format` (not an sRGB one: they are encoded).
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Lab {
        let mut goo = Goo::default();
        goo.host.use_device(&device);
        let mut lab = Lab {
            look: Look::Swipely,
            goo,
            gas: GasScene::default(),
            gases: Gases::new(&device),
            paint: Paint::new(&device, format),
            dpr: 1.0,
            waited: 0.0,
            error: None,
            counted: work::now(),
            device,
            queue,
        };
        lab.start(Look::Swipely);
        lab
    }

    /// Starts `look` afresh with its app's values.
    pub fn start(&mut self, look: Look) {
        self.look = look;
        match look {
            Look::Swipely | Look::OryxWin => self.goo.host.set_vals(&look.values()),
            Look::Vinyl => {
                let size = self.gas.size;
                self.gas = GasScene::default();
                self.gas.size = size;
            }
        }
        self.reset();
    }

    /// The fluid anew, its settings kept.
    pub fn reset(&mut self) {
        self.error = None;
        match self.look {
            Look::Swipely | Look::OryxWin => {
                self.goo.reset();
                self.goo.host.use_device(&self.device);
            }
            Look::Vinyl => {
                self.gases = Gases::new(&self.device);
                self.gas.reset();
            }
        }
    }

    /// The page's size, CSS px, and device px a CSS px.
    pub fn size(&mut self, w: f32, h: f32, dpr: f32) {
        self.dpr = dpr.max(0.5);
        self.goo.size = (w.max(1.0), h.max(1.0));
        self.goo.host.dpr = self.dpr;
        self.gas.size = self.goo.size;
    }

    /// Sets a setting by its name; false when the look has none of that name.
    pub fn set(&mut self, name: &str, v: f32) -> bool {
        match self.look {
            Look::Vinyl => self.gas.set(name, v),
            Look::Swipely | Look::OryxWin => {
                let Some(s) = SETTINGS.iter().find(|s| s.name == name) else {
                    return false;
                };
                self.goo.host.set(name, v.clamp(s.min, s.max))
            }
        }
    }

    /// The look's settings as the engine lists them (`settings::json_with`), its app's values
    /// their defaults, the scene's own first, and the look's named values to start from.
    pub fn settings(&self) -> String {
        let engine = settings::json_with(&self.look.values());
        let own = match self.look {
            Look::Vinyl => gas::OWN.iter().map(own_json).collect::<Vec<_>>().join(","),
            Look::Swipely | Look::OryxWin => String::new(),
        };
        let used: Vec<String> = SETTINGS
            .iter()
            .filter(|s| self.look.uses(s))
            .map(|s| format!("\"{}\"", s.name))
            .collect();
        let starts: Vec<String> = self.look.starts().iter().map(start_json).collect();
        format!(
            "{{\"own\":[{own}],\"engine\":{engine},\"used\":[{}],\"starts\":[{}]}}",
            used.join(","),
            starts.join(",")
        )
    }

    /// What values kept under `names` by an older lab are today (`gas::carried`), as a JSON object by name;
    /// empty when none is old.
    pub fn carried(&self, names: &[String], vals: &[f32]) -> String {
        if self.look != Look::Vinyl {
            return "{}".to_owned();
        }
        let now = self.look.values();
        let set = engine::host::gas::carried(|name| {
            let kept = names.iter().position(|n| n == name);
            let kept = kept.and_then(|k| vals.get(k).copied());
            kept.or_else(|| Some(now[SETTINGS.iter().position(|s| s.name == name)?]))
        });
        let set = set.iter();
        let set: Vec<String> = set
            .map(|(s, v)| format!("\"{}\":{v}", SETTINGS[*s as usize].name))
            .collect();
        format!("{{{}}}", set.join(","))
    }

    /// The engine's settings that do nothing as the others are now, by name, as a JSON list.
    pub fn idle(&self) -> String {
        let (vals, level) = match self.look {
            Look::Vinyl => (&self.gas.vals, self.gas.budget().level),
            Look::Swipely | Look::OryxWin => (&self.goo.host.vals, self.goo.host.level()),
        };
        let idle: Vec<String> = (0..SETTINGS.len())
            .filter(|&i| self.look.uses(&SETTINGS[i]) && !looks::acts(self.look, i, vals, level))
            .map(|i| SETTINGS[i].name)
            .map(|n| format!("\"{n}\""))
            .collect();
        format!("[{}]", idle.join(","))
    }

    /// The pointer takes what is under it at (x, y), CSS px: the shape, or the record. False
    /// when there is only air.
    pub fn grab(&mut self, x: f32, y: f32) -> bool {
        match self.look {
            Look::Vinyl => self.gas.on_record(x, y),
            Look::Swipely | Look::OryxWin => {
                self.goo.grab();
                true
            }
        }
    }

    pub fn drag(&mut self, dx: f32, dy: f32) {
        match self.look {
            Look::Vinyl => self.gas.drag(dx, dy),
            Look::Swipely | Look::OryxWin => self.goo.drag(dx, dy),
        }
    }

    pub fn release(&mut self) {
        if self.look != Look::Vinyl {
            self.goo.release();
        }
    }

    /// The stirring pointer: a stream of ink in the liquid, a hand in the air.
    pub fn stir(&mut self, at: Option<Stream>) {
        match self.look {
            Look::Vinyl => {
                self.gas.hand = at.map(|Stream { x, y, vx, vy }| gas::Hand { x, y, vx, vy })
            }
            Look::Swipely | Look::OryxWin => self.goo.stream_at(at),
        }
    }

    /// A tap at (x, y), CSS px: a new colour poured, or the record played or stopped.
    pub fn tap(&mut self, x: f32, y: f32) {
        match self.look {
            Look::Vinyl => self.gas.playing = !self.gas.playing,
            Look::Swipely | Look::OryxWin => self.goo.pour(x, y),
        }
    }

    /// Whether the record plays (a liquid has none to stop).
    pub fn playing(&self) -> bool {
        self.look != Look::Vinyl || self.gas.playing
    }

    /// Plays or stops the record; false for a liquid, which has none.
    pub fn play(&mut self, on: bool) -> bool {
        let has = self.look == Look::Vinyl;
        if has {
            self.gas.playing = on;
        }
        has
    }

    /// The next samples of the music the page plays (one channel, -1..1, `rate` a second): the gas's
    /// jets blow to it. A liquid has none.
    pub fn hear(&mut self, rate: f32, samples: &[f32]) {
        if self.look == Look::Vinyl {
            self.gas.hear(&mut self.gases, rate, samples);
        }
    }

    /// How far up the page plays its music, 0..1: the device's volume to the gas.
    pub fn volume(&mut self, volume: f32) {
        if self.look == Look::Vinyl {
            self.gas.volume(&mut self.gases, volume);
        }
    }

    /// Whether a picture is due `dt` seconds after the last call, on a screen of `hz`: as often as
    /// the running level's frame rate asks, on the screen's own frames. The time to draw it for.
    pub fn due(&mut self, dt: f32, hz: f32) -> Option<f32> {
        self.goo.host.set_power(Mode::Normal, hz.round() as i32);
        self.goo.host.hold_pace(true);
        self.waited += dt;
        let fps = match self.look {
            Look::Vinyl => self.gas.budget().fps,
            Look::Swipely | Look::OryxWin => self.goo.host.fps(),
        };
        // (Half a screen frame early is the nearest one.)
        let due = fps as f32 >= hz || self.waited + 0.5 / hz >= 1.0 / fps as f32;
        due.then(|| std::mem::take(&mut self.waited))
    }

    /// Moves the scene on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        match self.look {
            Look::Vinyl => {
                let stepped = self
                    .gas
                    .advance(&mut self.gases, &self.device, &self.queue, dt);
                if let Err(e) = stepped {
                    self.error.get_or_insert(e);
                }
            }
            Look::Swipely | Look::OryxWin => {
                self.goo.advance(dt);
                self.goo.host.run_chip(&self.queue);
            }
        }
    }

    /// Draws the scene as it is into `target`.
    pub fn draw(&mut self, target: &wgpu::TextureView) {
        let (device, queue) = (&self.device, &self.queue);
        match self.look {
            Look::Vinyl => {
                if let Some(grids) = gas::grids(&self.gases) {
                    let show = self.gas.show(self.dpr);
                    self.paint.gas(device, queue, grids, &show, target);
                }
            }
            Look::Swipely | Look::OryxWin => self.paint.goo(device, queue, &mut self.goo, target),
        }
    }

    /// Shows a surface's picture, once drawn.
    pub fn present(&self, shown: wgpu::SurfaceTexture) {
        self.queue.present(shown);
    }

    /// Calls `then` once the graphics card has done all it was asked so far.
    pub fn when_drawn(&self, then: impl FnOnce() + Send + 'static) {
        self.queue.on_submitted_work_done(then);
    }

    /// Copies a picture into `back`, `row` bytes a row, to be read.
    pub fn copy(&self, picture: &wgpu::Texture, back: &wgpu::Buffer, row: u32) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        let into = wgpu::TexelCopyBufferInfo {
            buffer: back,
            layout,
        };
        encoder.copy_texture_to_buffer(picture.as_image_copy(), into, picture.size());
        self.queue.submit([encoder.finish()]);
    }

    /// The first thing the engine failed with since the scene started, if anything did.
    pub fn error(&self) -> Option<&str> {
        let chip = self.goo.host.chip().and_then(|c| c.error());
        self.error.as_deref().or(chip)
    }

    /// The grid in use, and since the last call the steps taken and what one cost the graphics
    /// card (ms; -1 while it gives no times): cells across, down, a cell's size (CSS px), steps, ms.
    pub fn stats(&mut self) -> [f32; 5] {
        let now = work::now();
        let since = now.since(&self.counted);
        self.counted = now;
        let (cells, cell) = match self.look {
            Look::Vinyl => {
                let size = gas::grids(&self.gases)
                    .map_or([0.0; 2], |g| [g.gas.width() as f32, g.gas.height() as f32]);
                (size, self.gas.size.0 / size[0].max(1.0))
            }
            Look::Swipely | Look::OryxWin => {
                let grid = self.goo.host.chip().map_or([0.0; 4], |c| c.liquid().grid());
                ([grid[2], grid[3]], self.goo.cell_in_use())
            }
        };
        let ms = since.gpu_ms_a_step().map_or(-1.0, |ms| ms as f32);
        let steps = since.get(Count::Steps) as f32;
        [cells[0], cells[1], cell, steps, ms]
    }

    /// The text box's place on the liquid's shape: its middle, half its width and height, its
    /// corners (CSS px), and the text's size; `None` where there is no shape to write on.
    pub fn words(&self) -> Option<[f32; 6]> {
        if self.look == Look::Vinyl {
            return None;
        }
        let [x, y, hx, hy, rc] = self.goo.shown_box();
        Some([x, y, hx, hy, rc, self.goo.get(S::TEXT_SIZE)])
    }
}

/// A look's named values as the page takes them (as web/tests.json's), every setting a gas runs on.
fn start_json(l: &engine::host::gas::Look) -> String {
    let set: Vec<String> = engine::host::gas::all()
        .map(|s| format!("\"{}\":{}", SETTINGS[s as usize].name, l.vals[s as usize]))
        .collect();
    let (name, note) = (&l.name, &l.note);
    format!(
        "{{\"name\":{name:?},\"note\":{note:?},\"set\":{{{}}}}}",
        set.join(",")
    )
}

/// One of the scene's own settings, as `settings::json_with` writes the engine's.
fn own_json(s: &Setting) -> String {
    format!(
        "{{\"group\":\"{}\",\"name\":\"{}\",\"label\":\"{}\",\"default\":{},\"min\":{},\"max\":{},\"step\":{},\"about\":\"{}\",\"log\":false,\"lab\":true}}",
        s.group, s.name, s.label, s.default, s.min, s.max, s.step, s.about
    )
}
