//! What the menu shows this frame, as the app hands it over: a list of 32-bit words (each an `f32`,
//! an `i32` or an ARGB colour), back to front. Each entry starts with its [`op`]; engine/API.md ("The
//! menu") lays them out. Read into [`Frame`], whose vectors are kept from frame to frame.

use super::goo::{self, Band, Dot, Level, Skin, Strip, Swell};
use super::tiles::{self, Tile};

/// An entry's first word, and what follows it.
pub mod op {
    /// type, x, y, a, b, c, d, e, f (a goo shape's first two rows), outline width (0 filled), colour
    pub const SHAPE: i32 = 1;
    /// type, x, y, a, b, c, d, e, f, blur (a Gaussian's sigma, px), colour
    pub const SHADOW: i32 = 2;
    /// x0, y0, x1, y1, width, colour from, colour to
    pub const LINE: i32 = 3;
    /// type, x, y, radius, colour, squash, its angle, the rim's lobes (4)
    pub const GLOW: i32 = 4;
    /// type, x, y, radius, colour, thickness, strength, edge focus, clarity, bloom, finger dim,
    /// finger x, y, 1 for light only added
    pub const INNER: i32 = 5;
    /// picture id, left, top, right, bottom, colour, 1 for a stencil filled with it (else only its
    /// alpha counts)
    pub const PICTURE: i32 = 6;
    /// left, top, right, bottom, opacity, tint: what follows, up to END, drawn as one picture
    pub const GROUP: i32 = 7;
    pub const END: i32 = 8;
    /// the pass's numbers ([`super::Pass::HEAD`]), then its shapes, [`super::FLOATS`] each
    pub const PASS: i32 = 9;
    /// which part of the last PASS draws here ([`super::Part`]), 1 for light only added
    pub const GOO: i32 = 10;
    /// A pass of shapes said by name: merge, blend, panels' edge softness, the rest's, 1 for the glow
    /// left out, 1 for a finger, the finger (x, y). The shapes after it, up to the next pass, are its.
    pub const MELT: i32 = 11;
    /// opacity, tint: of the pass's shapes after it
    pub const LEVEL: i32 = 12;
    /// colour, left, top, right, bottom, corner
    pub const RECTANGLE: i32 = 13;
    /// colour, x, y, radius, half its thickness, from and to (radians), 1 for round ends, its swell
    /// ([`SWELL`]), how far out it moves as it grows
    pub const BAND: i32 = 14;
    /// colour, its ends' middles (x, y, x, y), half its thickness, its swell ([`SWELL`]), how far it
    /// moves as it grows (x, y)
    pub const STRIP: i32 = 15;
    /// colour, type, x, y, radius, 1 when it sits on its panel
    pub const BACKGROUND: i32 = 16;
    /// type, x, y, radius, squash, its angle, the rim's lobes round its path (4), its tail (x, y,
    /// radius), 1 for a finger that pulls at it, the finger (x, y), how much of the way it pulls, the
    /// furthest in radii (0: any)
    pub const DOT: i32 = 17;
    /// type, x, y, radius, colour: a glow that bends as the frame's goo dot on it does
    pub const GLOW_ON_DOT: i32 = 18;
    /// picture id, left, top, right, bottom: that picture lies on the goo, the liquid shallow under it
    pub const ON_GOO: i32 = 19;
    /// The words of a swell: 1 for a finger, the finger (x, y), how many times as big right there, how
    /// far off that fades out, px it widens each way per unit of growth.
    pub const SWELL: usize = 6;
}

/// The most shapes a pass takes (goo.wgsl's `Pass`), and the numbers of one.
pub const SHAPES: usize = 64;
pub const FLOATS: usize = 20;

/// A shape's type, as the shaders number them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Circle,
    Box,
    Squircle,
    Arc,
    Sector,
    Ring,
    Pie,
    Cone,
    MagnifiedBand,
    Mask,
    MagnifiedStrip,
}

