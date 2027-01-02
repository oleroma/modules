//! An app's gases ([`crate::host::gas`]) in the engine in use. The built-in engine's run right on
//! the app's `wgpu`; an engine file's run on the app's own Vulkan device through the file's `wgpu`
//! ([`crate::gpu::same_device`]), and the app reads their grids where they are.
//!
//! [`Gas`] is called as [`Gases`] is. On a graphics device that isn't Vulkan's, or when the file
//! fails, the built-in engine goes on.

use super::{current, failed, in_file, no_call, Freed, Remote, Serve};
use crate::gpu::same_device::{self, Handles};
use crate::gpu::READ_FORMAT;
use crate::host::follow::Beats;
use crate::host::gas::{self, GasPlace, Gases, Needs};
use crate::host::settings::SETTINGS;
use crate::pack::{self, Pack, Val};
use std::collections::HashMap;

type Picture = ([u32; 2], Vec<u8>);

/// What a gas was last told besides its steps, for whichever engine it runs in.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    settings: Vec<(String, f32)>,
    /// The gas's own colours, the main one first.
    tint: Vec<[f32; 3]>,
    paused: bool,
    volume: f32,
    turned: f32,
    /// Its steps and its app's frames a second, once told.
    rate: Option<[f32; 2]>,
}

impl Told {
    /// Tells gas `key` of `gases` all of it.
    fn tell(&self, gases: &mut Gases, key: &str) {
        for (name, v) in &self.settings {
            gases.set(key, name, *v);
        }
        gases.tint(key, &self.tint);
        gases.pause(key, self.paused);
        gases.volume(key, self.volume);
        gases.turn(key, self.turned);
        if let Some([steps, frames]) = self.rate {
            gases.rate(key, steps, frames);
        }
    }

    /// (An older engine file passes over what it doesn't know.)
    fn put(&self, p: &mut Pack) {
        let mut set = Pack::new();
        for (name, v) in &self.settings {
            set.f("", name, *v);
        }
        p.bs("", "settings", set.bytes());
        // (An engine file from before 0.78.0 knows the main colour alone.)
        if let Some((main, others)) = self.tint.split_first() {
            p.fs("", "tint", main);
            p.fs("", "tints", others.as_flattened());
        }
        p.b("", "paused", self.paused);
        p.f("", "volume", self.volume);
        p.f("", "turned", self.turned);
        if let Some(rate) = self.rate {
            p.fs("", "steps_and_frames", &rate);
        }
    }

    /// Takes in one of what [`Told::put`] put.
    fn read(&mut self, name: &str, v: &Val) -> Result<(), String> {
        match name {
            "settings" => pack::read(v.bytes(), |n, v| {
                self.settings.extend(v.f32().map(|x| (n.to_owned(), x)));
            })?,
            "tint" | "tints" => self.tint.extend(colours(v.f32s())),
            "paused" => self.paused = v.bool().unwrap_or(false),
            "volume" => self.volume = v.f32().unwrap_or(0.0),
            "turned" => self.turned = v.f32().unwrap_or(0.0),
            "steps_and_frames" => self.rate = array(v.f32s()),
            _ => {}
        }
        Ok(())
    }

    /// Its settings, in their order.
    fn vals(&self) -> Vec<f32> {
        let mut vals = gas::gas_defaults();
        for (name, v) in &self.settings {
            if let Some(k) = SETTINGS.iter().position(|s| s.name == *name) {
                vals[k] = *v;
            }
        }
        vals
    }
}

/// Music handed over since the last step.
struct Sound {
    rate: f32,
    samples: Vec<f32>,
}

// ---------------------------------------------------------------------------------------------
// The engine's side.

/// The gases of one app, on its device.
#[derive(Default)]
pub(super) struct Served {
    // (Dropped in this order: the grids handed out, the gases, then what they stand on.)
    handed: Vec<(i64, wgpu::Texture)>,
    gases: Option<Gases>,
    on: Option<(wgpu::Device, wgpu::Queue)>,
    next: i64,
}

