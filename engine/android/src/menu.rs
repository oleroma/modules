//! `oleroma.engine.GelMenu`: an app's whole menu drawn by the engine ([`engine::menu`]) on the
//! surface the app gives it, with the liquid of its `GelFluid` ([`crate::fluid`]) in the dot.
//!
//! Three threads meet at the [`Desk`]: the liquid's leaves the graphics chip and what each step made,
//! the app's leaves its pictures and each frame's list, and a thread of the menu's own takes them,
//! draws and waits for the screen, so the app never does. A list the menu hadn't got to yet gives
//! way to a newer one. An app may have several menus with one liquid, each on a surface of its own
//! ([`Seat`]): one thread draws them all, and they share their pictures.

use crate::chip::{self, Window};
use crate::io::{free, new, obj};
use engine::host::{Host, Icon, Mask};
use engine::menu::draw::{Dip, Menu, Surface, Water};
use engine::menu::goo::Skin;
use engine::menu::list::Frame;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JObject};
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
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
    Outline(Vec<[f32; 2]>),
    Picture { id: i32, w: u32, rgba: Vec<u8> },
    Forget(i32),
}

/// One menu of the liquid's, as the app leaves it for the menus' thread.
#[derive(Default)]
struct Seat {
    id: u32,
    /// The surface to draw on from now on.
    window: Option<(Window, [u32; 2])>,
    /// The newest list, and whether it is still to be drawn.
    list: Vec<u32>,
    fresh: bool,
    /// The menus' thread is on its surface; the app wants it to leave, or the menu is closed.
    held: bool,
    leave: bool,
    closed: bool,
}

impl Seat {
    fn waits(&self) -> bool {
        self.window.is_some() || self.fresh || self.leave || self.closed
    }
}

/// A picture's outline, under a number of its own: a picture given anew gets another.
type Outline = (i32, Arc<Mask>);

/// What lies on the goo, as a menu last showed it.
#[derive(Clone, Default)]
pub struct OnGoo {
    seat: u32,
    /// Pictures by id, and their edges.
    lying: Vec<(i32, [f32; 4])>,
}

#[derive(Default)]
struct Inbox {
    card: Option<Card>,
    /// Goes up with each card: the pictures were on the one before.
    cards: i32,
    water: Option<Stepped>,
    /// The look's uniforms as the settings make them, then [`crate::fluid::look_of`]'s own.
    look: Arc<Vec<f32>>,
    jobs: Vec<Job>,
    seats: Vec<Seat>,
    seats_made: u32,
    /// No menu is left: the thread ends.
    closed: bool,
    status: String,
    /// Why the liquid's graphics chip couldn't be made; empty while it may still come.
    failed: String,
    /// The pictures' outlines, for those that lie on the goo.
    outlines: HashMap<i32, Outline>,
    outlines_made: i32,
    on_goo: OnGoo,
    /// The icons' mask, as the liquid's walls take it.
    walls: Option<Arc<Vec<bool>>>,
    /// The thread of the liquid's menus, while there is one.
    hand: Weak<Hand>,
}

impl Inbox {
    fn seat(&mut self, id: u32) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.id == id)
    }
}

/// Where the liquid's thread, the app's and the menus' meet.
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

    /// The icons' mask the app gave its menus, as the liquid's walls take it.
    pub fn walls(&self) -> Option<Arc<Vec<bool>>> {
        self.open().walls.clone()
    }

    /// The pictures lying on a goo dot at (`x`, `y`), `r` round, each with its outline.
    pub fn lying(&self, [x, y, r]: [f32; 3]) -> Vec<(Icon, Option<Arc<Mask>>)> {
        let b = self.open();
        let icon = |(id, [l, t, right, low]): &(i32, [f32; 4])| {
            let (mask, outline) = match b.outlines.get(id) {
                Some((mask, outline)) => (*mask, Some(outline.clone())),
                None => (0, None),
            };
            let at = Icon {
                x: (l + right) / 2.0,
                y: (t + low) / 2.0,
                r: (right - l).max(low - t) / 2.0,
                mask,
            };
            ((at.x - x).hypot(at.y - y) < r + at.r).then_some((at, outline))
        };
        b.on_goo.lying.iter().filter_map(icon).collect()
    }

    /// What menu `seat` just showed on the goo; one with nothing there leaves another's.
    fn shown(&self, seat: u32, frame: &Frame) {
        let mut b = self.open();
        let none = frame.dots.is_empty() && frame.lying.is_empty();
        if none && b.on_goo.seat != seat {
            return;
        }
        b.on_goo.seat = seat;
        b.on_goo.lying.clone_from(&frame.lying);
    }

    /// Menu `seat`'s surface is going away: once this returns the thread is off it.
    fn let_go(&self, seat: u32) {
        let mut b = self.open();
        let Some(s) = b.seat(seat) else { return };
        s.window = None;
        (s.leave, s.fresh) = (true, false);
        self.bell.notify_all();
        let on_it = |b: &mut Inbox| !b.closed && b.seat(seat).is_some_and(|s| s.held);
        let _left = self.bell.wait_timeout_while(b, LEAVE, on_it);
    }

    /// The thread takes menu `seat`'s surface on, unless the app wants it off.
    fn hold(&self, seat: u32) -> bool {
        self.open().seat(seat).is_some_and(|s| {
            s.held = !s.leave;
            s.held
        })
    }
}