impl Type {
    const ALL: [Type; 11] = [
        Type::Circle,
        Type::Box,
        Type::Squircle,
        Type::Arc,
        Type::Sector,
        Type::Ring,
        Type::Pie,
        Type::Cone,
        Type::MagnifiedBand,
        Type::Mask,
        Type::MagnifiedStrip,
    ];
    pub fn of(v: f32) -> Option<Type> {
        Type::ALL.get(v as usize).copied()
    }
    /// What a squash and a lobed rim bend.
    pub fn is_disc(self) -> bool {
        matches!(self, Type::Circle | Type::Box | Type::Squircle | Type::Mask)
    }
}

/// What a goo shape melts with, as goo.wgsl numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Panel,
    Background,
    Accent,
    Ring,
    Soft,
    Hole,
}

impl Group {
    pub fn of(v: f32) -> Option<Group> {
        use Group::*;
        [Panel, Background, Accent, Ring, Soft, Hole]
            .get(v as usize)
            .copied()
    }
}

/// Which of a pass a GOO entry draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Strip,
    Dot,
    Glow,
}

impl Part {
    fn of(v: i32) -> Option<Part> {
        [Part::All, Part::Strip, Part::Dot, Part::Glow]
            .get(usize::try_from(v).ok()?)
            .copied()
    }
}

/// One goo pass: shapes melted together.
#[derive(Clone, Debug, Default)]
pub struct Pass {
    /// How far shapes melt, the accent into the panel (0 not), and their edges' softness, px.
    pub merge: f32,
    pub blend: f32,
    pub edge_soft: f32,
    pub dot_soft: f32,
    /// The accents' inner glow is left for a [`Part::Glow`] over the icons.
    pub glow_over: bool,
    /// Its accents' glow reaches out past them.
    pub bloom: bool,
    /// The dot the liquid is in: its middle and radius, px (0 none).
    pub liquid: [f32; 3],
    /// The finger (x, y), and whether it is down.
    pub finger: Option<[f32; 2]>,
    /// The accent disc whose rim rings (middle, radius, 1 on), and its lobes.
    pub rim_at: [f32; 4],
    pub rim: [f32; 4],
    pub shapes: Vec<f32>,
    pub count: usize,
}

impl Pass {
    /// The words before its shapes, after the op: merge, blend, edge softness, dot softness, 1 for the
    /// glow left out, the liquid's dot (x, y, r), 1 for a finger, the finger (x, y), the rim's disc
    /// (x, y, r, on), its lobes (4), how many shapes.
    pub const HEAD: usize = 20;

    /// How far a lobed rim pushes shape `s`'s edge out (a share of it) and how much steeper its field is.
    pub fn lobes_of(&self, s: &[f32]) -> (f32, f32) {
        const MOST: f32 = 0.6;
        let on = self.rim_at[3] > 0.5
            && s[..3] == self.rim_at[..3]
            && Group::of(s[10]) == Some(Group::Accent);
        if !on {
            return (0.0, 1.0);
        }
        let [x3, y3, x4, y4] = self.rim;
        let (three, four) = (x3.hypot(y3), x4.hypot(y4));
        let out = (three + four).min(MOST);
        let tilt = (3.0 * three + 4.0 * four) / (1.0 - out);
        (out, tilt.hypot(1.0))
    }

    /// How deep an edge bloom fades past the deepest glowing accent, px: 0.6 of its radius.
    pub fn glow_depth(&self) -> f32 {
        const DEPTH: f32 = 0.6;
        self.shapes[..self.count * FLOATS]
            .chunks(FLOATS)
            .filter(|s| Group::of(s[10]) == Some(Group::Accent) && s[17] > 0.0)
            .fold(0.0, |d, s| d.max(DEPTH * s[2]))
    }
}

/// One quad, as flat.wgsl's `Quad` takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    pub rect: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub colour: [f32; 4],
    pub colour2: [f32; 4],
    pub what: [f32; 4],
    pub shift: [f32; 4],
}

/// What a quad shows of flat.wgsl's kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Shape,
    Shadow,
    Line,
    Glow,
    Inner,
    Picture,
}

/// The picture quads read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    None,
    /// The app's, by its id.
    App(i32),
    /// A group's ([`Frame::groups`]).
    Group(usize),
}

/// One draw call.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Quads {
        from: usize,
        to: usize,
        picture: Picture,
        add: bool,
    },
    Goo {
        pass: usize,
        from: usize,
        to: usize,
        add: bool,
    },
}

