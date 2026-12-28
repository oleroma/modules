//! `oleroma.engine.GelMenu`: an app's whole menu drawn by the engine ([`engine::menu`]) on the
//! surface the app gives it, with the liquid of its `GelFluid` ([`crate::fluid`]) in the dot.
//!
//! Three threads meet at the [`Desk`]: the liquid's leaves the graphics chip and what each step made,
//! the app's leaves its pictures and each frame's list, and a thread of the menu's own takes them,
//! draws and waits for the screen, so the app never does. A list the menu hadn't got to yet gives
//! way to a newer one.

use crate::chip::{self, Window};
use crate::io::{free, new, obj};
use engine::host::Host;
use engine::menu::draw::{Dip, Menu, Surface, Water};
use engine::menu::list::Frame;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JObject};
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The words a frame's list can take (`GelMenu.WORDS`).
const WORDS: usize = 1 << 15;
/// How long [`Desk::let_go`] waits for the menu's thread to leave a surface.
const LEAVE: Duration = Duration::from_secs(1);

/// The graphics chip the liquid runs on.
#[derive(Clone)]
pub struct Card {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// What the liquid's last step made ([`Water`]).
#[derive(Clone)]
pub struct Stepped {
    pub maps: [wgpu::Texture; 4],
    pub made: u64,
    pub at: Instant,
    pub cells: f32,
    pub reach: f32,
    pub surface: Surface,
    pub dip: Arc<Dip>,
    pub shoal: f32,
}

/// What the app asks for between frames, in its order.
enum Job {
    Attach(Window, [u32; 2]),
    Outline(Vec<[f32; 2]>),
    Picture { id: i32, w: u32, rgba: Vec<u8> },
    Forget(i32),
}

#[derive(Default)]
struct Inbox {
    card: Option<Card>,
    /// Goes up with each card: the pictures were on the one before.
    cards: i32,
    water: Option<Stepped>,
    /// The look's uniforms as the settings make them.
    look: Arc<Vec<f32>>,
    jobs: Vec<Job>,
    /// The newest list, and whether it is still to be drawn.
    list: Vec<u32>,
    fresh: bool,
    /// The menu's thread is on a surface; the app wants it to leave.
    held: bool,
    leave: bool,
    closed: bool,
    status: String,
    /// Why the liquid's graphics chip couldn't be made; empty while it may still come.
    failed: String,
}

/// Where the liquid's thread, the app's and the menu's meet.
#[derive(Default)]
pub struct Desk {
    inbox: Mutex<Inbox>,
    bell: Condvar,
}

impl Desk {
    fn open(&self) -> MutexGuard<'_, Inbox> {
        // (A thread that panicked here left whole values behind.)
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ask(&self, job: Job) {
        self.open().jobs.push(job);
        self.bell.notify_all();
    }

    /// The liquid's graphics chip, ready; None: gone, and the menu lets go of it.
    pub fn card(&self, card: Option<Card>) {
        let mut b = self.open();
        b.water = None;
        b.failed.clear();
        b.cards += card.is_some() as i32;
        b.card = card;
        self.bell.notify_all();
    }

    /// The liquid's graphics chip couldn't be made: the menu's status says why.
    pub fn failed(&self, why: &str) {
        self.open().failed = why.into();
    }

    /// What the liquid's step made; None: a new liquid with no step yet.
    pub fn water(&self, water: Option<Stepped>) {
        self.open().water = water;
    }

    pub fn look(&self, look: Vec<f32>) {
        self.open().look = Arc::new(look);
    }

    /// The surface is going away: once this returns the menu's thread is off it.
    fn let_go(&self) {
        let mut b = self.open();
        b.jobs.retain(|j| !matches!(j, Job::Attach(..)));
        (b.leave, b.fresh) = (true, false);
        self.bell.notify_all();
        let on_it = |b: &mut Inbox| b.held && !b.closed;
        let _left = self.bell.wait_timeout_while(b, LEAVE, on_it);
    }

