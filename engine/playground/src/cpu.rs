//! The pool drawn on the processor with the look's Rust (`engine::look::goo`, made from the same
//! source as the WGSL), from the very uniforms and maps the page sends the graphics card: what the
//! card should show. For the tests, and to check a browser's picture against it
//! (`examples/compare.rs`).

use crate::goo::Map;
use engine::look::goo::Goo as Look;
use engine::look::rt::{V2, V3, V4};

/// The uniforms (the look's block, then the shape's) and the maps (the fifth the text, the sixth the shape's dome).
pub struct Cpu {
    pub u: Vec<f32>,
    pub names: Vec<&'static str>,
    pub maps: [Map; 6],
}

impl Cpu {
    fn slot(&self, n: &str) -> [f32; 4] {
        let i = self
            .names
            .iter()
            .position(|x| *x == n)
            .unwrap_or_else(|| panic!("{n}"));
        self.u[i * 4..i * 4 + 4].try_into().unwrap()
    }
    /// The dot's block's `k`th float4 (host.wgsl's `Dot`).
    pub fn dot(&self, k: usize) -> [f32; 4] {
        let at = self.names.len() * 4 + k * 4;
        self.u[at..at + 4].try_into().unwrap()
    }
    fn map(&self, k: usize, x: i64, y: i64) -> V4 {
        let m = &self.maps[k];
        let (x, y) = (
            x.clamp(0, m.w as i64 - 1) as usize,
            y.clamp(0, m.h as i64 - 1) as usize,
        );
        let p = &m.rgba[(y * m.w as usize + x) * 4..][..4];
        V4::new(
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
            p[3] as f32 / 255.0,
        )
    }
    fn eval(&self, k: usize, g: V2) -> V4 {
        let (x, y) = (g.x - 0.5, g.y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (i, j) = (x0 as i64, y0 as i64);
        let lerp = |a: V4, b: V4, t: f32| a + (b - a) * t;
        let a = lerp(self.map(k, i, j), self.map(k, i + 1, j), tx);
        let b = lerp(self.map(k, i, j + 1), self.map(k, i + 1, j + 1), tx);
        lerp(a, b, ty)
    }
    /// The shape's distance at p: a rounded rectangle (host.wgsl's `field`).
    pub fn field(&self, p: V2) -> f32 {
        let (d, b) = (self.dot(0), self.dot(7));
        let qx = (p.x - d[0]).abs() - (b[0] - d[2]);
        let qy = (p.y - d[1]).abs() - (b[1] - d[2]);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - d[2]
    }
    /// How deep p is under the shape's dome (host.wgsl's `depth`).
    pub fn depth(&self, p: V2) -> f32 {
        let (d, half, m) = (self.dot(0), self.dot(7)[2], &self.maps[5]);
        let k = engine::look::dome::CELLS / half;
        let g = V2::new(
            (p.x - d[0]) * k + 0.5 * m.w as f32,
            (p.y - d[1]) * k + 0.5 * m.h as f32,
        );
        self.domeDepth(self.field(p), self.domeHeight(self.eval(5, g)), half)
    }

    /// The pixel at p as host.wgsl's `fs` gives it (over the background), 0..1.
    pub fn pixel(&self, p: V2) -> [f32; 3] {
        let (d, skin, accent, glow, back) = (
            self.dot(0),
            self.dot(4),
            self.dot(3),
            self.dot(5),
            self.dot(6),
        );
        let b = self.dot(7);
        let da = self.field(p);
        let mut o = V4::default();
        let half = b[2];
        if da < 0.25 * half {
            let ac = self.cover(da, d[3]);
            let c = V2::new(d[0], d[1]);
            // The nearest point of the shape's spine: its middle line, as Oryx's frame has it.
            let (sx, sy) = (b[0] - half, b[1] - half);
            let ce = V2::new(p.x.clamp(c.x - sx, c.x + sx), p.y.clamp(c.y - sy, c.y + sy));
            o = self.look(
                p,
                V4::default(),
                self.depth(p),
                V4::new(accent[0], accent[1], accent[2], accent[3]),
                skin[2],
                1.0,
                skin[1],
                skin[0],
                V4::new(glow[0], glow[1], glow[2], glow[3]),
                ce,
                half,
                half,
                1.0,
                ac,
                skin[3].max(0.001),
                c,
                false,
            );
        }
        let a = o.w.clamp(0.0, 1.0);
        [
            o.x + back[0] * (1.0 - a),
            o.y + back[1] * (1.0 - a),
            o.z + back[2] * (1.0 - a),
        ]
    }

    /// The picture, `w` by `h` px, RGBA bytes.
    pub fn draw(&self, w: usize, h: usize) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                for v in self.pixel(V2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                    rgba.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                }
                rgba.push(255);
            }
        }
        rgba
    }
}