/// A dimmed part of the menu, drawn on a picture of its own: its corner on the screen and size, px,
/// and its draws.
#[derive(Clone, Debug, Default)]
pub struct Apart {
    pub at: [f32; 2],
    pub size: [u32; 2],
    pub steps: Vec<Step>,
}

/// A frame's draws. The passes and groups past their counts are last frames', kept for their vectors.
#[derive(Default)]
pub struct Frame {
    pub quads: Vec<Quad>,
    pub tiles: Vec<Tile>,
    pub steps: Vec<Step>,
    pub passes: Vec<Pass>,
    pub pass_n: usize,
    pub groups: Vec<Apart>,
    pub group_n: usize,
    /// The goo dots said by name, and what lies on them: each picture's id and its edges.
    pub dots: Vec<Dot>,
    pub lying: Vec<(i32, [f32; 4])>,
    /// The glows that bend with a dot: the quad, its middle and radius.
    glows: Vec<(usize, [f32; 3])>,
    level: Level,
    skin: Skin,
    /// The group being read, if any: its opacity and tint.
    open: Option<([f32; 4], f32, i32)>,
    size: [f32; 2],
}

/// Words read one after another; past the end they are 0 and the reading stops.
struct Words<'a> {
    w: &'a [u32],
    at: usize,
}

impl Words<'_> {
    fn bits(&mut self) -> u32 {
        let v = self.w.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        v
    }
    fn i(&mut self) -> i32 {
        self.bits() as i32
    }
    /// A number; one that isn't finite is 0.
    fn f(&mut self) -> f32 {
        let v = f32::from_bits(self.bits());
        if v.is_finite() {
            v
        } else {
            0.0
        }
    }
    fn on(&mut self) -> bool {
        self.f() > 0.5
    }
    fn n<const N: usize>(&mut self) -> [f32; N] {
        std::array::from_fn(|_| self.f())
    }
    fn colour(&mut self) -> [f32; 4] {
        colour(self.i())
    }
}

/// An ARGB colour as red, green, blue, alpha, 0..1.
fn colour(argb: i32) -> [f32; 4] {
    [16, 8, 0, 24].map(|s| ((argb as u32 >> s) & 0xFF) as f32 / 255.0)
}

fn swell(w: &mut Words) -> Swell {
    let (down, at) = (w.on(), w.n());
    let [most, reach, widen] = w.n();
    Swell {
        at: down.then_some(at),
        most,
        reach,
        widen,
    }
}

fn band(w: &mut Words) -> Band {
    let at = w.n();
    let [radius, half, from, to] = w.n();
    Band {
        at,
        radius,
        half,
        from,
        to,
        round: w.on(),
        swell: swell(w),
        out: w.f(),
    }
}

fn dot(w: &mut Words) -> Option<Dot> {
    let kind = Type::of(w.f());
    let (head, [squash, angle], rim, tail) = (w.n(), w.n(), w.n(), w.n());
    let (down, finger) = (w.on(), w.n());
    let [share, limit] = w.n();
    Some(Dot {
        kind: kind?,
        head,
        squash,
        angle,
        rim,
        tail,
        pull: down.then_some(finger),
        share,
        limit,
    })
}

/// A quad `reach` px round (x, y).
fn round(x: f32, y: f32, reach: f32) -> [f32; 4] {
    [x - reach, y - reach, x + reach, y + reach]
}

/// How far a shape's edge blurs past it, px.
const EDGE: f32 = 1.0;
/// How far a mask's corners lie from its middle, and a glow and a bloom past an accent, in radii.
const CORNER: f32 = 1.42;
const GLOW_REACH: f32 = 1.9;
const INNER_REACH: f32 = 1.45;
const BLOOM_REACH: f32 = 0.6;
/// How far a shadow shows, in its sigmas.
const SHADOW_REACH: f32 = 3.0;

/// A glow of a shape `v` at (x, y, r), bent by `squash` (and its angle) and `rim`.
fn glow(v: f32, at: [f32; 3], colour: [f32; 4], squash: [f32; 2], rim: [f32; 4]) -> Quad {
    let [x, y, r] = at;
    let lobes = (rim[0].hypot(rim[1]) + rim[2].hypot(rim[3])).min(BLOOM_REACH);
    Quad {
        rect: round(
            x,
            y,
            r * GLOW_REACH * (1.0 + squash[0].abs()) * (1.0 + lobes),
        ),
        a: [x, y, r, 0.0],
        b: rim,
        c: [squash[0], squash[1], 0.0, 0.0],
        colour,
        what: [0.0, v, 0.0, 0.0],
        ..Default::default()
    }
}