impl Drop for Served {
    fn drop(&mut self) {
        if let Some((device, _)) = &self.on {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
    }
}

impl Serve for Served {
    fn call(&mut self, verb: &str, input: &[u8], out: &mut Pack) -> Result<(), String> {
        match verb {
            "set" => {}
            "open" => {
                // SAFETY: the app's own live device, which it keeps until this object is freed.
                let (device, queue) = unsafe { same_device::open(&read_handles(input)?) }?;
                self.gases = Some(Gases::new(&device));
                self.on = Some((device, queue));
            }
            "picture" => self.picture(input)?,
            "step" => self.step(input, out)?,
            "needs" => self.needs(input, out)?,
            _ => return no_call(verb),
        }
        Ok(())
    }
}

const NOT_OPEN: &str = "the gas has no device yet";

impl Served {
    fn picture(&mut self, input: &[u8]) -> Result<(), String> {
        let (mut key, mut size, mut rgba) = (String::new(), [0; 2], &[][..]);
        pack::read(input, |n, v| match n {
            "key" => key = v.text(),
            "size" => size = array(v.i32s().map(|x| x as u32)).unwrap_or_default(),
            "rgba" => rgba = v.bytes(),
            _ => {}
        })?;
        let (device, queue) = self.on.as_ref().ok_or(NOT_OPEN)?;
        let gases = self.gases.as_mut().ok_or(NOT_OPEN)?;
        gases.picture(
            device,
            queue,
            &key,
            (!rgba.is_empty()).then_some((size, rgba)),
        );
        Ok(())
    }

    /// What a gas needs, told as for a step but not stepped.
    fn needs(&mut self, input: &[u8], out: &mut Pack) -> Result<(), String> {
        let gases = self.gases.as_mut().ok_or(NOT_OPEN)?;
        let asked = Asked::read(input)?;
        asked.told.tell(gases, &asked.key);
        let needs = gases.needs(&asked.key, &asked.wgsl, &asked.at);
        out.b("", "step", needs.step);
        out.b("", "music", needs.music);
        Ok(())
    }

