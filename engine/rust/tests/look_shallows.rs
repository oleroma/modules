//! The liquid's depth as the look draws it (engine::look::goo, made from goo.look as the apps' shaders
//! are): the text's dip has one edge, never a second, and a dry spot shows only the film under it.

use engine::look::golden::{self, Map, Scene};
use engine::look::goo::Goo;
use engine::look::rt::{V2, V3, V4};
use std::path::Path;

const W: f32 = 256.0;
const H: f32 = 96.0;

/// A rounded box of liquid at rest over the picture, Oryx's look, and a text's zone: a row of
/// letters grown 3.5 px, its edge 1 px soft (Olex's Text settings 2026-12-17).
struct Box {
    v: Scene,
    maps: [Map; 4],
    shoal: f32,
}

impl Box {
    fn f(&self, k: &str) -> f32 {
        self.v.f(k)
    }
    fn f2(&self, k: &str) -> V2 {
        let v = self.v.n(k, 2);
        V2::new(v[0], v[1])
    }
    fn f3(&self, k: &str) -> V3 {
        let v = self.v.n(k, 3);
        V3::new(v[0], v[1], v[2])
    }
    fn f4(&self, k: &str) -> V4 {
        let v = self.v.n(k, 4);
        V4::new(v[0], v[1], v[2], v[3])
    }
    fn field(&self, p: V2) -> f32 {
        let (hx, hy, r) = (W / 2.0 - 4.0, H / 2.0 - 4.0, 30.0);
        let d = V2::new(
            (p.x - W / 2.0).abs() - hx + r,
            (p.y - H / 2.0).abs() - hy + r,
        );
        d.x.max(0.0).hypot(d.y.max(0.0)) + d.x.max(d.y).min(0.0) - r
    }
    /// The pixel at p over nothing, premultiplied.
    fn pixel(&self, p: V2) -> V4 {
        let da = self.field(p);
        let ac = self.cover(da, 0.0);
        let ce = V2::new(W / 2.0, H / 2.0);
        let r = H / 2.0 - 4.0;
        self.look(
            p,
            V4::default(),
            da,
            self.f4("shape.ca"),
            self.f("shape.pa"),
            1.0,
            self.f("shape.ia"),
            self.f("shape.sa"),
            self.f4("shape.ga"),
            ce,
            r,
            r,
            1.0,
            ac,
            10.0,
            ce,
            false,
        )
    }
    /// The pixel at p over black, its light (the channels' mean), 0..255.
    fn light(&self, p: V2) -> f32 {
        let o = self.pixel(p);
        (o.x + o.y + o.z).clamp(0.0, 3.0) / 3.0 * 255.0
    }
}

/// Letters as bars 6 × 12 px, 10 px apart, grown 3.5 px, full out to a margin 1 px past that and
/// easing off over Depth slope 0.31 of their radius (6 px).
fn zone(p: V2) -> f32 {
    let d = (0..12)
        .map(|k| {
            let q = V2::new(
                (p.x - (70.0 + k as f32 * 10.0)).abs() - 3.0,
                (p.y - H / 2.0).abs() - 6.0,
            );
            q.x.max(0.0).hypot(q.y.max(0.0)) + q.x.max(q.y).min(0.0)
        })
        .fold(f32::MAX, f32::min);
    engine::sdf::eased(d - 3.5 - 1.0, 0.31 * 6.0, 1.0)
}

macro_rules! uniforms {
    ($($name:ident: $t:ident),+ $(,)?) => {
        $(fn $name(&self) -> $t { uniforms!(@get self, stringify!($name), $t) })+
    };
    (@get $s:ident, $k:expr, f32) => { $s.f($k) };
    (@get $s:ident, $k:expr, V2) => { $s.f2($k) };
    (@get $s:ident, $k:expr, V3) => { $s.f3($k) };
    (@get $s:ident, $k:expr, V4) => { $s.f4($k) };
}