macro_rules! u {
    ($($n:ident: $t:ident),+) => { $(fn $n(&self) -> $t { u!(@ self.slot(stringify!($n)), $t) })+ };
    (@ $s:expr, f32) => { $s[0] };
    (@ $s:expr, V2) => {{ let s = $s; V2::new(s[0], s[1]) }};
    (@ $s:expr, V3) => {{ let s = $s; V3::new(s[0], s[1], s[2]) }};
    (@ $s:expr, V4) => {{ let s = $s; V4::new(s[0], s[1], s[2], s[3]) }};
}

impl Look for Cpu {
    u!(lightCol: V4, lamp: V4, emitCol: V3, cloud: f32, clr: f32, thk: V2, lqG: V4, glw: V4, edgeN: V2, gelM: V2,
        skinK: V2, surf: V4, surfF: V2, surfM: V3, surfK: V2, surfD: V4, surfW: V4, flowK: V3, flowS: V3,
        flowAge: f32, flake: V3, liqK: V2, hgtK: V2, fullness: f32, fxA: V2, fxB: f32, fxF: V2, glowOver: f32,
        mapSmooth: f32, shoal: f32, wdy: f32);
    fn flowN2(&self) -> V2 {
        let d = self.dot(1);
        V2::new(d[2], d[3])
    }
    fn reach2(&self) -> V2 {
        let d = self.dot(1);
        V2::new(d[0], d[1])
    }
    fn gridAt(&self, q: V2) -> V2 {
        let (n, r) = (self.flowN2(), self.reach2());
        let g = V2::new(
            (q.x + r.x) * (0.5 * n.x / r.x) + 1.0,
            (q.y + r.y) * (0.5 * n.y / r.y) + 1.0,
        );
        V2::new(g.x.clamp(0.5, n.x + 1.5), g.y.clamp(0.5, n.y + 1.5))
    }
    fn cellR(&self) -> f32 {
        2.0 * self.reach2().x / self.flowN2().x.max(1.0)
    }
    fn glintN2(&self) -> V2 {
        let d = self.dot(2);
        V2::new(d[0], d[1])
    }
    fn glintCell(&self) -> f32 {
        self.dot(2)[2]
    }
    fn liqAt(&self, g: V2) -> V4 {
        self.eval(0, g)
    }
    fn inkAt(&self, g: V2) -> V4 {
        self.eval(1, g)
    }
    fn hgtAt(&self, g: V2) -> V4 {
        self.eval(2, g)
    }
    fn glintAt(&self, c: V2) -> V4 {
        self.map(3, c.x as i64, c.y as i64)
    }
    fn accentTaps(&self, p: V2, e: f32, _r: f32) -> V4 {
        let f = |x: f32, y: f32| self.depth(p + V2::new(x, y));
        V4::new(f(e, 0.0), f(-e, 0.0), f(0.0, e), f(0.0, -e))
    }
    fn mapsOn(&self) -> bool {
        self.dot(2)[3] > 0.5
    }
    fn shoalAt(&self, p: V2) -> f32 {
        let (d, b) = (self.dot(0), self.dot(7));
        if b[3] < 0.5 {
            return 0.0;
        }
        let m = &self.maps[4];
        let q = V2::new(
            p.x - (d[0] - 0.5 * m.w as f32),
            p.y - (d[1] - 0.5 * m.h as f32),
        );
        self.eval(4, q).w
    }
}