    fn step(&mut self, input: &[u8], out: &mut Pack) -> Result<(), String> {
        let (device, queue) = self.on.as_ref().ok_or(NOT_OPEN)?;
        let gases = self.gases.as_mut().ok_or(NOT_OPEN)?;
        let asked = Asked::read(input)?;
        self.handed.retain(|(id, _)| !asked.freed.contains(id));
        asked.told.tell(gases, &asked.key);
        if !asked.sound.is_empty() {
            gases.hear(&asked.key, asked.rate, &asked.sound);
        }
        gases.step(device, queue, &asked.key, &asked.wgsl, &asked.at, asked.t)?;
        out.text("", "status", &gases.status());
        out.fs("", "beats", &gases.beats(&asked.key));
        let grids = [
            ("read", gases.read(&asked.key)),
            ("colour", gases.colour(&asked.key)),
            ("light", gases.light(&asked.key)),
            ("bloom", gases.bloom(&asked.key)),
        ];
        // Left as the app's `wgpu` takes them up ([`same_device::borrowed`]).
        let mut encoder = device.create_command_encoder(&Default::default());
        let ready = grids.iter().filter_map(|(_, t)| *t);
        encoder.transition_resources(
            std::iter::empty(),
            ready.map(|texture| wgpu::TextureTransition {
                texture,
                selector: None,
                state: wgpu::TextureUses::RESOURCE,
            }),
        );
        queue.submit([encoder.finish()]);
        for (name, t) in grids {
            let Some(t) = t else { continue };
            let id = match self.handed.iter().find(|(_, had)| had == t) {
                Some((id, _)) => *id,
                None => {
                    self.next += 1;
                    self.handed.push((self.next, t.clone()));
                    self.next
                }
            };
            if t.format() != READ_FORMAT {
                return Err(format!("a grid of {:?} to read", t.format()));
            }
            let mut p = Pack::new();
            p.i("", "id", id);
            let image = same_device::image_of(t).ok_or("the grid has no Vulkan image")?;
            p.i("", "image", image as i64);
            p.is("", "size", &[t.width() as i32, t.height() as i32]);
            out.bs("", name, p.bytes());
        }
        Ok(())
    }
}

/// One step as the app asks for it ([`put_step`]).
struct Asked {
    key: String,
    wgsl: String,
    at: GasPlace,
    t: f64,
    told: Told,
    /// The music since the last step, and its samples a second.
    sound: Vec<f32>,
    rate: f32,
    freed: Vec<i64>,
}

fn colours(all: impl Iterator<Item = f32>) -> Vec<[f32; 3]> {
    let all: Vec<f32> = all.collect();
    all.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
}

fn array<T: Copy + Default, const N: usize>(all: impl Iterator<Item = T>) -> Option<[T; N]> {
    all.collect::<Vec<_>>().try_into().ok()
}

impl Asked {
    fn read(input: &[u8]) -> Result<Asked, String> {
        let mut a = Asked {
            key: String::new(),
            wgsl: String::new(),
            at: GasPlace {
                uniforms: Vec::new(),
                rect: [0.0; 4],
                ring: None,
                cells: 0,
                body: None,
                mm: 0.0,
                colour: false,
            },
            t: 0.0,
            told: Told::default(),
            sound: Vec::new(),
            rate: 0.0,
            freed: Vec::new(),
        };
        let mut told = Ok(());
        pack::read(input, |n, v| match n {
            "key" => a.key = v.text(),
            "wgsl" => a.wgsl = v.text(),
            "uniforms" => a.at.uniforms = v.bytes().to_vec(),
            "rect" => a.at.rect = array(v.f32s()).unwrap_or_default(),
            "ring" => a.at.ring = array(v.f32s()),
            "cells" => a.at.cells = v.i64().unwrap_or(0) as u32,
            "body" => a.at.body = array(v.f32s()),
            "mm" => a.at.mm = v.f32().unwrap_or(0.0),
            "colour" => a.at.colour = v.bool().unwrap_or(false),
            "t" => a.t = f64::from_bits(v.i64().unwrap_or(0) as u64),
            "sound" => a.sound = v.f32s().collect(),
            "rate" => a.rate = v.f32().unwrap_or(0.0),
            "freed" => a.freed.extend(v.i64()),
            _ => {
                if let Err(e) = a.told.read(n, &v) {
                    told = Err(e);
                }
            }
        })?;
        told?;
        Ok(a)
    }
}

fn read_handles(input: &[u8]) -> Result<Handles, String> {
    let mut h = Handles::default();
    pack::read(input, |n, v| {
        let id = v.i64().unwrap_or(0) as u64;
        match n {
            "instance" => h.instance = id,
            "physical" => h.physical = id,
            "device" => h.device = id,
            "queue" => h.queue = array(v.i32s().map(|x| x as u32)).unwrap_or_default(),
            "version" => h.version = id as u32,
            "instance_extension" => h.instance_extensions.push(v.text()),
            "device_extension" => h.device_extensions.push(v.text()),
            _ => {}
        }
    })?;
    if h.instance == 0 || h.physical == 0 || h.device == 0 {
        return Err("no Vulkan device given".into());
    }
    Ok(h)
}

// ---------------------------------------------------------------------------------------------
// The app's side.

fn put_handles(h: &Handles) -> Pack {
    let mut p = Pack::new();
    p.i("", "instance", h.instance as i64);
    p.i("", "physical", h.physical as i64);
    p.i("", "device", h.device as i64);
    p.is("", "queue", &h.queue.map(|x| x as i32));
    p.i("", "version", i64::from(h.version));
    for n in &h.instance_extensions {
        p.text("", "instance_extension", n);
    }
    for n in &h.device_extensions {
        p.text("", "device_extension", n);
    }
    p
}

fn put_picture(key: &str, picture: Option<&Picture>) -> Pack {
    let mut p = Pack::new();
    p.text("", "key", key);
    if let Some((size, rgba)) = picture {
        p.is("", "size", &size.map(|x| x as i32));
        p.bs("", "rgba", rgba);
    }
    p
}

fn put_step(key: &str, wgsl: &str, at: &GasPlace, t: f64, told: &Told) -> Pack {
    let mut p = Pack::new();
    p.text("", "key", key);
    p.text("", "wgsl", wgsl);
    p.bs("", "uniforms", &at.uniforms);
    p.fs("", "rect", &at.rect);
    if let Some(r) = at.ring {
        p.fs("", "ring", &r);
    }
    p.i("", "cells", i64::from(at.cells));
    if let Some(b) = at.body {
        p.fs("", "body", &b);
    }
    p.f("", "mm", at.mm);
    p.b("", "colour", at.colour);
    p.i("", "t", t.to_bits() as i64);
    told.put(&mut p);
    p
}

/// The music in a step (an engine file from before 0.69.0 passes it over).
fn put_sound(p: &mut Pack, sound: Option<&Sound>) {
    if let Some(s) = sound {
        p.f("", "rate", s.rate);
        p.fs("", "sound", &s.samples);
    }
}

/// One of the file's grids, as the app reads it.
struct Grid {
    id: i64,
    texture: wgpu::Texture,
}

/// What gas `key` shows: what [`Gases::read`], [`Gases::colour`], [`Gases::light`], [`Gases::bloom`] and [`Gases::beats`]
/// give.
#[derive(Default)]
struct Grids {
    read: Option<Grid>,
    colour: Option<Grid>,
    light: Option<Grid>,
    bloom: Option<Grid>,
    beats: Beats,
}

/// The gases in an engine file.
struct Far {
    // (Freed first in `drop`; the app's device outlives it.)
    obj: Option<Remote>,
    device: wgpu::Device,
    grids: HashMap<String, Grids>,
    freed: Freed,
    status: String,
}

impl Drop for Far {
    fn drop(&mut self) {
        // What the app has submitted may still read the file's grids: they go after it.
        self.grids.clear();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        self.obj = None;
    }
}

impl Far {
    fn new(mut obj: Remote, device: &wgpu::Device, on: &Handles) -> Result<Far, String> {
        obj.call("open", put_handles(on).bytes())?;
        Ok(Far {
            obj: Some(obj),
            device: device.clone(),
            grids: HashMap::new(),
            freed: Freed::default(),
            status: String::new(),
        })
    }