impl Goo for Box {
    uniforms!(lightCol: V4, lamp: V4, emitCol: V3, cloud: f32, clr: f32, thk: V2, lqG: V4, glw: V4, edgeN: V2, gelM: V2,
        skinK: V2, surf: V4, surfF: V2, surfM: V3, surfK: V2, surfD: V4, surfW: V4, flowK: V3, flowS: V3,
        flowAge: f32, flake: V3, liqK: V2, hgtK: V2, fullness: f32, fxA: V2, fxB: f32, fxF: V2, glowOver: f32);
    fn flowN2(&self) -> V2 {
        V2::new(self.f("cells"), self.f("cells"))
    }
    fn reach2(&self) -> V2 {
        V2::new(self.flowS().z, self.flowS().z)
    }
    fn gridAt(&self, q: V2) -> V2 {
        let (n, r) = (self.f("cells"), self.flowS().z);
        let g = (q + r) * (0.5 * n / r) + 1.0;
        V2::new(g.x.clamp(0.5, n + 1.5), g.y.clamp(0.5, n + 1.5))
    }
    fn cellR(&self) -> f32 {
        2.0 * self.flowS().z / self.f("cells").max(1.0)
    }
    fn glintN2(&self) -> V2 {
        V2::new(128.0, 128.0)
    }
    fn glintCell(&self) -> f32 {
        2.0 * self.flowS().z / 128.0
    }
    fn liqAt(&self, g: V2) -> V4 {
        self.maps[0].eval(g)
    }
    fn inkAt(&self, g: V2) -> V4 {
        self.maps[1].eval(g)
    }
    fn hgtAt(&self, g: V2) -> V4 {
        self.maps[2].eval(g)
    }
    fn glintAt(&self, c: V2) -> V4 {
        self.maps[3].texel(c.x as i64, c.y as i64)
    }
    fn accentTaps(&self, p: V2, e: f32, _r: f32) -> V4 {
        let f = |x: f32, y: f32| self.field(p + V2::new(x, y));
        V4::new(f(e, 0.0), f(-e, 0.0), f(0.0, e), f(0.0, -e))
    }
    fn mapsOn(&self) -> bool {
        true
    }
    fn shoal(&self) -> f32 {
        self.shoal
    }
    fn film(&self) -> V4 {
        self.f4("film")
    }
    fn iri(&self) -> V4 {
        self.f4("iri")
    }
    fn iriV(&self) -> V4 {
        self.f4("iriV")
    }
    fn wdy(&self) -> f32 {
        self.f("wdy")
    }
    fn shoalAt(&self, p: V2) -> f32 {
        zone(p)
    }
}

/// Oryx's look with Olex's Text settings, at rest, its liquid magenta.
fn oryx(shoal: f32) -> Box {
    look_with("oryx-win", shoal, &[])
}

/// App `app`'s look, its text as Olex's Text settings have it, at rest, its liquid magenta, with
/// `set` besides.
fn look_with(app: &str, shoal: f32, set: &[(&str, f32)]) -> Box {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/look/scenes.txt");
    let mut v = golden::scenes(&std::fs::read_to_string(spec).unwrap()).remove(0);
    let mut host = engine::host::Host::default();
    host.vals = engine::host::profile::values(app).expect("the app's profile");
    host.gpu = true;
    let text = [
        ("shallow", 0.0),
        ("shallow_merge", 0.0),
        ("shallow_margin", 4.5),
        ("shallow_soft", 0.31),
        ("liquid_hue", 300.0),
        ("liquid_saturation", 1.0),
    ];
    for &(k, x) in text.iter().chain(set) {
        assert!(host.set(k, x), "{k}");
    }
    let b = engine::host::Shape {
        cx: W / 2.0,
        cy: H / 2.0,
        hx: W / 2.0 - 4.0,
        hy: H / 2.0 - 4.0,
        rc: 30.0,
    };
    for _ in 0..10 {
        host.step(1.0 / 60.0, &b, None);
    }
    let names = engine::look::wgsl_uniforms();
    let mut out = Vec::new();
    let at = engine::host::Shown {
        x: b.cx,
        y: b.cy,
        pointer: None,
    };
    host.uniforms(&names, &b, &at, &mut out);
    for (k, n) in names.iter().enumerate() {
        v.vals.insert(n.to_string(), out[k * 4..k * 4 + 4].to_vec());
    }
    // The grid reaches 2.6 radii each way, as the golden scenes' does (the chip tells the app its own).
    v.vals.get_mut("flowS").unwrap()[2] = 2.6;
    let body = host.body();
    v.vals.insert(
        "shape.ca".into(),
        vec![body[0], body[1], body[2], host.dye()],
    );
    // The liquid at rest: still, magenta dye, its surface level at the rest depth; no sparkles.
    let n = v.f("cells") as usize + 2;
    let flat = |c: [u8; 4]| Map {
        w: n,
        h: n,
        px: vec![c; n * n],
    };
    let maps = [
        flat([128, 128, 0, 255]),
        flat([150, 30, 120, 180]),
        flat([128, 128, 160, 255]),
        Map {
            w: 128,
            h: 128,
            px: vec![[0; 4]; 128 * 128],
        },
    ];
    Box { v, maps, shoal }
}