    /// The menu's thread takes a surface on, unless the app wants it off.
    fn hold(&self) -> bool {
        let mut b = self.open();
        b.held = !b.leave;
        b.held
    }
}

/// The uniforms the menu's look takes, from `host`'s settings.
pub fn look_from(host: Host) -> Vec<f32> {
    let names = engine::look::wgsl_uniforms();
    let mut v = crate::fluid::look_of(host, &names);
    v.truncate(4 * names.len());
    v
}

/// The settings let a skin's glow out past its edge (the look's `fxA`'s second).
fn blooms(look: &[f32]) -> bool {
    let at = engine::look::wgsl_uniforms()
        .iter()
        .position(|n| *n == "fxA");
    at.and_then(|k| look.get(4 * k + 1))
        .is_some_and(|b| *b > 0.0)
}

/// What the menu's thread took from the desk.
struct Taken {
    card: Option<Card>,
    cards: i32,
    water: Option<Stepped>,
    look: Arc<Vec<f32>>,
    jobs: Vec<Job>,
    fresh: bool,
}

/// A surface being drawn on; the surface goes before its window.
struct On {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

/// How the menu's frames went, for the recorder.
#[derive(Default)]
struct Pace {
    frames: u32,
    /// Seconds spent working a frame out and handing it over, and waiting for the screen.
    drawing: f32,
    waiting: f32,
}

/// What the menu's thread keeps.
struct Stage {
    window: Option<(Window, [u32; 2])>,
    on: Option<On>,
    menu: Option<Menu>,
    /// Which card the menu is on.
    cards: i32,
    outline: Vec<[f32; 2]>,
    frame: Frame,
    list: Vec<u32>,
    pace: Pace,
    error: String,
}

impl Stage {
    fn new() -> Stage {
        Stage {
            window: None,
            on: None,
            menu: None,
            cards: 0,
            outline: Vec::new(),
            frame: Frame::default(),
            list: Vec::new(),
            pace: Pace::default(),
            error: String::new(),
        }
    }

    /// The menu's thread, until the app closes it.
    fn run(mut self, desk: &Desk) {
        while let Some(t) = self.take(desk) {
            let had = self.menu.is_some();
            self.follow(&t, desk);
            for job in t.jobs {
                self.job(job, t.card.as_ref(), desk);
            }
            // A list from before the menu was ready is drawn as soon as it is.
            if t.fresh || !had && self.menu.is_some() && !self.list.is_empty() {
                if let Some(card) = &t.card {
                    self.draw(card, &t.look, t.water.as_ref());
                }
            }
            desk.open().status = self.status();
        }
    }

    /// Waits for something to do; None once the menu is closed.
    fn take(&mut self, desk: &Desk) -> Option<Taken> {
        let idle = |b: &mut Inbox| {
            let gone = b.card.is_none() && self.menu.is_some();
            let new = b.card.is_some() && b.cards != self.cards;
            !(b.closed || b.fresh || b.leave || gone || new || !b.jobs.is_empty())
        };
        let waited = desk.bell.wait_while(desk.open(), idle);
        let mut b = waited.unwrap_or_else(|e| e.into_inner());
        if b.closed {
            return None;
        }
        if std::mem::take(&mut b.leave) {
            (self.on, self.window) = (None, None);
            b.held = false;
            desk.bell.notify_all();
        }
        if b.fresh {
            std::mem::swap(&mut b.list, &mut self.list);
        }
        Some(Taken {
            card: b.card.clone(),
            cards: b.cards,
            water: b.water.clone(),
            look: b.look.clone(),
            jobs: std::mem::take(&mut b.jobs),
            fresh: std::mem::take(&mut b.fresh),
        })
    }

    /// The menu made anew on the liquid's card when that is another.
    fn follow(&mut self, t: &Taken, desk: &Desk) {
        if t.card.is_some() && t.cards == self.cards {
            return;
        }
        (self.on, self.menu) = (None, None);
        let Some(card) = &t.card else { return };
        self.cards = t.cards;
        let mut menu = Menu::new(&card.device, &card.queue, wgpu::TextureFormat::Rgba8Unorm);
        menu.outline(&self.outline);
        self.menu = Some(menu);
        self.attach(card, desk);
    }