/// The uniforms the menu's look takes, from `host`'s settings, then the dot's own ([`skin`]).
pub fn look_from(host: Host) -> Vec<f32> {
    crate::fluid::look_of(host, &engine::look::wgsl_uniforms())
}

/// What the settings make of the goo dot itself: the numbers after the look's uniforms.
fn skin(look: &[f32]) -> Skin {
    let own = look.get(4 * engine::look::wgsl_uniforms().len()..);
    let row = |k: usize| own.and_then(|o| o.as_chunks::<4>().0.get(k).copied());
    let (Some(water), Some([strength, thickness, clarity, _]), Some(glow)) =
        (row(0), row(1), row(2))
    else {
        return Skin::default();
    };
    Skin {
        water,
        strength,
        thickness,
        glow,
        clear: clarity >= 1.0,
    }
}

/// The settings let a skin's glow out past its edge (the look's `fxA`'s second).
fn blooms(look: &[f32]) -> bool {
    let at = engine::look::wgsl_uniforms()
        .iter()
        .position(|n| *n == "fxA");
    at.and_then(|k| look.get(4 * k + 1))
        .is_some_and(|b| *b > 0.0)
}

/// What the menus' thread took from the desk.
struct Taken {
    card: Option<Card>,
    cards: i32,
    water: Option<Stepped>,
    look: Arc<Vec<f32>>,
    jobs: Vec<Job>,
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

/// One menu as its thread keeps it: its surface, its list and the frame made of it.
#[derive(Default)]
struct View {
    seat: u32,
    window: Option<(Window, [u32; 2])>,
    on: Option<On>,
    frame: Frame,
    list: Vec<u32>,
    fresh: bool,
    /// Its window is new, or the graphics chip is: its surface is still to be made.
    bare: bool,
}

/// What the menus' thread keeps.
#[derive(Default)]
struct Stage {
    views: Vec<View>,
    menu: Option<Menu>,
    /// Which card the menu is on.
    cards: i32,
    outline: Vec<[f32; 2]>,
    pace: Pace,
    error: String,
}

impl Stage {
    /// The menus' thread, until the app closes them all.
    fn run(mut self, desk: &Desk) {
        while let Some(t) = self.take(desk) {
            self.follow(&t);
            for job in t.jobs {
                self.job(job, desk);
            }
            if let Some(card) = &t.card {
                let look = (&t.look[..], t.water.as_ref());
                for k in 0..self.views.len() {
                    self.attach(k, card, desk);
                    self.draw(k, card, look, desk);
                }
            }
            desk.open().status = self.status();
        }
    }

    /// Waits for something to do; None once the menus are closed.
    fn take(&mut self, desk: &Desk) -> Option<Taken> {
        let idle = |b: &mut Inbox| {
            let gone = b.card.is_none() && self.menu.is_some();
            let new = b.card.is_some() && b.cards != self.cards;
            let asked = !b.jobs.is_empty() || b.seats.iter().any(Seat::waits);
            !(b.closed || gone || new || asked)
        };
        let waited = desk.bell.wait_while(desk.open(), idle);
        let mut b = waited.unwrap_or_else(|e| e.into_inner());
        if b.closed {
            return None;
        }
        for s in &mut b.seats {
            self.sit(s, desk);
        }
        b.seats.retain(|s| !s.closed);
        Some(Taken {
            card: b.card.clone(),
            cards: b.cards,
            water: b.water.clone(),
            look: b.look.clone(),
            jobs: std::mem::take(&mut b.jobs),
        })
    }

