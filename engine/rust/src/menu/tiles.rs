//! Where a goo pass draws: its bounds cut into small tiles, only those some shape shows in, each with
//! the shapes it can meet, the only ones the shader works out there. What is left out is where the
//! shader draws nothing (or under half an 8 bit step, far down a blend's or a bloom's fade).

use super::list::{Group, Part, Pass, Type, FLOATS, SHAPES};

/// A tile's side, px.
const TILE: f32 = 32.0;
/// How far a melted accent's share of the colour shows past the blob, blend widths (under half an 8
/// bit step past it), and how far the strip is drawn for it.
const SHARE_FADES: f32 = 2.2;
const SHARE_SHOWS: f32 = 1.2;
/// The least a squircle's or a mask's field grows by, and how far its outline can lie, of a distance.
const FIELD: f32 = 0.84;
const CORNERS: f32 = 1.42;
/// How far an edge bloom reaches past an accent, of its depth, and px.
const BLOOM: f32 = 1.5;
const BLOOM_PX: f32 = 8.0;

/// Where a background says it sits in the panel and melts only near it (goo.wgsl's `add_background`).
const SEAT: usize = 16;

/// A tile as the shader takes it: left, top, right, bottom (px), its shapes a bit each, its part.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub rect: [f32; 4],
    pub near: [u32; 2],
    pub part: f32,
}

/// One shape's numbers by name.
struct Shape<'a> {
    s: &'a [f32],
    kind: Type,
    group: Group,
    /// Its rim rings in lobes that push it out by this share at most, its field steeper by `tilt`.
    lobes: f32,
    tilt: f32,
}

fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

