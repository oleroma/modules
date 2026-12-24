//! The text's dip as the look draws it (engine::look::goo, made from goo.look as the apps' shaders
//! are): one edge, never a second.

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
    /// The pixel at p over black, its light (the channels' mean), 0..255.
    fn light(&self, p: V2) -> f32 {
        let da = self.field(p);
        let ac = self.cover(da, 0.0);
        let ce = V2::new(W / 2.0, H / 2.0);
        let r = H / 2.0 - 4.0;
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
    fn shoalAt(&self, p: V2) -> f32 {
        zone(p)
    }
}

/// Oryx's look with Olex's Text settings, at rest, its liquid magenta.
fn oryx(shoal: f32) -> Box {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/look/scenes.txt");
    let mut v = golden::scenes(&std::fs::read_to_string(spec).unwrap()).remove(0);
    let mut host = engine::host::Host::default();
    host.vals = engine::host::profile::values("oryx-win").expect("Oryx's profile");
    for (k, x) in [
        ("shallow", 0.0),
        ("shallow_merge", 0.0),
        ("shallow_margin", 4.5),
        ("shallow_soft", 0.31),
        ("liquid_hue", 300.0),
        ("liquid_saturation", 1.0),
    ] {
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