    fn call(&mut self, verb: &str, input: &Pack) -> Result<&[u8], String> {
        let obj = self.obj.as_mut().ok_or("the engine has no gas")?;
        obj.call(verb, input.bytes())
    }

    /// What the gas `asked` about needs; an older engine doesn't know.
    fn needs(&mut self, asked: &Pack) -> Option<Needs> {
        let mut needs = Needs {
            step: true,
            music: true,
        };
        pack::read(self.call("needs", asked).ok()?, |n, v| match n {
            "step" => needs.step = v.bool().unwrap_or(true),
            "music" => needs.music = v.bool().unwrap_or(true),
            _ => {}
        })
        .ok()?;
        Some(needs)
    }

    fn step(&mut self, key: &str, mut asked: Pack) -> Result<(), String> {
        if let Ok(mut f) = self.freed.lock() {
            for id in f.drain(..) {
                asked.i("", "freed", id);
            }
        }
        let (mut status, mut read, mut colour) = (String::new(), None, None);
        let (mut light, mut bloom) = (None, None);
        let mut beats = Beats::default();
        pack::read(self.call("step", &asked)?, |n, v| match n {
            "status" => status = v.text(),
            "read" => read = Some(read_grid(&v)),
            "colour" => colour = Some(read_grid(&v)),
            "light" => light = Some(read_grid(&v)),
            "bloom" => bloom = Some(read_grid(&v)),
            "beats" => beats = array(v.f32s()).unwrap_or_default(),
            _ => {}
        })?;
        self.status = status;
        let had = self.grids.remove(key).unwrap_or_default();
        let grids = Grids {
            read: self.take(read, had.read)?,
            colour: self.take(colour, had.colour)?,
            light: self.take(light, had.light)?,
            bloom: self.take(bloom, had.bloom)?,
            beats,
        };
        self.grids.insert(key.to_owned(), grids);
        Ok(())
    }

    /// The grid the file `gave`, taken up on the app's device unless it is the one it `had`.
    fn take(&self, gave: Option<Given>, had: Option<Grid>) -> Result<Option<Grid>, String> {
        let Some(g) = gave else { return Ok(None) };
        if had.as_ref().is_some_and(|h| h.id == g.id) {
            return Ok(had);
        }
        if g.image == 0 || g.size.contains(&0) {
            return Err("a grid without its picture".into());
        }
        let (freed, id) = (self.freed.clone(), g.id);
        let gone = move || {
            if let Ok(mut f) = freed.lock() {
                f.push(id);
            }
        };
        // SAFETY: a grid the engine keeps until it is told `id` is let go of, on this very
        // device, left ready to be read.
        let texture =
            unsafe { same_device::borrowed(&self.device, g.image, g.size, READ_FORMAT, gone) }?;
        Ok(Some(Grid { id, texture }))
    }
}

struct Given {
    id: i64,
    image: u64,
    size: [u32; 2],
}

fn read_grid(v: &Val) -> Given {
    let mut g = Given {
        id: 0,
        image: 0,
        size: [0; 2],
    };
    // (Cut short, it has no image, and isn't taken.)
    let _ = pack::read(v.bytes(), |n, v| match n {
        "id" => g.id = v.i64().unwrap_or(0),
        "image" => g.image = v.i64().unwrap_or(0) as u64,
        "size" => g.size = array(v.i32s().map(|x| x as u32)).unwrap_or_default(),
        _ => {}
    });
    g
}

enum Runs {
    Here(Box<Gases>),
    There(Far),
}

/// An app's gases, in whichever engine is in use: after a swap or a restart they start from calm,
/// set as they were. Used on the thread the app draws on.
pub struct Gas {
    runs: Runs,
    generation: u32,
    /// What each gas was told and shown, for the next engine.
    told: HashMap<String, Told>,
    pictures: HashMap<String, Picture>,
    /// The music each gas is to hear with its next step.
    sounds: HashMap<String, Sound>,
}

impl Gas {
    pub fn new(device: &wgpu::Device) -> Gas {
        Gas {
            runs: Runs::Here(Box::new(Gases::new(device))),
            generation: 0,
            told: HashMap::new(),
            pictures: HashMap::new(),
            sounds: HashMap::new(),
        }
    }