    fn job(&mut self, job: Job, card: Option<&Card>, desk: &Desk) {
        match (job, &mut self.menu) {
            (Job::Attach(window, px), _) => {
                self.on = None;
                self.window = Some((window, px));
                if let (Some(card), Some(_)) = (card, &self.menu) {
                    self.attach(card, desk);
                }
            }
            (Job::Outline(o), menu) => {
                if let Some(menu) = menu {
                    menu.outline(&o);
                }
                self.outline = o;
            }
            (Job::Picture { id, w, rgba }, Some(menu)) => menu.picture(id, w, &rgba),
            (Job::Forget(id), Some(menu)) => menu.forget(id),
            // The card isn't there: the app gives its pictures again once it is (`start`).
            (Job::Picture { .. } | Job::Forget(_), None) => {}
        }
    }

    /// Draws on the app's window from now on.
    fn attach(&mut self, card: &Card, desk: &Desk) {
        let Some((window, px)) = &self.window else {
            return;
        };
        if !desk.hold() {
            return;
        }
        let made = chip::surface_on(&card.instance, window).and_then(|surface| {
            let config = chip::configured(&surface, &card.adapter, &card.device, *px)?;
            Ok(On { surface, config })
        });
        match made {
            Ok(on) => self.on = Some(on),
            Err(e) => self.error = e,
        }
    }

    fn draw(&mut self, card: &Card, look: &[f32], water: Option<&Stepped>) {
        let (Some(on), Some(menu)) = (&self.on, &mut self.menu) else {
            return;
        };
        let asked = Instant::now();
        // A surface that changed is taken on once more: this list would otherwise not show.
        let shown = [(); 2]
            .iter()
            .find_map(|()| match on.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f)
                | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    on.surface.configure(&card.device, &on.config);
                    None
                }
                _ => None,
            });
        let Some(shown) = shown else { return };
        let start = Instant::now();
        let to = Target {
            view: &shown.texture.create_view(&Default::default()),
            size: [on.config.width, on.config.height],
            format: on.config.format,
        };
        let drawn = render(menu, &mut self.frame, &self.list, &to, look, water);
        card.queue.submit([drawn]);
        card.queue.present(shown);
        self.pace.frames += 1;
        self.pace.waiting += (start - asked).as_secs_f32();
        self.pace.drawing += start.elapsed().as_secs_f32();
    }

    fn status(&self) -> String {
        let n = self.pace.frames.max(1) as f32;
        let (pictures, bytes) = self.menu.as_ref().map_or((0, 0), Menu::held);
        let on = match (&self.menu, &self.on) {
            (None, _) => "no graphics chip yet".into(),
            (_, None) => "no surface".into(),
            (_, Some(on)) => format!("{:?} {:?}", on.config.format, on.config.alpha_mode),
        };
        format!(
            "menu: {on} · {} frames, {:.2} ms drawn, {:.2} ms waited · {pictures} pictures, {} KB{}{}",
            self.pace.frames,
            1e3 * self.pace.drawing / n,
            1e3 * self.pace.waiting / n,
            bytes / 1024,
            if self.error.is_empty() { "" } else { " · " },
            self.error
        )
    }
}

/// What a menu is drawn onto.
struct Target<'a> {
    view: &'a wgpu::TextureView,
    size: [u32; 2],
    format: wgpu::TextureFormat,
}

/// `list` drawn onto `to`.
fn render(
    menu: &mut Menu,
    frame: &mut Frame,
    list: &[u32],
    to: &Target,
    look: &[f32],
    water: Option<&Stepped>,
) -> wgpu::CommandBuffer {
    frame.read(list, to.size.map(|v| v as f32), blooms(look));
    let water = water.map(|w| Water {
        maps: w.maps.each_ref(),
        made: w.made,
        age: w.at.elapsed().as_secs_f32(),
        cells: w.cells,
        reach: w.reach,
        surface: w.surface,
        dip: &w.dip,
        shoal: w.shoal,
    });
    menu.draw(to.view, to.size, to.format, frame, look, water.as_ref())
}