    /// Takes over what the app left at seat `s`.
    fn sit(&mut self, s: &mut Seat, desk: &Desk) {
        let at = self.views.iter().position(|v| v.seat == s.id);
        let at = at.unwrap_or_else(|| {
            self.views.push(View {
                seat: s.id,
                ..Default::default()
            });
            self.views.len() - 1
        });
        let v = &mut self.views[at];
        if std::mem::take(&mut s.leave) || s.closed {
            (v.on, v.window) = (None, None);
            s.held = false;
            desk.bell.notify_all();
        }
        if s.closed {
            self.views.remove(at);
            return;
        }
        if let Some(window) = s.window.take() {
            v.on = None;
            (v.window, v.bare) = (Some(window), true);
        }
        if std::mem::take(&mut s.fresh) {
            std::mem::swap(&mut s.list, &mut v.list);
            v.fresh = true;
        }
    }

    /// The menu made anew on the liquid's card when that is another.
    fn follow(&mut self, t: &Taken) {
        if t.card.is_some() && t.cards == self.cards {
            return;
        }
        for v in &mut self.views {
            (v.on, v.bare) = (None, true);
        }
        self.menu = None;
        let Some(card) = &t.card else { return };
        self.cards = t.cards;
        let mut menu = Menu::new(&card.device, &card.queue, wgpu::TextureFormat::Rgba8Unorm);
        menu.outline(&self.outline);
        self.menu = Some(menu);
        // A list from before the menu was ready is drawn as soon as it is.
        for v in &mut self.views {
            v.fresh |= !v.list.is_empty();
        }
    }

    fn job(&mut self, job: Job, desk: &Desk) {
        match (job, &mut self.menu) {
            (Job::Outline(o), menu) => {
                if let Some(menu) = menu {
                    menu.outline(&o);
                }
                let walls = (o.len() > 2).then(|| Arc::new(engine::menu::outlines::region(&o)));
                desk.open().walls = walls;
                self.outline = o;
            }
            (Job::Picture { id, w, rgba }, Some(menu)) => menu.picture(id, w, &rgba),
            (Job::Forget(id), Some(menu)) => menu.forget(id),
            // The card isn't there: the app gives its pictures again once it is (`start`).
            (Job::Picture { .. } | Job::Forget(_), None) => {}
        }
    }

    /// View `k` draws on its window from now on, if it is new.
    fn attach(&mut self, k: usize, card: &Card, desk: &Desk) {
        let v = &mut self.views[k];
        let Some((window, px)) = v.window.as_ref().filter(|_| v.bare) else {
            return;
        };
        if !desk.hold(v.seat) {
            return;
        }
        let made = chip::surface_on(&card.instance, window).and_then(|surface| {
            let config = chip::configured(&surface, &card.adapter, &card.device, *px)?;
            Ok(On { surface, config })
        });
        v.bare = false;
        match made {
            Ok(on) => v.on = Some(on),
            Err(e) => self.error = e,
        }
    }