/// How far a shape (its type, a, b, c…) reaches from its middle.
fn extent(kind: Type, a: f32, b: f32) -> [f32; 2] {
    match kind {
        Type::Box => [a, b],
        Type::Arc | Type::Sector | Type::Ring | Type::MagnifiedBand | Type::MagnifiedStrip => {
            [a + b; 2]
        }
        Type::Mask => [a * CORNER; 2],
        Type::Circle | Type::Squircle | Type::Pie | Type::Cone => [a; 2],
    }
}

impl Frame {
    /// The words of a frame on a surface `size` px, `bloom`: the settings let a skin's glow out past its
    /// edge, `skin`: what they make of the goo dot. A list cut short draws what came whole.
    pub fn read(&mut self, words: &[u32], size: [f32; 2], bloom: bool, skin: &Skin) {
        self.quads.clear();
        self.tiles.clear();
        self.steps.clear();
        self.dots.clear();
        self.lying.clear();
        self.glows.clear();
        (self.pass_n, self.group_n, self.open, self.size) = (0, 0, None, size);
        (self.level, self.skin) = (Level::default(), *skin);
        let mut w = Words { w: words, at: 0 };
        while w.at < words.len() {
            match w.i() {
                op::SHAPE => self.shape(&mut w, Kind::Shape),
                op::SHADOW => self.shape(&mut w, Kind::Shadow),
                op::LINE => self.line(&mut w),
                op::GLOW => self.glow(&mut w),
                op::INNER => self.inner(&mut w),
                op::PICTURE => self.picture(&mut w),
                op::GROUP => self.begin(&mut w),
                op::END => self.end(),
                op::PASS => self.pass(&mut w, bloom),
                op::GOO => self.goo(&mut w),
                op::MELT => self.melt(&mut w, bloom),
                op::GLOW_ON_DOT => self.glow_on_dot(&mut w),
                op::ON_GOO => {
                    let id = w.i();
                    self.lying.push((id, w.n()));
                }
                named if (op::LEVEL..=op::DOT).contains(&named) => self.named(named, &mut w),
                _ => break,
            }
        }
        self.end();
        self.bend_glows();
    }

    fn steps(&mut self) -> &mut Vec<Step> {
        match self.open {
            Some(_) => &mut self.groups[self.group_n - 1].steps,
            None => &mut self.steps,
        }
    }

    /// Adds `q`, with the quads before it where they draw alike.
    fn push(&mut self, mut q: Quad, kind: Kind, picture: Picture, add: bool) {
        if q.rect[2] <= q.rect[0] || q.rect[3] <= q.rect[1] {
            return;
        }
        q.what[0] = kind as i32 as f32;
        if let Some((at, ..)) = self.open {
            q.shift = [-at[0], -at[1], 0.0, 0.0];
        }
        let n = self.quads.len();
        self.quads.push(q);
        if let Some(Step::Quads {
            to,
            picture: p,
            add: a,
            ..
        }) = self.steps().last_mut()
        {
            if *to == n && *a == add && (*p == picture || picture == Picture::None) {
                *to = n + 1;
                return;
            }
            // Quads that read no picture take the next one's.
            if *to == n && *a == add && *p == Picture::None {
                (*to, *p) = (n + 1, picture);
                return;
            }
        }
        self.steps().push(Step::Quads {
            from: n,
            to: n + 1,
            picture,
            add,
        });
    }

    fn shape(&mut self, w: &mut Words, kind: Kind) {
        let v = w.f();
        let (a, b) = (w.n::<4>(), w.n::<4>());
        let (last, colour) = (w.f(), w.colour());
        let Some(t) = Type::of(v) else { return };
        let [ex, ey] = extent(t, a[2], a[3]);
        let (own, past) = match kind {
            Kind::Shadow => (last.max(0.1), SHADOW_REACH * last),
            _ => (last / 2.0, last / 2.0 + EDGE),
        };
        let q = Quad {
            rect: [
                a[0] - ex - past,
                a[1] - ey - past,
                a[0] + ex + past,
                a[1] + ey + past,
            ],
            a,
            b,
            c: [own, 0.0, 0.0, 0.0],
            colour,
            what: [0.0, v.trunc(), 0.0, 0.0],
            ..Default::default()
        };
        self.push(q, kind, Picture::None, false);
    }