/// The app's end of it.
pub struct GelMenu {
    desk: Arc<Desk>,
    thread: Option<JoinHandle<()>>,
    /// The Java object's buffer ([`WORDS`]), which holds a frame's list.
    list: *const u32,
}

/// As pressing as the phone's own drawing (`THREAD_PRIORITY_DISPLAY`).
#[cfg(target_os = "android")]
fn press_on() {
    extern "C" {
        fn setpriority(which: i32, who: u32, priority: i32) -> i32;
    }
    const THIS_THREAD: (i32, u32) = (0, 0);
    const DISPLAY: i32 = -4;
    // SAFETY: takes and gives only numbers; refused, the thread stays as it was.
    unsafe { setpriority(THIS_THREAD.0, THIS_THREAD.1, DISPLAY) };
}
#[cfg(not(target_os = "android"))]
fn press_on() {}

impl GelMenu {
    fn new(desk: Arc<Desk>) -> std::io::Result<GelMenu> {
        {
            let mut b = desk.open();
            b.closed = false;
            if b.look.is_empty() {
                b.look = Arc::new(look_from(crate::fluid::swipely()));
            }
        }
        let its = desk.clone();
        let thread = std::thread::Builder::new()
            .name("gel-menu".into())
            .spawn(move || {
                press_on();
                Stage::new().run(&its);
            })?;
        Ok(GelMenu {
            desk,
            thread: Some(thread),
            list: std::ptr::null(),
        })
    }

    fn draw(&self, n: usize) {
        if self.list.is_null() {
            return;
        }
        // SAFETY: the buffer holds WORDS words (checked by `menu_bind`), kept by the Java object,
        // which writes it only between these calls.
        let words = unsafe { std::slice::from_raw_parts(self.list, n.min(WORDS)) };
        let mut b = self.desk.open();
        b.list.clear();
        b.list.extend_from_slice(words);
        b.fresh = true;
        self.desk.bell.notify_all();
    }
}

impl Drop for GelMenu {
    fn drop(&mut self) {
        self.desk.open().closed = true;
        self.desk.bell.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let mut b = self.desk.open();
        b.jobs.clear();
        b.held = false;
    }
}

// ---- JNI ----

/// A menu with the liquid of the `GelFluid` behind `fluid`; 0 when it can't be.
pub extern "system" fn menu_new(_env: JNIEnv, _c: JClass, fluid: jlong) -> jlong {
    let Some(desk) = crate::fluid::desk_of(fluid) else {
        return 0;
    };
    GelMenu::new(desk).map_or(0, new)
}

pub extern "system" fn menu_free(_env: JNIEnv, _c: JClass, h: jlong) {
    free::<GelMenu>(h);
}

pub extern "system" fn menu_bind(env: JNIEnv, _c: JClass, h: jlong, buf: JByteBuffer) -> jboolean {
    let Some(t) = obj::<GelMenu>(h) else { return 0 };
    let room = env.get_direct_buffer_capacity(&buf).unwrap_or(0);
    let at = env
        .get_direct_buffer_address(&buf)
        .unwrap_or(std::ptr::null_mut());
    if at.is_null() || room < 4 * WORDS || !(at as usize).is_multiple_of(4) {
        return 0;
    }
    t.list = at as *const u32;
    1
}

/// Draws onto `surface`, `w` × `ht` px, from now on: "", or why it can't.
pub extern "system" fn menu_attach(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    surface: JObject,
    w: jint,
    ht: jint,
) -> jstring {
    let made = obj::<GelMenu>(h).ok_or("no menu".to_owned()).and_then(|t| {
        let window = Window::of(&env, &surface)?;
        t.desk
            .ask(Job::Attach(window, [w.max(1) as u32, ht.max(1) as u32]));
        Ok(())
    });
    chip::string(&env, made.err().as_deref().unwrap_or(""))
}

