//! The look's golden pictures (engine/spec/look): each scene in scenes.txt drawn by the look's Rust
//! (engine::look::goo, made from goo.look as the apps' AGSL and HLSL are) on a round dot, against the
//! picture in <scene>.png, to within 2 of 255 a channel. The phone and the PC draw the same scenes
//! with their shaders and compare them with the same pictures.
//! `LOOK_BLESS=1 cargo test --test look_golden` draws the pictures anew (after a change to the look
//! that is meant to change them).

use engine::look::goo::Goo;
use engine::look::rt::{V2, V3, V4};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SIZE: usize = 96;

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/look")
}

/// The scenes: each its name and its values (base's, then its own).
fn scenes() -> Vec<(String, HashMap<String, Vec<f32>>)> {
    let text = std::fs::read_to_string(spec().join("scenes.txt")).unwrap();
    let mut base = HashMap::new();
    let mut out = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap().to_string();
        let mut vals: HashMap<String, Vec<f32>> = if name == "base" {
            HashMap::new()
        } else {
            base.clone()
        };
        for w in words {
            let (k, v) = w
                .split_once('=')
                .unwrap_or_else(|| panic!("{name}: {w} isn't key=value"));
            vals.insert(
                k.to_string(),
                v.split(',').map(|n| n.parse().unwrap()).collect(),
            );
        }
        if name == "base" {
            base = vals;
        } else {
            out.push((name, vals));
        }
    }
    out
}

/// The maps' contents, from the seed (SPEC.md): a 32-bit mix of (stream, index, seed).
fn hash(k: u32, i: u32, seed: u32) -> u32 {
    let mut x = (k
        .wrapping_mul(7919)
        .wrapping_add(i)
        .wrapping_add(seed.wrapping_mul(104_729)))
    .wrapping_mul(0x9E37_79B9)
        ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x
}

/// A map: w by h texels, rgba bytes.
struct Map {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Map {
    fn texel(&self, x: i64, y: i64) -> V4 {
        let (x, y) = (
            x.clamp(0, self.w as i64 - 1) as usize,
            y.clamp(0, self.h as i64 - 1) as usize,
        );
        let p = self.px[y * self.w + x];
        V4::new(
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
            p[3] as f32 / 255.0,
        )
    }
    /// Linear between texels, clamped to its edge, texel centres at .5 (as AGSL's eval).
    fn eval(&self, g: V2) -> V4 {
        let (x, y) = (g.x - 0.5, g.y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (i, j) = (x0 as i64, y0 as i64);
        let lerp = |a: V4, b: V4, t: f32| a * (1.0 - t) + b * t;
        let a = lerp(self.texel(i, j), self.texel(i + 1, j), tx);
        let b = lerp(self.texel(i, j + 1), self.texel(i + 1, j + 1), tx);
        lerp(a, b, ty)
    }
}

fn maps(cells: usize, seed: u32) -> [Map; 4] {
    let n = cells + 2;
    let make = |w: usize, f: &dyn Fn(u32) -> [u8; 4]| Map {
        w,
        h: w,
        px: (0..(w * w) as u32).map(f).collect(),
    };
    let byte = |v: u32, s: u32| ((v >> s) & 0xFF) as u8;
    let liq = make(n, &|i| {
        let v = hash(1, i, seed);
        [byte(v, 16), byte(v, 8), byte(v, 0), 255]
    });
    let ink = make(n, &|i| {
        let a = hash(2, i, seed) >> 24;
        let c = hash(3, i, seed);
        let pm = |s: u32| (((c >> s) & 0xFF) * a / 255) as u8;
        [pm(16), pm(8), pm(0), a as u8]
    });
    let hgt = make(n, &|i| {
        let v = hash(4, i, seed);
        [
            byte(v, 16),
            byte(v, 8),
            (64 + (hash(5, i, seed) & 0x7F)) as u8,
            255,
        ]
    });
    let glint = make(128, &|i| {
        if hash(6, i, seed) % 5 != 0 {
            return [0; 4];
        }
        let v = hash(7, i, seed);
        [byte(v, 16), byte(v, 8), byte(v, 0).max(2), 255]
    });
    [liq, ink, hgt, glint]
}

/// A round dot: the scene's values, its maps, and its shape (a circle, shape.r px, in the middle).
struct Dot {
    v: HashMap<String, Vec<f32>>,
    maps: [Map; 4],
}

impl Dot {
    fn f(&self, k: &str) -> f32 {
        self.v[k][0]
    }
    fn f2(&self, k: &str) -> V2 {
        let v = &self.v[k];
        V2::new(v[0], v[1])
    }
    fn f3(&self, k: &str) -> V3 {
        let v = &self.v[k];
        V3::new(v[0], v[1], v[2])
    }
    fn f4(&self, k: &str) -> V4 {
        let v = &self.v[k];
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
    uniforms!(lightCol: V4, lamp: V4, emitCol: V3, cloud: f32, clr: f32, thk: V2, lqG: V4, edgeN: V2, gelM: V2,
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
}

fn draw(v: HashMap<String, Vec<f32>>) -> Vec<u8> {
    let maps = maps(v["cells"][0] as usize, v["maps.seed"][0] as u32);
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

#[test]
fn the_look_draws_its_golden_pictures() {
    let bless = std::env::var("LOOK_BLESS").is_ok_and(|v| v == "1");
    let mut bad = Vec::new();
    for (name, v) in scenes() {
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
        let worst = got
            .iter()
            .zip(&want)
            .map(|(a, b)| (*a as i32 - *b as i32).abs())
            .max()
            .unwrap_or(0);
        let lit = got.chunks(4).filter(|p| p[3] > 0).count();
        assert!(
            lit > SIZE * SIZE / 3,
            "{name}: the dot is hardly drawn ({lit} pixels)"
        );
        if worst > 2 {
            bad.push(format!("{name}: a channel off by {worst} of 255"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// PNG, just enough for these pictures: 8-bit RGBA, no filter, stored (uncompressed) deflate.
mod png {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }

    pub fn encode(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
        let mut raw = Vec::new();
        for row in rgba.chunks(w * 4) {
            raw.push(0);
            raw.extend(row);
        }
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (i, b) in blocks.iter().enumerate() {
            z.push((i + 1 == blocks.len()) as u8);
            z.extend((b.len() as u16).to_le_bytes());
            z.extend((!(b.len() as u16)).to_le_bytes());
            z.extend(*b);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend(((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend((w as u32).to_be_bytes());
        ihdr.extend((h as u32).to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    /// Reads back what encode writes.
    pub fn decode(png: &[u8]) -> Vec<u8> {
        let mut z = Vec::new();
        let mut i = 8;
        let mut w = 0;
        while i + 8 <= png.len() {
            let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let kind = &png[i + 4..i + 8];
            let data = &png[i + 8..i + 8 + len];
            if kind == b"IHDR" {
                w = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
            } else if kind == b"IDAT" {
                z.extend(data);
            }
            i += 12 + len;
        }
        let mut raw = Vec::new();
        let mut j = 2;
        loop {
            let last = z[j] & 1;
            assert_eq!(z[j] & 6, 0, "only stored blocks");
            let len = u16::from_le_bytes([z[j + 1], z[j + 2]]) as usize;
            raw.extend(&z[j + 5..j + 5 + len]);
            j += 5 + len;
            if last == 1 {
                break;
            }
        }
        raw.chunks(w * 4 + 1)
            .flat_map(|r| r[1..].to_vec())
            .collect()
    }
}