    /// As [`Gases::hear`], heard with gas `key`'s next step.
    pub fn hear(&mut self, key: &str, rate: f32, samples: &[f32]) {
        let of = self.sounds.entry(key.to_owned()).or_insert(Sound {
            rate,
            samples: Vec::new(),
        });
        // Another rate is another sound; and one never stepped for keeps only its last second.
        if of.rate != rate || of.samples.len() as f32 > rate {
            of.samples.clear();
        }
        of.rate = rate;
        of.samples.extend_from_slice(samples);
    }

    /// What gas `key` is told, to be told more.
    fn tell(&mut self, key: &str) -> &mut Told {
        self.told.entry(key.to_owned()).or_default()
    }

    /// Sets gas `key`'s setting `name`; an engine without it leaves it.
    pub fn set(&mut self, key: &str, name: &str, v: f32) {
        let all = &mut self.tell(key).settings;
        match all.iter_mut().find(|(n, _)| n == name) {
            Some((_, was)) => *was = v,
            None => all.push((name.to_owned(), v)),
        }
    }

    /// As [`Gases::tint`].
    pub fn tint(&mut self, key: &str, colours: &[[f32; 3]]) {
        self.tell(key).tint = colours.to_vec();
    }

    /// As [`Gases::pause`]; an engine file older than freezing passes it over.
    pub fn pause(&mut self, key: &str, paused: bool) {
        self.tell(key).paused = paused;
    }

    /// As [`Gases::volume`]; an engine file older than 0.76.0 passes it over.
    pub fn volume(&mut self, key: &str, volume: f32) {
        self.tell(key).volume = volume;
    }

    /// As [`Gases::turn`].
    pub fn turn(&mut self, key: &str, radians: f32) {
        self.tell(key).turned = radians;
    }

    /// As [`Gases::rate`]; an engine file older than 0.80.0 steps every frame.
    pub fn rate(&mut self, key: &str, steps: f32, frames: f32) {
        self.tell(key).rate = Some([steps, frames]);
    }

    /// As [`Gases::needs`]. Another engine has to step it once first; and an engine file older than
    /// 0.80.0 can't say, so its gas is always to be stepped.
    pub fn needs(&mut self, key: &str, wgsl: &str, at: &GasPlace) -> Needs {
        let told = self.tell(key).clone();
        let unsure = Needs {
            step: true,
            music: !told.paused && gas::hears(&told.vals()),
        };
        if current().0 != self.generation {
            return unsure;
        }
        match &mut self.runs {
            Runs::Here(g) => {
                told.tell(g, key);
                g.needs(key, wgsl, at)
            }
            Runs::There(f) => f
                .needs(&put_step(key, wgsl, at, 0.0, &told))
                .unwrap_or(unsure),
        }
    }

    /// As [`Gases::picture`].
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        picture: Option<([u32; 2], &[u8])>,
    ) {
        match picture {
            Some((size, rgba)) => {
                self.pictures.insert(key.to_owned(), (size, rgba.to_vec()));
            }
            None => {
                self.pictures.remove(key);
            }
        }
        if !self.follow(device, queue) {
            self.show(device, queue, key);
        }
    }

    /// Hands gas `key`'s picture to the engine it runs in.
    fn show(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: &str) {
        let picture = self.pictures.get(key);
        let shown = match &mut self.runs {
            Runs::Here(g) => {
                let p = picture.map(|(size, rgba)| (*size, rgba.as_slice()));
                g.picture(device, queue, key, p);
                Ok(())
            }
            Runs::There(f) => f.call("picture", &put_picture(key, picture)).map(|_| ()),
        };
        if let Err(e) = shown {
            failed(self.generation, &e);
        }
    }