pub extern "system" fn menu_detach(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = obj::<GelMenu>(h) {
        t.desk.let_go();
    }
}

/// The icon mask's outline: x, y of each corner, in radii round its middle.
pub extern "system" fn menu_outline(env: JNIEnv, _c: JClass, h: jlong, xy: JFloatArray) {
    let Some(t) = obj::<GelMenu>(h) else { return };
    let n = env.get_array_length(&xy).unwrap_or(0).max(0) as usize;
    let mut v = vec![0.0; n];
    if env.get_float_array_region(&xy, 0, &mut v).is_ok() {
        t.desk.ask(Job::Outline(v.as_chunks::<2>().0.to_vec()));
    }
}

/// Picture `id`: `w` × `ht` px of premultiplied RGBA in `px`, from the top. False: it isn't that big.
pub extern "system" fn menu_picture(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    id: jint,
    w: jint,
    ht: jint,
    px: JByteBuffer,
) -> jboolean {
    let Some(t) = obj::<GelMenu>(h) else { return 0 };
    let bytes = 4 * w.max(0) as usize * ht.max(0) as usize;
    let room = env.get_direct_buffer_capacity(&px).unwrap_or(0);
    let at = env
        .get_direct_buffer_address(&px)
        .unwrap_or(std::ptr::null_mut());
    if bytes == 0 || at.is_null() || room < bytes {
        return 0;
    }
    // SAFETY: a direct buffer of `room` bytes, live for the call.
    let rgba = unsafe { std::slice::from_raw_parts(at, bytes) }.to_vec();
    t.desk.ask(Job::Picture {
        id,
        w: w as u32,
        rgba,
    });
    1
}

pub extern "system" fn menu_forget(_env: JNIEnv, _c: JClass, h: jlong, id: jint) {
    if let Some(t) = obj::<GelMenu>(h) {
        t.desk.ask(Job::Forget(id));
    }
}

/// Which start of the graphics chip the menu is on: 0 none yet (or none now). When it is another than
/// before, the app gives its pictures again.
pub extern "system" fn menu_start(_env: JNIEnv, _c: JClass, h: jlong) -> jint {
    obj::<GelMenu>(h).map_or(0, |t| {
        let b = t.desk.open();
        if b.card.is_some() {
            b.cards
        } else {
            0
        }
    })
}

/// The first `n` words of the buffer, shown as soon as the screen takes them.
pub extern "system" fn menu_draw(_env: JNIEnv, _c: JClass, h: jlong, n: jint) {
    if let Some(t) = obj::<GelMenu>(h) {
        t.draw(n.max(0) as usize);
    }
}

