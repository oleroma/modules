//! The engine in a web page (WebAssembly): the liquid shape, dragged by the mouse, every setting on a
//! slider, the engine's hidden numbers (tune.json) too. The page (web/) calls these functions; the
//! picture is drawn by the shared look on the graphics card (WebGPU, engine::look::WGSL).
//!
//! One playground a page: its state lives here. Strings go in and out through the module's
//! memory: the page asks [`pg_alloc`] for room, writes UTF-8 there and passes its pointer and
//! length; a string given back is at [`pg_text`]'s pointer, [`pg_text_len`] bytes long.

pub mod cpu;
pub mod goo;
pub use engine::host::settings;

use goo::Goo;
use settings::S;

struct Pg {
    goo: Goo,
    names: Vec<&'static str>,
    uniforms: Vec<f32>,
    text: String,
    boxed: [f32; 5],
}

static mut PG: Option<Pg> = None;

fn pg() -> &'static mut Pg {
    // SAFETY: a page's WebAssembly runs on one thread, and no call holds this across another.
    let pg = unsafe { &mut *std::ptr::addr_of_mut!(PG) };
    pg.get_or_insert_with(|| Pg {
        goo: Goo::default(),
        names: engine::look::wgsl_uniforms(),
        uniforms: Vec::new(),
        text: String::new(),
        boxed: [0.0; 5],
    })
}

/// Room for `len` bytes, for the page to write a string into.
#[no_mangle]
pub extern "C" fn pg_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Gives back room [`pg_alloc`] gave.
///
/// # Safety
/// `p` and `len` are what [`pg_alloc`] gave and took.
#[no_mangle]
pub unsafe extern "C" fn pg_free(p: *mut u8, len: usize) {
    // SAFETY: `p` came from pg_alloc(len).
    unsafe { drop(Vec::from_raw_parts(p, 0, len.max(1))) }
}

fn read(p: *const u8, len: usize) -> String {
    // SAFETY: the page wrote `len` bytes at `p`, which pg_alloc gave it.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p, len) }).into_owned()
}

fn give(s: String) -> usize {
    let pg = pg();
    pg.text = s;
    pg.text.len()
}

#[no_mangle]
pub extern "C" fn pg_text() -> *const u8 {
    pg().text.as_ptr()
}

#[no_mangle]
pub extern "C" fn pg_text_len() -> usize {
    pg().text.len()
}

/// The page's size, CSS px, and device pixels a CSS px.
#[no_mangle]
pub extern "C" fn pg_size(w: f32, h: f32, dpr: f32) {
    let g = &mut pg().goo;
    g.size = (w.max(1.0), h.max(1.0));
    g.dpr = dpr.max(0.5);
}

/// The left button takes the shape.
#[no_mangle]
pub extern "C" fn pg_grab() {
    pg().goo.grab();
}

/// The shape dragged by (dx, dy), CSS px.
#[no_mangle]
pub extern "C" fn pg_drag(dx: f32, dy: f32) {
    pg().goo.drag(dx, dy);
}

/// The left button lets go: the shape springs back and throws the liquid.
#[no_mangle]
pub extern "C" fn pg_release() {
    pg().goo.release();
}

/// The right button's stream of ink: where (CSS px), how fast it moves (px a second), on (1) or
/// off (0).
#[no_mangle]
pub extern "C" fn pg_stream(x: f32, y: f32, vx: f32, vy: f32, on: i32) {
    pg().goo
        .stream_at((on != 0).then_some(goo::Stream { x, y, vx, vy }));
}

/// A tap: a new colour pours in at (x, y), CSS px.
#[no_mangle]
pub extern "C" fn pg_pour(x: f32, y: f32) {
    pg().goo.pour(x, y);
}

#[no_mangle]
pub extern "C" fn pg_shake() {
    pg().goo.shake();
}

/// The liquid anew, settings kept.
#[no_mangle]
pub extern "C" fn pg_reset() {
    pg().goo.reset();
}