#[test]
fn the_texts_dip_has_one_edge_its_dry_land_drawn_as_its_thinnest_water() {
    // Olex 2026-12-17, Oryx build 282 and 283: "same double depth problem swipely had", "banding",
    // "SAME": round the letters a dark line, then a brighter band inside it. The look drew the
    // water thinning to a film toward the zone, then the dry land past it at full depth again.
    // At Text depth 0, the dip as Swipely's icons' (`sdf::shoal`), down from the open water across
    // the zone's edge and into it, the light only falls: once at its least it never rises again.
    let look = oryx(engine::sdf::shoal(0.0));
    for x in [72.5f32, 95.5, 140.5] {
        let col: Vec<f32> = (20..48)
            .map(|y| look.light(V2::new(x, y as f32 + 0.5)))
            .collect();
        let (least, at) =
            col.iter().enumerate().fold(
                (f32::MAX, 0),
                |(m, i), (k, &v)| if v < m { (v, k) } else { (m, i) },
            );
        let after = col[at..].iter().copied().fold(f32::MIN, f32::max);
        assert!(
            after - least < 1.0,
            "x {x}: a brighter band inside the edge: {least:.1} then {after:.1} ({col:.0?})"
        );
    }
}

#[test]
fn ink_in_the_cells_under_a_zone_at_depth_0_never_shows() {
    // Olex 2026-12-17, Goo lab: "its still broken, it looks glitched out": ink held in the cells
    // under the text at Depth 0, where the floor leaves no water, drew as the grid's squares. Under
    // the zone's full depth, a cell with ink and one without draw the same.
    let mut look = oryx(engine::sdf::shoal(0.0));
    let n = look.maps[1].w;
    let inked = |look: &mut Box, checker: bool| {
        for (k, px) in look.maps[1].px.iter_mut().enumerate() {
            let (x, y) = (k % n, k / n);
            *px = if checker && (x + y) % 2 == 0 {
                [150, 30, 120, 180]
            } else {
                [0; 4]
            };
        }
    };
    let under: Vec<V2> = (0..280)
        .flat_map(|x| [H / 2.0 + 0.5, H / 2.0 + 3.5].map(|y| V2::new(60.25 + 0.5 * x as f32, y)))
        .filter(|&p| zone(p) >= 0.999)
        .collect();
    assert!(
        under.len() > 100,
        "the zone's full depth: {} px",
        under.len()
    );
    inked(&mut look, false);
    let clear: Vec<f32> = under.iter().map(|&p| look.light(p)).collect();
    inked(&mut look, true);
    for (p, was) in under.iter().zip(clear) {
        let now = look.light(*p);
        assert!(
            (now - was).abs() < 1.0,
            "({}, {}): {now:.1} with ink in the cells, {was:.1} without",
            p.x,
            p.y
        );
    }
}

/// Every cell of the height map this deep (blue; 64 dry, 160 even), the slope flat, and the liquid
/// full of solid ink, its skin dark.
fn full_of_ink(look: &mut Box, blue: u8) {
    // (The scene's own skin glow, off.)
    look.v.vals.insert("shape.sa".into(), vec![0.0]);
    look.v.vals.insert("shape.ia".into(), vec![0.0]);
    look.maps[2].px.fill([128, 128, blue, 255]);
    look.maps[1].px.fill([200, 30, 160, 255]);
}

/// No light but the room's: nothing mirrored, no skin glow, no glow from the liquid.
const UNLIT: [(&str, f32); 5] = [
    ("lamp", 0.0),
    ("ambient", 100.0),
    ("glow", 0.0),
    ("glow_liquid", 0.0),
    ("sparkles", 0.0),
];
/// Flow clearness off: with it on, dry liquid keeps its least tint.
const DRY: (&str, f32) = ("flow_clear", 0.0);
const APPS: [&str; 2] = ["swipely", "oryx-win"];

