//! The look's golden pictures (engine/spec/look): each scene in scenes.txt drawn by the look's Rust
//! (engine::look::goo, made from goo.look as the apps' AGSL and HLSL are) on a round dot, against the
//! picture in <scene>.png, to within 2 of 255 a channel. The phone and the PC draw the same scenes
//! with their shaders and compare them with the same pictures.
//! `LOOK_BLESS=1 cargo test --test look_golden` draws the pictures anew (after a change to the look
//! that is meant to change them).

use engine::blocks::shape::Shape;
use engine::look::dome;
use engine::look::golden::{self, png, Map, Scene, SIZE};
use engine::look::goo::Goo;
use engine::look::rt::{V2, V3, V4};
use std::path::{Path, PathBuf};

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/look")
}

/// A round dot: the scene's values, its maps, and its shape (a circle, shape.r px, in the middle),
/// or a rounded square as wide with its dome.
struct Dot {
    v: Scene,
    maps: [Map; 4],
    square: Option<Map>,
}

/// A rounded square's corners, of its half width (Swipely's Rounded square).
const CORNER: f32 = 0.6;

impl Dot {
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
    fn middle(&self) -> V2 {
        V2::new(SIZE as f32 / 2.0, SIZE as f32 / 2.0)
    }
    fn field(&self, p: V2) -> f32 {
        let d = p - self.middle();
        let r = self.f("shape.r");
        if self.square.is_none() {
            return (d.x * d.x + d.y * d.y).sqrt() - r;
        }
        Shape::Box {
            hx: r,
            hy: r,
            round: CORNER * r,
        }
        .sd(d.x, d.y)
    }
    /// How deep p is under its dome: a circle's distance, and the square's from its map.
    fn depth(&self, p: V2) -> f32 {
        let Some(map) = &self.square else {
            return self.field(p);
        };
        let r = self.f("shape.r");
        let half = V2::new(map.w as f32 / 2.0, map.h as f32 / 2.0);
        let g = (p - self.middle()) * (dome::CELLS / r) + half;
        self.domeDepth(self.field(p), self.domeHeight(map.eval(g)), r)
    }
    /// The pixel at p, as the dot's main hands it to look: straight colour, 0..1.
    fn pixel(&self, p: V2) -> V4 {
        let ac = self.cover(self.field(p), 0.0);
        let r = self.f("shape.r");
        let ce = self.middle();
        let o = self.look(
            p,
            V4::default(),
            self.depth(p),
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
        );
        if o.w <= 0.0 {
            return V4::default();
        }
        let c = |v: f32| (v / o.w).clamp(0.0, 1.0);
        V4::new(c(o.x), c(o.y), c(o.z), o.w.clamp(0.0, 1.0))
    }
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

impl Goo for Dot {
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
        let f = |x: f32, y: f32| self.depth(p + V2::new(x, y));
        V4::new(f(e, 0.0), f(-e, 0.0), f(0.0, e), f(0.0, -e))
    }
    fn mapsOn(&self) -> bool {
        true
    }
    // Optional: 0 unless a scene sets it.
    fn wdy(&self) -> f32 {
        self.v.vals.get("wdy").map_or(0.0, |v| v[0])
    }
}

fn draw(v: Scene) -> Vec<u8> {
    let maps = golden::maps(v.f("cells") as usize, v.f("maps.seed") as u32);
    let dot = Dot {
        v,
        maps,
        square: None,
    };
    let mut out = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let c = dot.pixel(V2::new(x as f32 + 0.5, y as f32 + 0.5));
            for ch in [c.x, c.y, c.z, c.w] {
                out.push((ch * 255.0 + 0.5) as u8);
            }
        }
    }
    out
}

fn scenes() -> Vec<Scene> {
    golden::scenes(&std::fs::read_to_string(spec().join("scenes.txt")).unwrap())
}

/// The worst channel's difference, and how many pixels differ by more than 2.
fn compare(got: &[u8], want: &[u8]) -> (i32, usize) {
    assert_eq!(got.len(), want.len(), "the pictures' sizes differ");
    let worst = got
        .iter()
        .zip(want)
        .map(|(a, b)| (*a as i32 - *b as i32).abs())
        .max()
        .unwrap_or(0);
    let off = got
        .chunks(4)
        .zip(want.chunks(4))
        .filter(|(a, b)| {
            a.iter()
                .zip(*b)
                .any(|(x, y)| (*x as i32 - *y as i32).abs() > 2)
        })
        .count();
    (worst, off)
}