impl Shape<'_> {
    fn reach(&self) -> f32 {
        self.s[9]
    }
    /// How far past its edge it draws: half a ring's width.
    fn ring(&self) -> f32 {
        if self.group == Group::Ring {
            self.s[11]
        } else {
            0.0
        }
    }
    fn bent(&self) -> bool {
        self.kind.is_disc() && (self.s[6] != 0.0 || self.kind == Type::Squircle || self.lobes > 0.0)
    }

    /// A bound on its field round (`x`, `y`): the shader finds no less than this, less `within`,
    /// anywhere within `within` px of there.
    fn low(&self, x: f32, y: f32, within: f32, merge: f32) -> f32 {
        let s = self.s;
        let (qx, qy) = (x - s[0], y - s[1]);
        let far = len(qx, qy);
        let circle = far - s[9];
        let ring = self.ring();
        if self.bent() {
            return circle.max(self.low_bent(qx, qy, within)) - ring;
        }
        let own = match self.kind {
            Type::Box => boxed(qx, qy, s[2], s[3], 0.0) - ring,
            Type::Cone => {
                // The capsule round it, as wide as its wider end.
                let (bx, by) = (s[4] - s[0], s[5] - s[1]);
                let long = bx * bx + by * by;
                let t = if long > 0.0 {
                    ((qx * bx + qy * by) / long).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                len(qx - bx * t, qy - by * t) - s[2].max(s[3]) - ring
            }
            Type::Ring | Type::Sector => (far - s[2]).abs() - s[3],
            Type::Arc => {
                let mid = std::f32::consts::FRAC_PI_2 - s[5].atan2(s[4]);
                swept(qx, qy, mid, s[6].atan2(s[7]), [s[2], s[2]]) - s[3]
            }
            Type::MagnifiedBand => return self.low_band(qx, qy, within, merge),
            Type::MagnifiedStrip => self.low_strip(qx, qy),
            _ => circle,
        };
        circle.max(own)
    }

    /// A disc squashed, lobed or a squircle: from where the shader looks it up.
    fn low_bent(&self, qx: f32, qy: f32, within: f32) -> f32 {
        let s = self.s;
        let grown = 1.0 + self.lobes;
        let (mut ux, mut uy, mut sq) = (qx, qy, 1.0);
        if s[6] != 0.0 {
            let (sin, cos) = s[7].sin_cos();
            let k = if s[6] > 0.0 {
                1.0 + s[6]
            } else {
                1.0 / (1.0 - s[6])
            };
            let (rx, ry) = ((cos * qx + sin * qy) / k, (cos * qy - sin * qx) * k);
            (ux, uy) = (cos * rx - sin * ry, sin * rx + cos * ry);
            sq = k.min(1.0 / k);
        }
        let found = match self.kind {
            Type::Circle => (len(ux, uy) - s[2] * grown) * sq,
            Type::Box => boxed(ux, uy, s[2] * grown, s[3] * grown, s[4] * grown) * sq,
            _ => {
                let corner = if self.kind == Type::Squircle && s[6] == 0.0 {
                    1.0
                } else {
                    CORNERS
                };
                let d = FIELD * len(ux, uy) - corner * s[2] * grown;
                if d > 0.0 {
                    d * sq
                } else {
                    d.min(d + within * (1.0 - FIELD / sq))
                }
            }
        };
        if self.lobes > 0.0 && found > within {
            (found - within) / self.tilt + within
        } else {
            found
        }
    }

    /// A magnified strip: the box its middle line can bend through, as thick as it can grow.
    fn low_strip(&self, qx: f32, qy: f32) -> f32 {
        let s = self.s;
        let (along, across) = (qx * s[4] + qy * s[5], qy * s[4] - qx * s[5]);
        let grow = (s[16] - 1.0).max(0.0);
        let out = grow * s[18];
        let past = across - across.clamp(out.min(0.0), out.max(0.0));
        len((along.abs() - s[2]).max(0.0), past) - s[3] - grow * s[7]
    }

    /// A magnified band: the ring it can bend through, as thick as it can grow, no nearer than the
    /// stretch of it the band sweeps.
    fn low_band(&self, qx: f32, qy: f32, within: f32, merge: f32) -> f32 {
        let s = self.s;
        let far = len(qx, qy);
        let grow = (s[16] - 1.0).max(0.0);
        let out = grow * s[18];
        let wrap = (s[19] / 2.0).floor();
        let thick = s[3] + grow * wrap;
        let radial = (far - (s[2] + 0.5 * out)).abs() - (0.5 * out.abs() + thick);
        let round = s[19] - 2.0 * wrap > 0.5;
        if !round || radial + within > merge + 1.5 {
            return radial;
        }
        let span = [s[2] + out.min(0.0), s[2] + out.max(0.0)];
        radial.max(swept(qx, qy, s[4], s[5], span) - thick)
    }
}

/// How far (x, y) is from a box `hx` by `hy` each way, its corners `round`.
fn boxed(x: f32, y: f32, hx: f32, hy: f32, round: f32) -> f32 {
    let (dx, dy) = (x.abs() - hx + round, y.abs() - hy + round);
    len(dx.max(0.0), dy.max(0.0)) + dx.max(dy).min(0.0) - round
}

/// How far (qx, qy) is from the stretch of ring between radius `span`'s two, `ap` radians either side
/// of the angle `mid`.
fn swept(qx: f32, qy: f32, mid: f32, ap: f32, span: [f32; 2]) -> f32 {
    let turn = std::f32::consts::TAU;
    let far = len(qx, qy);
    let rel = qy.atan2(qx) - mid;
    let rel = rel - turn * (rel / turn).round();
    if rel.abs() <= ap {
        return (span[0] - far).max(far - span[1]).max(0.0);
    }
    // Past its end: from the end's line across the ring.
    let (sin, cos) = (mid + ap.copysign(rel)).sin_cos();
    let t = (qx * cos + qy * sin).clamp(span[0], span[1]);
    len(qx - cos * t, qy - sin * t)
}

/// How far past their own edges a pass's shapes still show: any shape's, and an accent's.
struct Pads {
    shown: [f32; 2],
    /// How far a shape still changes what is drawn.
    felt: [f32; 2],
    margin: f32,
}