fn near(a: V4, b: [f32; 4], off: f32) -> bool {
    [a.x, a.y, a.z, a.w]
        .iter()
        .zip(b)
        .all(|(a, b)| (a - b).abs() < off)
}

#[test]
fn a_dry_spot_is_clear_at_any_dye_and_shows_the_film_alone() {
    // Olex's Swipely, 2026-12-27: "the goo's shell to be a thin film": where the liquid's depth
    // is 0 you see only the film in its own colour, or straight through it. Depth stopped at 0.04
    // of the even one, so a dry spot kept some colour.
    let p = V2::new(W / 2.0 + 0.5, 12.5);
    for app in APPS {
        for clear in [0.0, 3.0] {
            let dry = |film: f32| {
                let mut set = UNLIT.to_vec();
                set.extend([
                    ("liquid_dye", 100.0),
                    ("clear_thin", clear),
                    DRY,
                    ("film_opacity", film),
                    ("film_hue", 120.0),
                    ("film_saturation", 1.0),
                    ("film_brightness", 0.5),
                ]);
                let mut look = look_with(app, 0.0, &set);
                full_of_ink(&mut look, 64);
                look.pixel(p)
            };
            let none = dry(0.0);
            assert!(near(none, [0.0; 4], 0.001), "{app}: {none:?}");
            let solid = dry(100.0);
            assert!(near(solid, [0.0, 0.5, 0.0, 1.0], 0.003), "{app}: {solid:?}");
            let half = dry(50.0);
            assert!(near(half, [0.0, 0.25, 0.0, 0.5], 0.003), "{app}: {half:?}");
        }
    }
}

#[test]
fn a_dry_spot_gives_off_no_light_even_where_glow_does_not_follow_depth() {
    let mut set = UNLIT.to_vec();
    set.extend([("glow_liquid", 2.0), ("glow_depth", 0.0), DRY]);
    let mut look = look_with("oryx-win", 0.0, &set);
    // (The flow map's blue is how much the liquids glow, a quarter.)
    look.maps[0].px.fill([128, 128, 127, 255]);
    let p = V2::new(W / 2.0 + 0.5, 12.5);
    full_of_ink(&mut look, 160);
    assert!(look.light(p) > 20.0, "it glows: {}", look.light(p));
    full_of_ink(&mut look, 64);
    let o = look.pixel(p);
    assert!(near(o, [0.0; 4], 0.001), "{o:?}");
}

#[test]
fn the_film_lies_under_the_liquid_and_never_widens_the_edge() {
    for app in APPS {
        let with = |film: f32, blue: u8| {
            let mut set = UNLIT.to_vec();
            set.extend([
                ("liquid_dye", 60.0),
                ("film_opacity", film),
                ("film_hue", 120.0),
                ("film_saturation", 1.0),
            ]);
            let mut look = look_with(app, 0.0, &set);
            full_of_ink(&mut look, blue);
            look
        };
        let p = V2::new(W / 2.0 + 0.5, 12.5);
        for blue in [64, 90, 160, 255] {
            // liquid + film x (1 - the liquid's opacity)
            let (bare, over) = (with(0.0, blue).pixel(p), with(80.0, blue).pixel(p));
            let film = 0.8 * (1.0 - bare.w);
            let want = [bare.x, bare.y + film, bare.z, bare.w + film];
            assert!(near(over, want, 0.003), "{app} {blue}: {over:?}, {want:?}");
        }
        // On the outline, half in the pixel: half covered by the two together.
        let edge = with(100.0, 200).pixel(V2::new(W / 2.0, 4.0));
        assert!((edge.w - 0.5).abs() < 0.01, "{app}: {edge:?}");
    }
}

#[test]
fn a_wave_beside_a_zone_at_depth_0_leaves_it_dry_and_a_shallow_one_keeps_the_inks_colour() {
    let zoned = |depth: f32, blue: u8| {
        let mut set = UNLIT.to_vec();
        set.push(("liquid_dye", 60.0));
        let mut look = look_with("swipely", engine::sdf::shoal(depth), &set);
        full_of_ink(&mut look, blue);
        look.pixel(V2::new(72.5, H / 2.0))
    };
    let heaped = zoned(0.0, 255);
    assert!(near(heaped, [0.0; 4], 0.001), "{heaped:?}");
    // The liquid's own colour is magenta (red as strong as blue); this ink is red over blue. Over
    // a half deep zone it is thinner, never mixed with the liquid's own colour.
    let (deep, shallow) = (zoned(1.0, 160), zoned(0.5, 160));
    assert!(shallow.w < deep.w, "{shallow:?} {deep:?}");
    for o in [deep, shallow] {
        assert!((o.z / o.x - 160.0 / 200.0).abs() < 0.02, "{o:?}");
    }
}