    /// View `k`'s list, if it is new, onto its surface.
    fn draw(&mut self, k: usize, card: &Card, look: (&[f32], Option<&Stepped>), desk: &Desk) {
        let v = &mut self.views[k];
        if !std::mem::take(&mut v.fresh) {
            return;
        }
        let (Some(on), Some(menu)) = (&v.on, &mut self.menu) else {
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
        let drawn = render(menu, &mut v.frame, &v.list, &to, look.0, look.1);
        card.queue.submit([drawn]);
        card.queue.present(shown);
        desk.shown(v.seat, &v.frame);
        self.pace.frames += 1;
        self.pace.waiting += (start - asked).as_secs_f32();
        self.pace.drawing += start.elapsed().as_secs_f32();
    }

    fn status(&self) -> String {
        let n = self.pace.frames.max(1) as f32;
        let (pictures, bytes) = self.menu.as_ref().map_or((0, 0), Menu::held);
        let on = self.views.iter().find_map(|v| v.on.as_ref());
        let on = match (&self.menu, on) {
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
    frame.read(list, to.size.map(|v| v as f32), blooms(look), &skin(look));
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

/// The thread of a liquid's menus, ended and waited for when the last of them goes.
struct Hand {
    desk: Arc<Desk>,
    thread: Option<JoinHandle<()>>,
}

/// The app's end of a menu.
pub struct GelMenu {
    desk: Arc<Desk>,
    seat: u32,
    _hand: Arc<Hand>,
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

impl Hand {
    /// The thread of `desk`'s menus: the one there is, or a new one.
    fn of(desk: &Arc<Desk>) -> std::io::Result<Arc<Hand>> {
        {
            let mut b = desk.open();
            if let Some(hand) = b.hand.upgrade() {
                return Ok(hand);
            }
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
                Stage::default().run(&its);
            })?;
        let hand = Arc::new(Hand {
            desk: desk.clone(),
            thread: Some(thread),
        });
        desk.open().hand = Arc::downgrade(&hand);
        Ok(hand)
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.desk.open().closed = true;
        self.desk.bell.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let mut b = self.desk.open();
        b.jobs.clear();
        b.seats.clear();
    }
}

impl GelMenu {
    fn new(desk: Arc<Desk>) -> std::io::Result<GelMenu> {
        let hand = Hand::of(&desk)?;
        let seat = {
            let mut b = desk.open();
            b.seats_made += 1;
            let id = b.seats_made;
            b.seats.push(Seat {
                id,
                ..Default::default()
            });
            id
        };
        Ok(GelMenu {
            desk,
            seat,
            _hand: hand,
            list: std::ptr::null(),
        })
    }

    /// What `change` leaves at its seat, for the thread to take.
    fn say(&self, change: impl FnOnce(&mut Seat)) {
        if let Some(s) = self.desk.open().seat(self.seat) {
            change(s);
        }
        self.desk.bell.notify_all();
    }

    fn draw(&self, n: usize) {
        if self.list.is_null() {
            return;
        }
        // SAFETY: the buffer holds WORDS words (checked by `menu_bind`), kept by the Java object,
        // which writes it only between these calls.
        let words = unsafe { std::slice::from_raw_parts(self.list, n.min(WORDS)) };
        self.say(|s| {
            s.list.clear();
            s.list.extend_from_slice(words);
            s.fresh = true;
        });
    }

    /// Picture `id`, `w` px across: on the graphics chip, and its outline for when it lies on the goo.
    fn picture(&self, id: i32, w: usize, h: usize, rgba: Vec<u8>) {
        let outline = Mask::of_picture(w, h, &rgba);
        {
            let mut b = self.desk.open();
            b.outlines.remove(&id);
            if let Some(outline) = outline {
                // (From the other end than the numbers an app gives outlines itself.)
                b.outlines_made -= 1;
                let own = b.outlines_made;
                b.outlines.insert(id, (own, Arc::new(outline)));
            }
        }
        let w = w as u32;
        self.desk.ask(Job::Picture { id, w, rgba });
    }

    fn forget(&self, id: i32) {
        self.desk.open().outlines.remove(&id);
        self.desk.ask(Job::Forget(id));
    }
}

impl Drop for GelMenu {
    fn drop(&mut self) {
        self.desk.let_go(self.seat);
        self.say(|s| s.closed = true);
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
        let px = [w.max(1) as u32, ht.max(1) as u32];
        t.say(|s| (s.window, s.leave) = (Some((window, px)), false));
        Ok(())
    });
    chip::string(&env, made.err().as_deref().unwrap_or(""))
}

pub extern "system" fn menu_detach(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(t) = obj::<GelMenu>(h) {
        t.desk.let_go(t.seat);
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
    t.picture(id, w as usize, ht as usize, rgba);
    1
}

pub extern "system" fn menu_forget(_env: JNIEnv, _c: JClass, h: jlong, id: jint) {
    if let Some(t) = obj::<GelMenu>(h) {
        t.forget(id);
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
        let liquid = crate::fluid::stirred(&mut dot_words, 8);
        let desk = liquid.desk();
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
        let desk = liquid.desk();
        let mut list = vec![0u32; WORDS];
        let words = dot();
        list[..words.len()].copy_from_slice(&words);
        let mut menu = GelMenu::new(desk.clone()).unwrap();
        menu.list = list.as_ptr();
        menu.picture(7, 1, 1, vec![255; 4]);
        menu.draw(words.len());
        said(&desk, "1 pictures");
        // A second menu, as the settings' preview: on the same thread, with the same pictures.
        let second = GelMenu::new(desk.clone()).unwrap();
        second.picture(8, 1, 1, vec![255; 4]);
        said(&desk, "2 pictures");
        drop(second);
        menu.picture(9, 1, 1, vec![255; 4]);
        said(&desk, "3 pictures");
        // The graphics chip goes, and with it all the menu had there; another one starts anew.
        let before = desk.open().cards;
        desk.card(None);
        said(&desk, "no graphics chip");
        liquid.restart();
        said(&desk, "no surface");
        assert_eq!(desk.open().cards, before + 1);
        // No surface to leave: nothing to wait for.
        let asked = Instant::now();
        desk.let_go(menu.seat);
        assert!(asked.elapsed() < LEAVE);
    }
}
