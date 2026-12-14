//! The look's golden pictures (engine/spec/look): each scene in scenes.txt drawn by the look's Rust
//! (engine::look::goo, made from goo.look as the apps' AGSL and HLSL are) on a round dot, against the
//! picture in <scene>.png, to within 2 of 255 a channel. The phone and the PC draw the same scenes
//! with their shaders and compare them with the same pictures.
//! `LOOK_BLESS=1 cargo test --test look_golden` draws the pictures anew (after a change to the look
//! that is meant to change them).

use engine::look::golden::{self, png, Map, Scene, SIZE};
use engine::look::goo::Goo;
use engine::look::rt::{V2, V3, V4};
use std::path::{Path, PathBuf};

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/look")
}

/// A round dot: the scene's values, its maps, and its shape (a circle, shape.r px, in the middle).
struct Dot {
    v: Scene,
    maps: [Map; 4],
}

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
        (d.x * d.x + d.y * d.y).sqrt() - self.f("shape.r")
    }
    /// The pixel at p, as the dot's main hands it to look: straight colour, 0..1.
    fn pixel(&self, p: V2) -> V4 {
        let da = self.field(p);
        let ac = self.cover(da, 0.0);
        let r = self.f("shape.r");
        let ce = self.middle();
        let o = self.look(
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
        let f = |x: f32, y: f32| self.field(p + V2::new(x, y));
        V4::new(f(e, 0.0), f(-e, 0.0), f(0.0, e), f(0.0, -e))
    }
    fn mapsOn(&self) -> bool {
        true
    }
    // Optional: 0 unless a scene sets it.
    fn wdy(&self) -> f32 {
        self.v.vals.get("wdy").map_or(0.0, |v| v[0])
    }
    fn wdq(&self) -> f32 {
        self.v.vals.get("wdq").map_or(0.0, |v| v[0])
    }
}

fn draw(v: Scene) -> Vec<u8> {
    let maps = golden::maps(v.f("cells") as usize, v.f("maps.seed") as u32);
    let dot = Dot { v, maps };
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
    Dot { v, maps }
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

/// The base scene's still dot with the chip liquid's map (wdy): `share` of the water everywhere is
/// poured fluid of sRGB colour `ink` holding `q` of dye, the rest base liquid of colour and
/// strength `base` (shape.ca: rgb, alpha). Its colour at the middle, premultiplied.
fn fluids(share: f32, ink: [f32; 3], q: f32, base: [f32; 4]) -> V4 {
    let mut dot = dot_over(|_, _| (0.0, 0.0));
    let b = |c: f32| (c * 255.0).round() as u8;
    for px in dot.maps[1].px.iter_mut() {
        *px = [
            b(ink[0] * share),
            b(ink[1] * share),
            b(ink[2] * share),
            b(share),
        ];
    }
    dot.v.vals.insert("wdy".into(), vec![1.0]);
    dot.v.vals.insert("wdq".into(), vec![q]);
    dot.v.vals.insert("shape.ca".into(), base.to_vec());
    dot.pixel(dot.middle())
}

#[test]
fn a_poured_fluid_and_the_base_liquid_blend_without_a_seam() {
    // Olex 2026-12-14: the liquid and the ink "dont mix well, they have some kind of boundary";
    // the base liquid is a fluid as the ink is, and where a pour goes it takes the base's place
    // (his choice). Each fluid colours the water by its share: all poured, the pour's colour
    // whatever the base; none poured, the base's; between, every channel between the two, no
    // darker rim where they meet.
    let (pink, blue, clear) = (
        [0.9, 0.3, 0.8, 0.46],
        [0.2, 0.4, 0.95, 0.46],
        [0.9, 0.3, 0.8, 0.0],
    );
    let cyan = [0.1, 0.8, 0.9];
    let q = 6.0;
    let near = |a: V4, b: V4| {
        [a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w]
            .iter()
            .all(|d| d.abs() < 0.02)
    };
    assert!(
        near(fluids(1.0, cyan, q, pink), fluids(1.0, cyan, q, blue)),
        "all poured, the base still shows"
    );
    assert!(
        near(fluids(0.0, cyan, q, pink), fluids(0.0, cyan, 0.0, pink)),
        "none poured, the pour still shows"
    );
    // Clear water poured into pink water washes it clear: as much of it as was poured.
    let washed = |s: f32| fluids(s, cyan, 0.0, pink);
    assert!(
        near(washed(1.0), fluids(0.0, cyan, q, clear)),
        "a clear pour left colour"
    );
    let (all_poured, none) = (fluids(1.0, cyan, q, pink), fluids(0.0, cyan, q, pink));
    for k in 1..=10 {
        let now = fluids(k as f32 / 10.0, cyan, q, pink);
        for (c, (lo, hi)) in [
            (now.x, (none.x, all_poured.x)),
            (now.y, (none.y, all_poured.y)),
            (now.z, (none.z, all_poured.z)),
        ] {
            assert!(
                c >= lo.min(hi) - 0.01 && c <= lo.max(hi) + 0.01,
                "at {k}/10 poured a channel is {c}, outside {lo}..{hi}: a seam"
            );
        }
    }
}

#[test]
fn a_pour_of_the_liquids_own_colour_cannot_be_seen() {
    // Olex 2026-12-14: a first pour into the base liquid showed hard edges, later pours into
    // earlier ones didn't: the pour held Ink › Strength's dye (1, near solid) and the base Liquid
    // colour › Strength's (0.46), so where the pour's share fell off at its edge the water went
    // from solid to see-through. One liquid now: a pour holds the liquid's own Strength
    // (wdq = its amount), so a pour that differs in nothing but colour, poured in the base's own
    // colour, is the base liquid at every share: no edge to see.
    let base = [0.9, 0.3, 0.8, 0.46];
    let q = -(1.0 - 0.46 * 0.997_521_2_f32).ln();
    let none = fluids(0.0, [0.9, 0.3, 0.8], q, base);
    for k in 1..=10 {
        let now = fluids(k as f32 / 10.0, [0.9, 0.3, 0.8], q, base);
        for (a, b) in [
            (now.x, none.x),
            (now.y, none.y),
            (now.z, none.z),
            (now.w, none.w),
        ] {
            assert!(
                (a - b).abs() < 0.02,
                "at {k}/10 poured the liquid shows {now:?}, unpoured {none:?}: an edge"
            );
        }
    }
}