/// Colour times alpha, rounded, alpha kept.
fn premul(v: &[u8]) -> Vec<u8> {
    v.chunks(4)
        .flat_map(|p| {
            let a = p[3] as u32;
            let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            [m(p[0]), m(p[1]), m(p[2]), p[3]]
        })
        .collect()
}

/// Where an app's picture is off, for finding why: a map of 8×8 blocks ('.' within 2/255, 'o' within
/// 8, 'O' within 24, '#' more), how many off pixels differ in their alpha, and the worst pixel.
fn where_off(got: &[u8], want: &[u8]) -> String {
    let d = |i: usize| -> i32 {
        (0..4)
            .map(|c| (got[i * 4 + c] as i32 - want[i * 4 + c] as i32).abs())
            .max()
            .unwrap()
    };
    let mut map = String::new();
    for by in 0..SIZE / 8 {
        map.push_str("    ");
        for bx in 0..SIZE / 8 {
            let m = (0..64)
                .map(|k| d((by * 8 + k / 8) * SIZE + bx * 8 + k % 8))
                .max()
                .unwrap();
            map.push(match m {
                0..=2 => '.',
                3..=8 => 'o',
                9..=24 => 'O',
                _ => '#',
            });
        }
        map.push('\n');
    }
    let alpha = (0..SIZE * SIZE)
        .filter(|&i| d(i) > 2 && (got[i * 4 + 3] as i32 - want[i * 4 + 3] as i32).abs() > 2)
        .count();
    let w = (0..SIZE * SIZE).max_by_key(|&i| d(i)).unwrap();
    format!(
        "{map}    {alpha} off pixels differ in alpha; worst at ({}, {}): app {:?}, golden {:?}",
        w % SIZE,
        w / SIZE,
        &got[w * 4..w * 4 + 4],
        &want[w * 4..w * 4 + 4]
    )
}