#[test]
fn a_dry_spot_has_no_surface_for_the_lamp_to_light() {
    // The first film pictures (2026-12-27): faint marks on the film over an icon at Depth 0, the
    // slope of liquid that isn't there.
    let mut set = UNLIT.to_vec();
    set.extend([("lamp", 100.0), ("film_opacity", 100.0)]);
    let p = V2::new(W / 2.0 + 0.5, H / 2.0 + 0.5);
    let sloped = |rg: [u8; 2], blue: u8| {
        let mut look = look_with("swipely", 0.0, &set);
        full_of_ink(&mut look, blue);
        look.maps[2].px.fill([rg[0], rg[1], blue, 255]);
        look.light(p)
    };
    let (still, steep) = ([128, 128], [40, 30]);
    assert!((sloped(still, 160) - sloped(steep, 160)).abs() > 5.0);
    let (a, b) = (sloped(still, 64), sloped(steep, 64));
    assert!((a - b).abs() < 0.1, "{a} {b}");
}

#[test]
fn flow_clearness_holds_its_least_tint_where_the_water_runs_out() {
    // Olex's test page on a dark background (2026-12-27), Oryx's look: a clear ring beside the icon,
    // where the calm water, already at the least Flow clearness leaves it, ran on down to none. From
    // dry to a twentieth of the depth the look doesn't change, and at Flow clearness 0 dry is clear.
    let p = V2::new(W / 2.0 + 0.5, H / 2.0 + 0.5);
    let solid = |clear: f32| -> Vec<f32> {
        let mut look = look_with("oryx-win", 0.0, &[("flow_clear", clear)]);
        look.v.vals.insert("shape.sa".into(), vec![0.0]);
        look.maps[0].px.fill([128, 128, 80, 0]);
        (64..=68u8)
            .map(|blue| {
                look.maps[2].px.fill([128, 128, blue, 255]);
                look.pixel(p).w * 255.0
            })
            .collect()
    };
    let calm = solid(-1.0);
    assert!(calm[0] > 5.0, "{calm:.1?}");
    assert!(calm.iter().all(|a| (a - calm[0]).abs() < 0.5), "{calm:.1?}");
    // It grows with the setting, from none.
    let some = [0.0, -0.001, -0.1, -1.0].map(|c| solid(c)[0]);
    assert!(some[0] < 0.001 && some[1] < 2.0, "{some:.2?}");
    assert!(some.windows(2).all(|w| w[0] < w[1]), "{some:.2?}");
}

/// The CIE's 1931 eye (Wyman's fit) in linear sRGB at each of these wavelengths under D65, white 1.
fn eye() -> Vec<(f32, [f32; 3])> {
    const D65: [f32; 31] = [
        82.75, 91.49, 93.43, 86.68, 104.87, 117.01, 117.81, 114.86, 115.92, 108.81, 109.35, 107.80,
        104.79, 107.69, 104.41, 104.05, 100.0, 96.33, 95.79, 88.69, 90.01, 89.60, 87.70, 83.29,
        83.70, 80.03, 80.21, 82.28, 78.28, 69.72, 71.61,
    ];
    let lobe = |l: f32, m: f32, a: f32, b: f32| {
        (-0.5 * ((l - m) * if l < m { a } else { b }).powi(2)).exp()
    };
    let mut eye: Vec<(f32, [f32; 3])> = (0..=150)
        .map(|k| {
            let l = 400.0 + 2.0 * k as f32;
            let (i, f) = (k / 5, (k % 5) as f32 / 5.0);
            let sun = D65[i] + (D65[(i + 1).min(30)] - D65[i]) * f;
            let x = 1.056 * lobe(l, 599.8, 0.0264, 0.0323) + 0.362 * lobe(l, 442.0, 0.0624, 0.0374)
                - 0.065 * lobe(l, 501.1, 0.049, 0.0382);
            let y = 0.821 * lobe(l, 568.8, 0.0213, 0.0247) + 0.286 * lobe(l, 530.9, 0.0613, 0.0322);
            let z = 1.217 * lobe(l, 437.0, 0.0845, 0.0278) + 0.681 * lobe(l, 459.0, 0.0385, 0.0725);
            let rgb = [
                3.2406 * x - 1.5372 * y - 0.4986 * z,
                -0.9689 * x + 1.8758 * y + 0.0415 * z,
                0.0557 * x - 0.2040 * y + 1.0570 * z,
            ];
            (l, rgb.map(|c| c * sun))
        })
        .collect();
    for c in 0..3 {
        let white: f32 = eye.iter().map(|(_, v)| v[c]).sum();
        eye.iter_mut().for_each(|(_, v)| v[c] /= white);
    }
    eye
}