impl Pads {
    fn of(pass: &Pass) -> Pads {
        let glow = if pass.bloom { pass.glow_depth() } else { 0.0 };
        let margin = pass.merge + pass.blend.max(pass.edge_soft).max(pass.dot_soft) + 2.0 + glow;
        let bloom = if pass.bloom {
            BLOOM * glow + BLOOM_PX
        } else {
            0.0
        };
        let accent = margin + pass.merge + bloom;
        Pads {
            shown: [margin, accent + SHARE_SHOWS * pass.blend],
            felt: [
                margin + pass.merge,
                accent + pass.merge + SHARE_FADES * pass.blend,
            ],
            margin,
        }
    }
}

/// Whether `part` shows a shape of `group`; `glows`: it has a skin glow.
fn shows(part: Part, group: Group, glows: bool, blend: f32) -> bool {
    match part {
        Part::All => group != Group::Hole,
        Part::Strip => {
            matches!(group, Group::Panel | Group::Background)
                || group == Group::Accent && blend > 0.0
        }
        Part::Dot => !matches!(group, Group::Panel | Group::Hole),
        Part::Glow => group == Group::Accent && glows,
    }
}

/// The shapes `is` says yes to, a bit each.
fn bits(all: &[Option<Shape>], is: impl Fn(&Shape) -> bool) -> u64 {
    let on = |s: &Option<Shape>| s.as_ref().is_some_and(&is) as u64;
    all.iter().enumerate().fold(0, |m, (i, s)| m | on(s) << i)
}

/// The tiles `part` of `pass` draws on a surface `size` px, added to `out`.
pub fn tiles(pass: &Pass, part: Part, size: [f32; 2], out: &mut Vec<Tile>) {
    let shapes = (0..pass.count).filter_map(|i| {
        let s = &pass.shapes[i * FLOATS..(i + 1) * FLOATS];
        let (lobes, tilt) = pass.lobes_of(s);
        Some((
            i,
            Shape {
                s,
                kind: Type::of(s[8])?,
                group: Group::of(s[10])?,
                lobes,
                tilt,
            },
        ))
    });
    let mut all: [Option<Shape>; SHAPES] = [const { None }; SHAPES];
    for (i, s) in shapes {
        all[i] = Some(s);
    }
    let pads = Pads::of(pass);
    let show = |s: &Shape| shows(part, s.group, s.s[17] > 0.0, pass.blend);
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for s in all.iter().flatten().filter(|s| show(s)) {
        let r = s.reach() + pads.margin;
        b = [
            b[0].min(s.s[0] - r),
            b[1].min(s.s[1] - r),
            b[2].max(s.s[0] + r),
            b[3].max(s.s[1] + r),
        ];
    }
    let first = [
        (b[0].max(0.0) / TILE).floor(),
        (b[1].max(0.0) / TILE).floor(),
    ];
    let last = [
        (b[2].min(size[0]) / TILE).ceil(),
        (b[3].min(size[1]) / TILE).ceil(),
    ];
    let panels = bits(&all, |s| s.group == Group::Panel);
    let free = bits(&all, |s| s.group == Group::Background && s.s[SEAT] < 0.5);
    // A tile's corners from its middle.
    let half = TILE * std::f32::consts::FRAC_1_SQRT_2;
    for row in first[1] as i32..last[1] as i32 {
        for col in first[0] as i32..last[0] as i32 {
            let (l, t) = (col as f32 * TILE, row as f32 * TILE);
            let (mut near, mut drawn) = (0u64, false);
            for (i, s) in all.iter().enumerate() {
                let Some(s) = s else { continue };
                let accent = (s.group == Group::Accent) as usize;
                let low = s.low(l + TILE / 2.0, t + TILE / 2.0, half, pass.merge) - half;
                near |= ((low <= pads.felt[accent]) as u64) << i;
                drawn |= low <= pads.shown[accent] && show(s);
            }
            // A background of its own is drawn in the panel's colour underneath, however far that is.
            if near & free != 0 {
                near |= panels;
            }
            if drawn {
                out.push(Tile {
                    rect: [l, t, (l + TILE).min(size[0]), (t + TILE).min(size[1])],
                    near: [near as u32, (near >> 32) as u32],
                    part: part as i32 as f32,
                });
            }
        }
    }
}