#[test]
fn the_look_draws_its_golden_pictures() {
    let bless = std::env::var("LOOK_BLESS").is_ok_and(|v| v == "1");
    let mut bad = Vec::new();
    for v in scenes() {
        let name = v.name.clone();
        let got = draw(v);
        let path = spec().join(format!("{name}.png"));
        if bless {
            std::fs::write(&path, png::encode(SIZE, SIZE, &got)).unwrap();
            continue;
        }
        let want = png::decode(
            &std::fs::read(&path)
                .unwrap_or_else(|_| panic!("no {name}.png: LOOK_BLESS=1 draws it")),
        );
        let lit = got.chunks(4).filter(|p| p[3] > 0).count();
        assert!(
            lit > SIZE * SIZE / 3,
            "{name}: the dot is hardly drawn ({lit} pixels)"
        );
        let (worst, off) = compare(&got, &want);
        if worst > 2 {
            bad.push(format!(
                "{name}: {off} pixels off, a channel by {worst} of 255"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// An app's pictures (`LOOK_CHECK=<folder>` of `<scene>.png`, drawn by its shader) against the
/// golden ones. Skipped without LOOK_CHECK.
#[test]
fn an_apps_pictures_match_the_golden_ones() {
    let Ok(dir) = std::env::var("LOOK_CHECK") else {
        return;
    };
    // LOOK_AGAINST=<another app's dir>: compare the two apps with each other instead.
    let against = std::env::var("LOOK_AGAINST").ok();
    let mut lines = Vec::new();
    let mut ok = true;
    for v in scenes() {
        let want_dir = against.as_ref().map_or(spec(), PathBuf::from);
        let want = png::decode(&std::fs::read(want_dir.join(format!("{}.png", v.name))).unwrap());
        let Ok(file) = std::fs::read(Path::new(&dir).join(format!("{}.png", v.name))) else {
            lines.push(format!("{}: missing", v.name));
            ok = false;
            continue;
        };
        // As seen: colour times alpha. An app's bitmap keeps that, so a faint pixel's own colour
        // can't come back exactly (at alpha 7/255 it moves in steps of 36).
        let got = premul(&png::decode(&file));
        let want = premul(&want);
        let (worst, off) = compare(&got, &want);
        let over = |t: i32| {
            got.chunks(4)
                .zip(want.chunks(4))
                .filter(|(a, b)| {
                    a.iter()
                        .zip(*b)
                        .any(|(x, y)| (*x as i32 - *y as i32).abs() > t)
                })
                .count()
        };
        // SPEC.md: graphics chips round a little differently, so a few pixels may be off.
        let n = SIZE * SIZE;
        let fine = off * 100 <= n * 3 && over(8) * 200 <= n && over(24) * 1000 <= n && worst <= 64;
        ok &= fine;
        lines.push(format!(
            "{}: {} worst {worst}/255, {off} of {n} pixels off by more than 2 (by more than 8: {}, 24: {})",
            v.name,
            if fine { "ok," } else { "NOT OK," },
            over(8),
            over(24)
        ));
        if worst > 2 {
            lines.push(where_off(&got, &want));
        }
    }
    println!("look check of {dir}:\n{}", lines.join("\n"));
    assert!(ok, "{}", lines.join("\n"));
}

/// The base scene's dot over a liquid of even depth, evenly dyed, with no sparkles, its flow as `flow` gives it at
/// each cell (the place from the middle, radii; radii a second).
fn dot_over(flow: impl Fn(f32, f32) -> (f32, f32)) -> Dot {
    let v = scenes().remove(0);
    let cells = v.f("cells") as usize;
    let cell = 2.0 * v.n("flowS", 3)[2] / cells as f32;
    let n = cells + 2;
    let byte = |s: f32| (128.0 + s / 6.0 * 127.0).round().clamp(0.0, 255.0) as u8;
    let mut maps = golden::maps(cells, 1);
    for (k, map) in maps.iter_mut().enumerate() {
        for (i, px) in map.px.iter_mut().enumerate() {
            let at = |c: usize| (c as f32 - 0.5 * n as f32 + 0.5) * cell;
            let (x, y) = flow(at(i % n), at(i / n));
            *px = match k {
                0 => [byte(x), byte(y), 0, 255],
                2 => [128, 128, 159, 255],
                1 => [40, 90, 160, 200],
                _ => [0; 4],
            };
        }
    }
    Dot {
        v,
        maps,
        square: None,
    }
}

#[test]
fn a_squares_light_has_no_crease_along_its_diagonals() {
    // Olex 2026-12-24, Swipely's small goo: "in corners light is a bit darker than on straight
    // edges and it creates cross". The dome stood as high as the nearest edge is far, which folds
    // along a square's diagonals: on this ring the brightness turned by 4.8 of 255 within 3 degrees.
    const RING: f32 = 0.6;
    const TURN: f32 = 1.5;
    let mut dot = dot_over(|_, _| (0.0, 0.0));
    for (k, v) in [
        ("lightCol", vec![1.0, 1.0, 1.0, 1.0]),
        ("lamp", vec![-0.45043, -0.60057, 0.66063, 1.0]),
        ("gelM", vec![0.5, 0.1]),
        ("lqG", vec![0.0, 0.005, 1.0, 0.0]),
        ("clr", vec![0.0]),
        ("skinK", vec![0.0, 0.0]),
        ("flowS", vec![0.0, 1.21, 2.6]),
        ("shape.ia", vec![0.0]),
        ("shape.sa", vec![0.0]),
    ] {
        dot.v.vals.insert(k.to_string(), v);
    }
    let (w, h, bytes) = dome::of_box(1.0, 1.0, CORNER);
    let px = bytes.chunks(4).map(|p| p.try_into().unwrap()).collect();
    dot.square = Some(Map { w, h, px });
    let r = RING * dot.f("shape.r");
    let light = |degrees: f32| {
        let a = degrees.to_radians();
        let c = dot.pixel(dot.middle() + V2::new(a.cos() * r, a.sin() * r));
        255.0 * c.w * (c.x + c.y + c.z) / 3.0
    };
    let crease = (0..360)
        .map(|a| a as f32)
        .map(|a| (light(a - TURN) + light(a + TURN) - 2.0 * light(a)).abs())
        .fold(0.0, f32::max);
    assert!(crease < 1.0, "a crease of {crease} of 255");
}

/// A swirl about the middle: its core, `SWIRL_CORE` radii wide, turning as one piece, `SWIRL_FAST`
/// radii a second at its edge, and slower the farther out past it.
const SWIRL_CORE: f32 = 0.39;
const SWIRL_FAST: f32 = 3.0;
fn swirl(x: f32, y: f32) -> (f32, f32) {
    let r = x.hypot(y);
    let turn = SWIRL_FAST / SWIRL_CORE * (SWIRL_CORE / r.max(SWIRL_CORE)).powi(2);
    (-y * turn, x * turn)
}

#[test]
fn the_middle_of_a_swirl_is_not_lit_as_stirred() {
    // Olex 2026-12-13: bright dots at the middle of swirls, lasting as long as the swirls did,
    // on a black background where the dip there should read darker. Flow glow and Flow
    // clearness measured how hard the liquid is stirred by all of the flow's change from place
    // to place, its plain turning too, and that peaks at a swirl's very middle (0.49 here, the
    // ring round it 0.30), which so lit up 2.3 times and lost its clearness. A swirl's middle
    // only spins: nothing there slides past anything. Now only the shear counts (the middle
    // 0.08, from the flow's speed a cell off; lit 1.05 times still liquid's light, the edge
    // 1.31).
    let still = dot_over(|_, _| (0.0, 0.0));
    let swirled = dot_over(swirl);
    let middle = swirled.gridAt(V2::new(0.0, 0.0));
    let edge = swirled.gridAt(V2::new(1.5 * SWIRL_CORE, 0.0));
    let (core, ring) = (swirled.flowStirAt(middle), swirled.flowStirAt(edge));
    assert!(
        core < 0.1 && ring > 3.0 * core,
        "stirred {core} at the swirl's middle, {ring} at its edge"
    );
    let light = |dot: &Dot, off: f32| {
        let c = dot.pixel(dot.middle() + V2::new(off * dot.f("shape.r"), 0.0));
        (0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z) * c.w
    };
    let lit = |off: f32| light(&swirled, off) / light(&still, off);
    let (core, ring) = (lit(0.0), lit(1.5 * SWIRL_CORE));
    assert!(
        core < 1.5 && ring > 1.2 * core,
        "against still liquid the swirl's middle is {core} times as bright, its edge {ring}"
    );
}

/// The base scene's still dot with the chip liquid's maps (wdy), the water's liquids mixed to
/// sRGB colour `colour` holding `dye` of dye (0 clear water, 1 full ink) everywhere, glowing
/// `glow` for its dye. Its colour at the middle, premultiplied.
fn mixed(colour: [f32; 3], dye: f32, glow: f32) -> V4 {
    let mut dot = dot_over(|_, _| (0.0, 0.0));
    let b = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    for px in dot.maps[1].px.iter_mut() {
        *px = [
            b(colour[0] * dye),
            b(colour[1] * dye),
            b(colour[2] * dye),
            b(dye),
        ];
    }
    for px in dot.maps[0].px.iter_mut() {
        px[2] = b((glow / 4.0f32).sqrt());
    }
    dot.v.vals.insert("wdy".into(), vec![1.0]);
    dot.v
        .vals
        .insert("shape.ca".into(), vec![0.9, 0.3, 0.8, 0.46]);
    dot.pixel(dot.middle())
}

#[test]
fn two_liquids_mix_as_a_straight_blend_without_a_seam() {
    // Olex 2026-12-14: liquids dyed 0 (clear water) to 100 (full ink), mixed clean (his choice:
    // a straight blend, no muddy dye mixing). Where a liquid's cells meet another's, the look
    // reads every channel of the colour between the two liquids' own, and the dye between theirs:
    // no darker rim where they meet. Clear water beside ink dilutes it, its colour kept.
    for (a, b) in [
        (([0.1, 0.8, 0.9], 0.7), ([0.95, 0.6, 0.1], 0.85)),
        (([0.1, 0.8, 0.9], 0.7), ([1.0, 1.0, 1.0], 0.0)),
    ] {
        let mut dot = dot_over(|_, _| (0.0, 0.0));
        let w = dot.maps[1].w;
        let px = |c: ([f32; 3], f32)| {
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            [q(c.0[0] * c.1), q(c.0[1] * c.1), q(c.0[2] * c.1), q(c.1)]
        };
        for (i, p) in dot.maps[1].px.iter_mut().enumerate() {
            *p = if i % w < w / 2 { px(a) } else { px(b) };
        }
        dot.v.vals.insert("wdy".into(), vec![1.0]);
        let mid = (w / 2) as f32;
        let none = V3::new(0.5, 0.5, 0.5);
        let y = dot.maps[1].h as f32 / 2.0;
        for k in 0..=40 {
            let g = V2::new(mid - 4.0 + k as f32 * 0.2, y);
            let m = dot.liquidsAt(g, none);
            assert!(
                m.w >= a.1.min(b.1) - 0.01 && m.w <= a.1.max(b.1) + 0.01,
                "the dye where they meet is {}, outside {}..{}",
                m.w,
                a.1,
                b.1
            );
            if b.1 > 0.0 {
                for (c, lo, hi) in [
                    (m.x, a.0[0], b.0[0]),
                    (m.y, a.0[1], b.0[1]),
                    (m.z, a.0[2], b.0[2]),
                ] {
                    assert!(
                        c >= lo.min(hi) - 0.01 && c <= lo.max(hi) + 0.01,
                        "a channel where they meet is {c}, outside {lo}..{hi}: a seam"
                    );
                }
            } else if m.w > 0.01 {
                for (c, own) in [(m.x, a.0[0]), (m.y, a.0[1]), (m.z, a.0[2])] {
                    assert!((c - own).abs() < 0.02, "diluted ink changed colour: {m:?}");
                }
            }
        }
    }
}

#[test]
fn a_liquid_glows_as_much_as_its_map_says() {
    // Each liquid glows by its own Glow (the flow map's blue, mixed by the dye each brings):
    // none, the body alone; more, brighter.
    let (dark, lit) = (
        mixed([0.2, 0.9, 0.3], 0.6, 0.0),
        mixed([0.2, 0.9, 0.3], 0.6, 3.0),
    );
    assert!(
        lit.y > dark.y + 0.02,
        "a glowing liquid ({lit:?}) is no brighter than one that doesn't ({dark:?})"
    );
}

/// How bright (0..255) the middle of the base scene's still dot is, over nothing, its surface tilted
/// `tilt` steps of the height map's 127 away from the lamp each way, its liquid's glow `glow` steps of the
/// flow map's 255, the lamp and the room `lit`.
fn tilted(tilt: u8, glow: u8, lit: f32) -> f32 {
    let mut dot = dot_over(|_, _| (0.0, 0.0));
    for px in dot.maps[2].px.iter_mut() {
        (px[0], px[1]) = (128 - tilt, 128 - tilt);
    }
    for px in dot.maps[1].px.iter_mut() {
        *px = [255; 4];
    }
    for px in dot.maps[0].px.iter_mut() {
        px[2] = glow;
    }
    let lamp = dot.v.vals["lamp"].clone();
    for (k, v) in [
        ("wdy", vec![1.0]),
        ("hgtK", vec![1.0, 0.0]),
        ("thk", vec![0.0, 0.0]),
        ("lqG", vec![1.0 - lit, 0.005, 1.0, 0.0]),
        ("glw", vec![0.0; 4]),
        ("fullness", vec![0.0]),
        ("clr", vec![0.0]),
        ("skinK", vec![0.0, 0.0]),
        ("gelM", vec![0.5, 0.1]),
        ("flowS", vec![0.0, 1.21, 2.6]),
        ("lightCol", vec![1.0, 1.0, 1.0, lit]),
        ("lamp", vec![lamp[0], lamp[1], lamp[2], lit]),
        ("shape.ca", vec![1.0, 1.0, 1.0, 1.0]),
        ("shape.sa", vec![0.0]),
    ] {
        dot.v.vals.insert(k.into(), v);
    }
    let c = dot.pixel(dot.middle());
    255.0 * c.w * (c.x + c.y + c.z) / 3.0
}

#[test]
fn a_steep_slope_fades_into_its_shadow() {
    // Olex 2026-12-31: "there's still some tearing occasionally on edges of swirls". The shade of a
    // slope turned from the lamp was cut off at none, a line round every steep swirl's shadow with a
    // stair of the coarse grid's cells along it.
    let shades: Vec<f32> = (0..100).map(|t| tilted(t, 0, 1.0)).collect();
    let most = shades.windows(2).map(|w| w[0] - w[1]).fold(0.0, f32::max);
    eprintln!(
        "steps of {most} of 255 from {} to {}",
        shades[0], shades[99]
    );
    assert!(shades[0] > 200.0 && shades[99] < 40.0);
    assert!(most < 30.0, "a step of {most} of 255");
}

#[test]
fn the_faintest_glow_a_map_holds_is_not_seen() {
    // The same: a glowing ink's faint edge ended at the flow map's first step, bright enough to see on a
    // dark body, a whole cell at a time.
    let (none, first) = (tilted(0, 0, 0.0), tilted(0, 1, 0.0));
    eprintln!("{none} to {first} of 255");
    assert!(tilted(0, 128, 0.0) > none + 50.0, "it glows at all");
    assert!(first - none < 4.0, "from {none} to {first} of 255");
}