#[test]
fn the_thin_films_colours_are_the_whole_spectrums() {
    let (look, eye) = (oryx(0.0), eye());
    for (n, off) in [(1.33f32, 0.04), (2.0, 0.04)] {
        let f = ((n - 1.0) / (n + 1.0)).powi(2);
        let real = |nm: f32| {
            let mut sum = [0.0f32; 3];
            for (l, v) in &eye {
                let s = (std::f32::consts::TAU * n * nm / l).sin().powi(2);
                let r = 4.0 * f * s / ((1.0 - f).powi(2) + 4.0 * f * s);
                (0..3).for_each(|c| sum[c] += v[c] * r);
            }
            sum
        };
        let most = 4.0 * f / (1.0 + f).powi(2);
        for k in 0..=300 {
            let nm = 5.0 * k as f32;
            let (is, was) = (look.filmShine(nm, n, 1.0), real(nm));
            for (is, was) in [is.x, is.y, is.z].iter().zip(was) {
                // (A colour no screen can show is cut off at 0.)
                let gone = (is - was.max(0.0)).abs() / most;
                assert!(gone < off, "index {n}, {nm} nm: {is} for {was}");
            }
        }
    }
}

#[test]
fn a_thin_film_shows_by_its_thickness_and_only_with_its_light() {
    let p = V2::new(W / 2.0 + 0.5, 30.5);
    for app in APPS {
        let with = |light: f32, nm: f32, stretch: f32, drain: f32, blue: u8, shear: u8| {
            let mut set = UNLIT.to_vec();
            set.extend([
                DRY,
                ("liquid_dye", 0.0),
                ("clear_thin", 0.0),
                ("iri_light", light),
                ("iri_thickness", nm),
                ("iri_depth", 100.0),
                ("iri_stretch", stretch),
                ("iri_drain", drain),
            ]);
            let mut look = look_with(app, 0.0, &set);
            full_of_ink(&mut look, blue);
            look.maps[1].px.fill([0; 4]);
            look.maps[0].px.fill([128, 128, 0, shear]);
            look
        };
        let same = |a: &Box, b: &Box| {
            let b = b.pixel(p);
            near(a.pixel(p), [b.x, b.y, b.z, b.w], 0.01)
        };
        let none = with(0.0, 450.0, 0.0, 0.0, 160, 0);
        let film = with(8.0, 450.0, 0.0, 0.0, 160, 0);
        assert!(!same(&film, &none), "{app}: the film shows");
        // Dry, or no thickness: no film.
        assert!(same(
            &with(8.0, 450.0, 0.0, 0.0, 64, 0),
            &with(0.0, 450.0, 0.0, 0.0, 64, 0)
        ));
        assert!(same(&with(8.0, 0.0, 0.0, 0.0, 160, 0), &none));
        // Stirred water (its shear STIR_MOST / 4 = FLOW_SHEAR) at Stretching 1 is a film half as thick.
        let (stirred, half) = (
            with(8.0, 450.0, 1.0, 0.0, 160, 127),
            with(8.0, 225.0, 0.0, 0.0, 160, 0),
        );
        assert!(same(&stirred, &half), "{app}");
        assert!(!same(&stirred, &film), "{app}");
        // Drained, the top isn't the bottom's colour; undrained at one height off the middle it is thinner.
        assert!(!same(&with(8.0, 450.0, 0.0, 80.0, 160, 0), &film), "{app}");
    }
}