    fn line(&mut self, w: &mut Words) {
        let a = w.n::<4>();
        let half = w.f() / 2.0;
        let (colour, colour2) = (w.colour(), w.colour());
        let past = half + EDGE;
        let q = Quad {
            rect: [
                a[0].min(a[2]) - past,
                a[1].min(a[3]) - past,
                a[0].max(a[2]) + past,
                a[1].max(a[3]) + past,
            ],
            a,
            c: [half, 0.0, 0.0, 0.0],
            colour,
            colour2,
            ..Default::default()
        };
        if half > 0.0 {
            self.push(q, Kind::Line, Picture::None, false);
        }
    }

    fn glow(&mut self, w: &mut Words) {
        let v = w.f();
        let at = w.n();
        let colour = w.colour();
        let squash = w.n();
        let q = glow(v.trunc(), at, colour, squash, w.n());
        self.push(q, Kind::Glow, Picture::None, false);
    }

    /// A glow bent as the goo dot on it, which may come after it: [`Frame::bend_glows`] does.
    fn glow_on_dot(&mut self, w: &mut Words) {
        let v = w.f();
        let at = w.n();
        let q = glow(v.trunc(), at, w.colour(), [0.0; 2], [0.0; 4]);
        let before = self.quads.len();
        self.push(q, Kind::Glow, Picture::None, false);
        if self.quads.len() > before {
            self.glows.push((before, at));
        }
    }

    fn bend_glows(&mut self) {
        for (k, at) in &self.glows {
            let q = &mut self.quads[*k];
            let (squash, rim) = goo::bend(&self.dots, *at);
            let bent = glow(q.what[1], *at, q.colour, squash, rim);
            (q.rect, q.b, q.c) = (bent.rect, bent.b, bent.c);
        }
    }

    fn inner(&mut self, w: &mut Words) {
        let v = w.f();
        let [x, y, r] = w.n();
        let colour = w.colour();
        let [thick, strength, focus, clarity, bloom, dim, fx, fy] = w.n();
        let add = w.on();
        let reach = INNER_REACH + if bloom > 0.0 { BLOOM_REACH } else { 0.0 };
        let q = Quad {
            rect: round(x, y, r * reach),
            a: [x, y, r, thick],
            b: [strength, focus, clarity, bloom],
            c: [fx, fy, dim, 0.0],
            colour,
            what: [0.0, v.trunc(), 0.0, 0.0],
            ..Default::default()
        };
        self.push(q, Kind::Inner, Picture::None, add);
    }

    fn picture(&mut self, w: &mut Words) {
        let id = w.i();
        let a = w.n::<4>();
        let colour = w.colour();
        let stencil = w.on();
        let q = Quad {
            rect: [a[0] - EDGE, a[1] - EDGE, a[2] + EDGE, a[3] + EDGE],
            a,
            colour,
            what: [0.0, stencil as i32 as f32, 0.0, 0.0],
            ..Default::default()
        };
        self.push(q, Kind::Picture, Picture::App(id), false);
    }

    fn begin(&mut self, w: &mut Words) {
        self.end();
        let r = w.n::<4>();
        let (opacity, tint) = (w.f(), w.i());
        // On whole pixels, no further than the surface.
        let l = r[0].max(0.0).floor();
        let t = r[1].max(0.0).floor();
        let rect = [
            l,
            t,
            r[2].min(self.size[0]).ceil().max(l),
            r[3].min(self.size[1]).ceil().max(t),
        ];
        if self.group_n == self.groups.len() {
            self.groups.push(Apart::default());
        }
        let g = &mut self.groups[self.group_n];
        g.steps.clear();
        g.at = [l, t];
        g.size = [(rect[2] - l) as u32, (rect[3] - t) as u32];
        self.group_n += 1;
        self.open = Some((rect, opacity, tint));
    }