pub extern "system" fn menu_status(env: JNIEnv, _c: JClass, h: jlong) -> jstring {
    let status = obj::<GelMenu>(h).map_or(String::new(), |t| {
        let b = t.desk.open();
        match b.failed.as_str() {
            "" => b.status.clone(),
            why => format!("menu: graphics chip failed: {why}"),
        }
    });
    chip::string(&env, &status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::menu::list::op;

    /// A list's words: `i` as they are, the rest numbers.
    fn words(op: i32, numbers: &[f32]) -> Vec<u32> {
        let mut w = vec![op as u32];
        w.extend(numbers.iter().map(|v| v.to_bits()));
        w
    }

    /// A dot at (60, 60), 30 round, the liquid in it, over a grey box.
    fn dot() -> Vec<u32> {
        let mut w = words(
            op::SHAPE,
            &[1.0, 60.0, 60.0, 50.0, 50.0, 10.0, 0.0, 0.0, 0.0, 0.0],
        );
        w.push(0xFF40_4040);
        let mut head = [0.0; 19];
        head[0] = 10.0;
        head[5..8].copy_from_slice(&[60.0, 60.0, 30.0]);
        w.extend(words(op::PASS, &head));
        w.push(1);
        let mut shape = [0.0; 20];
        shape[..3].copy_from_slice(&[60.0, 60.0, 30.0]);
        // Drawn as far as its edge; an accent the liquid fills.
        (shape[9], shape[10], shape[11]) = (30.0, 2.25, 1.0);
        shape[12..16].copy_from_slice(&[0.2, 0.4, 0.9, 0.8]);
        w.extend(shape.iter().map(|v: &f32| v.to_bits()));
        w.extend(words(op::GOO, &[0.0, 0.0]));
        w
    }

    const SIZE: u32 = 128;

    fn picture(
        card: &Card,
        menu: &mut Menu,
        list: &[u32],
        look: &[f32],
        water: Option<&Stepped>,
    ) -> Vec<u8> {
        let target = card.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let to = Target {
            view: &target.create_view(&Default::default()),
            size: [SIZE; 2],
            format: target.format(),
        };
        let drawn = render(menu, &mut Frame::default(), list, &to, look, water);
        card.queue.submit([drawn]);
        chip::pixels(&card.device, &card.queue, &target)
    }

    #[test]
    fn a_menus_dot_shows_the_liquid_of_its_last_step() {
        let mut dot_words = vec![0u32; crate::fluid::SIZE];
        let mut liquid = crate::fluid::stirred(&mut dot_words, 8);
        let desk = crate::fluid::desk_of(&raw mut liquid as jlong).unwrap();
        let (card, look, water) = {
            let b = desk.open();
            (
                b.card.clone().expect("the card"),
                look_from(crate::fluid::swipely()),
                b.water.clone(),
            )
        };
        let water = water.expect("a step's maps");
        assert!(water.cells >= 24.0 && water.reach > 1.0);
        let mut menu = Menu::new(&card.device, &card.queue, wgpu::TextureFormat::Rgba8Unorm);
        let wet = picture(&card, &mut menu, &dot(), &look, Some(&water));
        let dry = picture(&card, &mut menu, &dot(), &look, None);
        let at = |px: &[u8], x: u32, y: u32| {
            let i = ((y * SIZE + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        assert_eq!(at(&wet, 14, 60), [64, 64, 64, 255], "the box round it");
        assert_eq!(at(&wet, 124, 124), [0; 4], "nothing past the box");
        let inside = |px: &[u8]| -> Vec<[u8; 4]> { (40..80).map(|x| at(px, x, 60)).collect() };
        assert_ne!(inside(&wet), inside(&dry), "the liquid is in the dot");
    }

    /// Waits until the menu's thread says so.
    fn said(desk: &Desk, what: &str) {
        for _ in 0..600 {
            if desk.open().status.contains(what) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("not {what}: {}", desk.open().status);
    }

    #[test]
    fn a_menu_gets_ready_by_itself_and_leaves_its_surface_when_told() {
        let mut dot_words = vec![0u32; crate::fluid::SIZE];
        let mut liquid = crate::fluid::stirred(&mut dot_words, 1);
        let desk = crate::fluid::desk_of(&raw mut liquid as jlong).unwrap();
        let mut list = vec![0u32; WORDS];
        let words = dot();
        list[..words.len()].copy_from_slice(&words);
        let mut menu = GelMenu::new(desk.clone()).unwrap();
        menu.list = list.as_ptr();
        desk.ask(Job::Picture {
            id: 7,
            w: 1,
            rgba: vec![255; 4],
        });
        menu.draw(words.len());
        said(&desk, "1 pictures");
        // The graphics chip goes, and with it all the menu had there; another one starts anew.
        let before = desk.open().cards;
        desk.card(None);
        said(&desk, "no graphics chip");
        liquid.restart();
        said(&desk, "no surface");
        assert_eq!(desk.open().cards, before + 1);
        // No surface to leave: nothing to wait for.
        let asked = Instant::now();
        desk.let_go();
        assert!(asked.elapsed() < LEAVE);
    }
}