/// Moves on by `dt` seconds; 1 when it stepped (the maps are new).
#[no_mangle]
pub extern "C" fn pg_advance(dt: f32) -> i32 {
    pg().goo.advance(dt) as i32
}

/// The steps made so far.
#[no_mangle]
pub extern "C" fn pg_steps() -> f64 {
    pg().goo.steps as f64
}

/// Every setting as JSON (see `settings::json`); the length, the text at [`pg_text`].
#[no_mangle]
pub extern "C" fn pg_settings() -> usize {
    give(settings::json())
}

/// Sets setting `i` (its place in the list) to `v`, held in its range.
#[no_mangle]
pub extern "C" fn pg_set(i: usize, v: f32) {
    if let Some(s) = S::of(i) {
        let d = &settings::SETTINGS[i];
        pg().goo.vals[s as usize] = v.clamp(d.min, d.max);
    }
}

/// Every engine knob (tune.json's) with its value now, as `engine::tune::knobs_json` lists it.
#[no_mangle]
pub extern "C" fn pg_knobs() -> usize {
    give(engine::tune::knobs_json())
}

/// Applies a tune.json text (`len` bytes at `p`): the knobs it names take its values, the rest
/// their built-in ones. The status, the text at [`pg_text`].
///
/// # Safety
/// `p` holds `len` bytes the page wrote into room from [`pg_alloc`].
#[no_mangle]
pub unsafe extern "C" fn pg_tune(p: *const u8, len: usize) -> usize {
    let text = read(p, len);
    give(engine::tune::apply_text(&text))
}

/// The text in the shape: `w` × `h` device px of cover (0..255) at `p` (room from
/// [`pg_alloc`]), centred on the shape.
///
/// # Safety
/// `p` holds `w * h` bytes the page wrote into room from [`pg_alloc`].
#[no_mangle]
pub unsafe extern "C" fn pg_set_text(p: *const u8, w: u32, h: u32) {
    // SAFETY: the page wrote w * h bytes at p.
    let cover = unsafe { std::slice::from_raw_parts(p, (w * h) as usize) };
    pg().goo.set_text(w, h, cover);
}

/// The shape as shown (see `goo::Goo::shown_box`): a pointer to 5 floats.
#[no_mangle]
pub extern "C" fn pg_box() -> *const f32 {
    let pg = pg();
    pg.boxed = pg.goo.shown_box();
    pg.boxed.as_ptr()
}

/// The look's WGSL, spliced into the page's own shader by the page; the text at [`pg_text`].
#[no_mangle]
pub extern "C" fn pg_look() -> usize {
    give(engine::look::WGSL.to_string())
}

/// The uniforms now (the look's block, then the dot's: see `goo::Goo::uniforms`): a pointer to
/// [`pg_uniforms_len`] floats.
#[no_mangle]
pub extern "C" fn pg_uniforms() -> *const f32 {
    let pg = pg();
    pg.goo.uniforms(&pg.names, &mut pg.uniforms);
    pg.uniforms.as_ptr()
}

#[no_mangle]
pub extern "C" fn pg_uniforms_len() -> usize {
    pg().uniforms.len()
}

/// How many floats of the uniforms are the look's (the rest are the dot's).
#[no_mangle]
pub extern "C" fn pg_look_floats() -> usize {
    pg().names.len() * 4
}

/// Map `k` (0 flow, 1 dye, 2 surface, 3 sparkles, 4 text): its RGBA bytes, width and height.
#[no_mangle]
pub extern "C" fn pg_map(k: usize) -> *const u8 {
    pg().goo.maps[k.min(4)].rgba.as_ptr()
}

#[no_mangle]
pub extern "C" fn pg_map_w(k: usize) -> u32 {
    pg().goo.maps[k.min(4)].w
}

#[no_mangle]
pub extern "C" fn pg_map_h(k: usize) -> u32 {
    pg().goo.maps[k.min(4)].h
}