    /// The group being read, if any, drawn where it ended.
    fn end(&mut self) {
        let Some((rect, opacity, tint)) = self.open.take() else {
            return;
        };
        let k = self.group_n - 1;
        if self.groups[k].steps.is_empty() {
            self.group_n = k;
            return;
        }
        let q = Quad {
            rect,
            a: rect,
            b: [0.0, 0.0, rect[2] - rect[0], rect[3] - rect[1]],
            colour: [0.0, 0.0, 0.0, opacity.clamp(0.0, 1.0)],
            colour2: colour(tint),
            ..Default::default()
        };
        self.push(q, Kind::Picture, Picture::Group(k), false);
    }

    /// The next pass, as it was left last frame.
    fn next_pass(&mut self) -> &mut Pass {
        if self.pass_n == self.passes.len() {
            self.passes.push(Pass::default());
        }
        self.pass_n += 1;
        &mut self.passes[self.pass_n - 1]
    }

    fn pass(&mut self, w: &mut Words, bloom: bool) {
        let p = self.next_pass();
        [p.merge, p.blend, p.edge_soft, p.dot_soft] = w.n();
        p.glow_over = w.on();
        p.liquid = w.n();
        p.bloom = bloom;
        let down = w.on();
        let finger = w.n();
        p.finger = down.then_some(finger);
        p.rim_at = w.n();
        p.rim = w.n();
        let n = w.i().max(0) as usize;
        p.count = n.min(SHAPES);
        p.shapes.clear();
        p.shapes.extend((0..p.count * FLOATS).map(|_| w.f()));
        w.at = w.at.saturating_add((n - p.count).saturating_mul(FLOATS));
    }

    fn melt(&mut self, w: &mut Words, bloom: bool) {
        self.level = Level::default();
        let p = self.next_pass();
        let mut shapes = std::mem::take(&mut p.shapes);
        shapes.clear();
        let [merge, blend, edge_soft, dot_soft] = w.n();
        let (glow_over, down, finger) = (w.on(), w.on(), w.n());
        *p = Pass {
            merge,
            blend,
            edge_soft,
            dot_soft,
            glow_over,
            bloom,
            finger: down.then_some(finger),
            shapes,
            ..Default::default()
        };
    }

    /// A goo shape said by name, into the last pass.
    fn named(&mut self, what: i32, w: &mut Words) {
        let mut spare = Pass::default();
        let p = match self.pass_n {
            0 => &mut spare,
            n => &mut self.passes[n - 1],
        };
        let level = &mut self.level;
        match what {
            op::LEVEL => {
                level.opacity = w.f().clamp(0.0, 1.0);
                level.tint = w.colour();
            }
            op::RECTANGLE => p.rectangle(level, w.colour(), w.n(), w.f()),
            op::BAND => {
                let c = w.colour();
                p.band(level, c, &band(w));
            }
            op::STRIP => {
                let c = w.colour();
                let b = Strip {
                    from: w.n(),
                    to: w.n(),
                    half: w.f(),
                    swell: swell(w),
                    out: w.n(),
                };
                p.strip(level, c, &b);
            }
            op::BACKGROUND => {
                let (c, kind) = (w.colour(), Type::of(w.f()));
                let (at, seated) = (w.n(), w.on());
                if let Some(kind) = kind {
                    p.background(level, c, kind, at, seated);
                }
            }
            _ => {
                if let Some(d) = dot(w) {
                    p.dot(level, &self.skin, &d);
                    self.dots.push(d);
                }
            }
        }
    }

    fn goo(&mut self, w: &mut Words) {
        let part = Part::of(w.f() as i32);
        let mut add = w.on();
        let (Some(part), Some(pass)) = (part, self.pass_n.checked_sub(1)) else {
            return;
        };
        if part == Part::Glow {
            add = self.skin.clear;
        }
        let from = self.tiles.len();
        tiles::tiles(&self.passes[pass], part, self.size, &mut self.tiles);
        let to = self.tiles.len();
        if to > from {
            // Goo is never dimmed as a whole: its shapes carry their level's opacity.
            self.steps.push(Step::Goo {
                pass,
                from,
                to,
                add,
            });
        }
    }
}