    /// Moves to the engine in use when that changed. True when it did.
    fn follow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let (generation, link) = current();
        if generation == self.generation {
            return false;
        }
        self.generation = generation;
        // (The old engine's gases go before the new one's come: they use the same memory.)
        self.runs = Runs::Here(Box::new(Gases::new(device)));
        if in_file() {
            let far = Handles::of(device)
                .ok_or_else(|| "this phone draws without Vulkan".to_string())
                .and_then(|on| Far::new(link.make("gas")?, device, &on));
            match far {
                Ok(f) => self.runs = Runs::There(f),
                Err(e) => {
                    failed(generation, &e);
                    self.generation = current().0;
                }
            }
        }
        let keys: Vec<String> = self.pictures.keys().cloned().collect();
        for key in keys {
            self.show(device, queue, &key);
        }
        true
    }

    /// As [`Gases::step`]. An engine file that fails it is left, and the built-in engine steps.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &str,
        wgsl: &str,
        at: &GasPlace,
        t: f64,
    ) -> Result<(), String> {
        self.follow(device, queue);
        let told = self.tell(key).clone();
        let sound = self.sounds.remove(key);
        if let Runs::There(f) = &mut self.runs {
            let mut asked = put_step(key, wgsl, at, t, &told);
            put_sound(&mut asked, sound.as_ref());
            let Err(e) = f.step(key, asked) else {
                return Ok(());
            };
            failed(self.generation, &e);
            self.follow(device, queue);
        }
        match &mut self.runs {
            Runs::Here(g) => {
                told.tell(g, key);
                if let Some(s) = &sound {
                    g.hear(key, s.rate, &s.samples);
                }
                g.step(device, queue, key, wgsl, at, t)
            }
            // Another file was installed this very moment: it steps next frame.
            Runs::There(_) => Ok(()),
        }
    }

    /// As [`Gases::read`].
    pub fn read(&self, key: &str) -> Option<&wgpu::Texture> {
        match &self.runs {
            Runs::Here(g) => g.read(key),
            Runs::There(f) => Some(&f.grids.get(key)?.read.as_ref()?.texture),
        }
    }

    /// As [`Gases::colour`].
    pub fn colour(&self, key: &str) -> Option<&wgpu::Texture> {
        match &self.runs {
            Runs::Here(g) => g.colour(key),
            Runs::There(f) => Some(&f.grids.get(key)?.colour.as_ref()?.texture),
        }
    }

    /// As [`Gases::light`]; an engine file older than the light gives none.
    pub fn light(&self, key: &str) -> Option<&wgpu::Texture> {
        match &self.runs {
            Runs::Here(g) => g.light(key),
            Runs::There(f) => Some(&f.grids.get(key)?.light.as_ref()?.texture),
        }
    }

    /// As [`Gases::bloom`]; an engine file older than it gives none.
    pub fn bloom(&self, key: &str) -> Option<&wgpu::Texture> {
        match &self.runs {
            Runs::Here(g) => g.bloom(key),
            Runs::There(f) => Some(&f.grids.get(key)?.bloom.as_ref()?.texture),
        }
    }

    /// As [`Gases::beats`], at its last step; an engine file from before 0.72.0 gives silence.
    pub fn beats(&self, key: &str) -> Beats {
        match &self.runs {
            Runs::Here(g) => g.beats(key),
            Runs::There(f) => f.grids.get(key).map_or_else(Beats::default, |g| g.beats),
        }
    }

    /// Each gas's grid and steps so far.
    pub fn status(&self) -> String {
        match &self.runs {
            Runs::Here(g) => g.status(),
            Runs::There(f) => f.status.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_carries_the_music_since_the_last_one() {
        let at = GasPlace {
            uniforms: Vec::new(),
            rect: [0.0, 0.0, 1.0, 1.0],
            ring: None,
            cells: 8,
            body: None,
            mm: 0.16,
            colour: false,
        };
        let told = Told {
            settings: vec![("note_lows".to_owned(), 60.0)],
            tint: vec![[0.1, 0.2, 0.3], [0.4, 0.5, 0.6]],
            paused: true,
            volume: 0.4,
            turned: 1.5,
            rate: Some([30.0, 120.0]),
        };
        let mut asked = put_step("k", "", &at, 1.0, &told);
        let sound = Sound {
            rate: 44_100.0,
            samples: vec![0.0, 0.5, -0.5],
        };
        put_sound(&mut asked, Some(&sound));
        let read = Asked::read(asked.bytes()).expect("a step");
        assert_eq!((read.rate, read.sound), (sound.rate, sound.samples));
        assert_eq!(read.told, told);
    }
}
