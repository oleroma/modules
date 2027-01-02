//! Goo shapes by name: what an app says of a panel, a fan's band, an icon's background or the goo
//! dot, made into the numbers goo.wgsl reads ([`Pass::shapes`]). How far each reaches, which melts
//! with which, the dot's drop toward the finger, its colour and its skin's glow are worked out here.

use super::list::{Group, Pass, Type, FLOATS, SHAPES};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A rounded square's corners, of its half side.
pub const ROUNDED: f32 = 0.6;
/// Added to an accent's group for the liquid's own shapes (goo.wgsl).
const OWN: f32 = 0.25;
/// The most a rim's lobes push it out, of its radius.
pub const MOST_LOBED: f32 = 0.6;
/// The thinnest skin that glows, px, for one of a hundredth of its shape's radius or more.
const HAIR: f32 = 0.25;

/// What the settings say of the dot itself: the water's colour (its dye as alpha), its skin's glow
/// (strength, and thickness as a share of a shape's half width) and that glow's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skin {
    pub water: [f32; 4],
    pub strength: f32,
    pub thickness: f32,
    pub glow: [f32; 4],
    /// It is all clear: its glow is light only added.
    pub clear: bool,
}

/// How the shapes that follow show: how much of them, and what a dimmed level is tinted toward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub opacity: f32,
    pub tint: [f32; 4],
}

impl Default for Level {
    fn default() -> Self {
        Level {
            opacity: 1.0,
            tint: [0.0; 4],
        }
    }
}

impl Level {
    fn shown(&self, c: [f32; 4]) -> [f32; 4] {
        let k = if self.opacity < 1.0 {
            self.tint[3]
        } else {
            0.0
        };
        let mixed = |i: usize| c[i] * (1.0 - k) + self.tint[i] * k;
        [mixed(0), mixed(1), mixed(2), c[3] * self.opacity]
    }
}

/// How a strip or band swells near the finger, as its items do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swell {
    /// The finger, or for a strip the point whose place along it counts; None: not magnified.
    pub at: Option<[f32; 2]>,
    /// How many times as big it is right there, and how far off that fades out, px.
    pub most: f32,
    pub reach: f32,
    /// Px it widens each way per unit of growth.
    pub widen: f32,
}

impl Swell {
    fn grow(&self) -> f32 {
        match self.at {
            Some(_) if self.reach > 0.0 => (self.most - 1.0).max(0.0),
            _ => 0.0,
        }
    }
}

/// A fan's band, or a whole ring: round `at` at `radius`, `half` thick each way, between two angles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    pub at: [f32; 2],
    pub radius: f32,
    pub half: f32,
    pub from: f32,
    pub to: f32,
    /// Ends round, past its angles by `half`; else flat, at them.
    pub round: bool,
    pub swell: Swell,
    /// How far out a point moves per unit of growth.
    pub out: f32,
}

/// A straight strip with round ends, from the middle of one end's circle to the other's, `half` thick
/// each way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strip {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub half: f32,
    pub swell: Swell,
    /// Which way and how far a point moves per unit of growth; only across the strip.
    pub out: [f32; 2],
}

/// A round drop from a circle (x, y, r) to another.
pub type Drop = [f32; 6];

/// The goo dot: where its head is, how it rings, its tail, and the finger pulling at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub kind: Type,
    /// Its middle and radius, px.
    pub head: [f32; 3],
    /// Its squash along `angle`, and its rim's lobes round its path: three (cos, sin), four.
    pub squash: f32,
    pub angle: f32,
    pub rim: [f32; 4],
    /// The blob that follows it (radius 0: none).
    pub tail: [f32; 3],
    /// The finger that pulls a drop out of it, how much of the way there (0..1), and the furthest
    /// the drop's tip goes, in radii of the dot (0: no limit).
    pub pull: Option<[f32; 2]>,
    pub share: f32,
    pub limit: f32,
}

impl Dot {
    /// Its rim's lobes in the screen's axes, as goo.wgsl and the liquid take them.
    pub fn rim_on_screen(&self) -> [f32; 4] {
        let [x3, y3, x4, y4] = self.rim;
        let turn = |x: f32, y: f32, n: f32| {
            let (s, c) = (n * self.angle).sin_cos();
            [x * c - y * s, x * s + y * c]
        };
        let ([a, b], [c, d]) = (turn(x3, y3, 3.0), turn(x4, y4, 4.0));
        [a, b, c, d]
    }

    pub fn rings(&self) -> bool {
        self.rim != [0.0; 4]
    }

    /// The drop the finger pulls out of it: the further it stretches, the thinner its neck and the
    /// sharper its tip. None with the finger on the dot, or a drop that stays inside it.
    pub fn drop(&self) -> Option<Drop> {
        let [x, y, r] = self.head;
        let [fx, fy] = self.pull?;
        let (dx, dy) = (fx - x, fy - y);
        let far = dx.hypot(dy);
        if r <= 0.0 || self.share <= 0.0 || far.is_nan() || far <= 0.5 * r {
            return None;
        }
        let mut tip = far * self.share.min(1.0);
        if self.limit > 0.0 {
            tip = tip.min(r * self.limit);
        }
        // How drawn out it is: 0 still inside the dot, 1 three radii past it.
        let t = ((tip - r) / (3.0 * r)).clamp(0.0, 1.0);
        let end = (r * (0.4 - 0.28 * t)).max(1.0);
        let along = tip - end;
        (along > 0.0).then(|| {
            let (ux, uy) = (dx / far, dy / far);
            let neck = r * (0.8 - 0.2 * t);
            [x, y, neck, x + ux * along, y + uy * along, end]
        })
    }

    /// What the liquid fills besides the head: the drop and the tail, each from a circle to a circle.
    pub fn parts(&self) -> impl Iterator<Item = Drop> {
        let [x, y, r] = self.tail;
        let tail = (r > 0.0).then_some([x, y, r, x, y, r]);
        self.drop().into_iter().chain(tail)
    }
}

/// How far a disc of `kind` reaches from its middle, in its radii.
fn reach_of(kind: Type) -> f32 {
    match kind {
        Type::Box => 1.17,
        Type::Squircle => 1.19,
        Type::Mask => 1.42,
        _ => 1.0,
    }
}

/// A shape's rows but its colour and the last one.
struct Row {
    at: [f32; 2],
    size: [f32; 2],
    more: [f32; 4],
    kind: Type,
    reach: f32,
}

impl Pass {
    fn put(&mut self, row: Row, group: f32, extra: f32, colour: [f32; 4], last: [f32; 4]) {
        if self.count >= SHAPES {
            return;
        }
        let [x, y] = row.at;
        let [a, b] = row.size;
        self.shapes.extend([x, y, a, b]);
        self.shapes.extend(row.more);
        self.shapes
            .extend([row.kind as i32 as f32, row.reach, group, extra]);
        self.shapes.extend(colour);
        self.shapes.extend(last);
        self.count += 1;
        debug_assert_eq!(self.shapes.len(), self.count * FLOATS);
    }

    fn panel(&mut self, row: Row, level: &Level, colour: [f32; 4], last: [f32; 4]) {
        self.put(row, 0.0, 0.0, level.shown(colour), last);
    }

    /// A panel: a rounded rectangle (left, top, right, bottom).
    pub fn rectangle(&mut self, level: &Level, colour: [f32; 4], edges: [f32; 4], corner: f32) {
        let [l, t, r, b] = edges;
        let (hw, hh) = ((r - l) / 2.0, (b - t) / 2.0);
        if hw <= 0.0 || hh <= 0.0 {
            return;
        }
        let row = Row {
            at: [(l + r) / 2.0, (t + b) / 2.0],
            size: [hw, hh],
            more: [corner.min(hw).min(hh), 0.0, 0.0, 0.0],
            kind: Type::Box,
            reach: hw.hypot(hh),
        };
        self.panel(row, level, colour, [0.0; 4]);
    }

    /// A panel along an arc, or all the way round.
    pub fn band(&mut self, level: &Level, colour: [f32; 4], b: &Band) {
        let (lo, hi) = (b.from.min(b.to), b.from.max(b.to));
        let (middle, sweep) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        let grow = b.swell.grow();
        let plain = Row {
            at: b.at,
            size: [b.radius, b.half],
            more: [0.0; 4],
            kind: Type::Ring,
            reach: b.radius + b.half,
        };
        if let (Some([fx, fy]), true) = (b.swell.at, grow > 0.0) {
            let row = Row {
                more: [middle, sweep.min(PI), fx, fy],
                kind: Type::MagnifiedBand,
                reach: plain.reach + grow * (b.out + b.swell.widen),
                ..plain
            };
            // (Its last number holds both: round ends, and its widening in whole px.)
            let ends = b.round as i32 as f32 + 2.0 * b.swell.widen.max(0.0).round();
            let last = [b.swell.most, b.swell.reach, b.out, ends];
            return self.panel(row, level, colour, last);
        }
        if hi - lo >= TAU {
            return self.panel(plain, level, colour, [0.0; 4]);
        }
        let (turn, half) = ((FRAC_PI_2 - middle).sin_cos(), sweep.sin_cos());
        let row = Row {
            more: [turn.1, turn.0, half.0, half.1],
            kind: if b.round { Type::Arc } else { Type::Sector },
            ..plain
        };
        self.panel(row, level, colour, [0.0; 4]);
    }

    /// A straight panel that swells near the finger.
    pub fn strip(&mut self, level: &Level, colour: [f32; 4], s: &Strip) {
        let (dx, dy) = (s.to[0] - s.from[0], s.to[1] - s.from[1]);
        let long = dx.hypot(dy);
        let (ux, uy) = if long > 0.0 {
            (dx / long, dy / long)
        } else {
            (0.0, 1.0)
        };
        let at = [(s.from[0] + s.to[0]) / 2.0, (s.from[1] + s.to[1]) / 2.0];
        let grow = s.swell.grow();
        let finger = s.swell.at.unwrap_or(at);
        let along = (finger[0] - at[0]) * ux + (finger[1] - at[1]) * uy;
        let out = -s.out[0] * uy + s.out[1] * ux;
        let widen = s.swell.widen.max(0.0);
        let row = Row {
            at,
            size: [long / 2.0, s.half],
            more: [ux, uy, along, widen],
            kind: Type::MagnifiedStrip,
            reach: (long / 2.0).hypot(grow * out) + s.half + grow * widen,
        };
        let last = [1.0 + grow, s.swell.reach, out, 0.0];
        if s.half > 0.0 {
            self.panel(row, level, colour, last);
        }
    }

    /// An icon's background, `seated` on its panel or free of it (melting with it all round).
    pub fn background(
        &mut self,
        level: &Level,
        colour: [f32; 4],
        kind: Type,
        at: [f32; 3],
        seated: bool,
    ) {
        let [x, y, r] = at;
        if r > 0.0 && colour[3] > 0.0 && kind.is_disc() {
            let row = disc([x, y, r], kind, 0.0, 0.0);
            let last = [seated as i32 as f32, 0.0, 0.0, 0.0];
            self.put(row, 1.0, 0.0, level.shown(colour), last);
        }
    }

    /// The goo dot, in the water's colour, its skin glowing as the settings say.
    pub fn dot(&mut self, level: &Level, skin: &Skin, d: &Dot) {
        if d.head[2] <= 0.0 || !d.kind.is_disc() {
            return;
        }
        if let Some([ax, ay, ar, bx, by, br]) = d.drop() {
            let long = (bx - ax).hypot(by - ay);
            // One end inside the other is no cone: the bigger end alone.
            let row = if long <= (ar - br).abs() {
                let end = if ar >= br { [ax, ay, ar] } else { [bx, by, br] };
                disc(end, Type::Circle, 0.0, 0.0)
            } else {
                Row {
                    at: [ax, ay],
                    size: [ar, br],
                    more: [bx, by, 0.0, 0.0],
                    kind: Type::Cone,
                    reach: long + ar.max(br),
                }
            };
            self.wet(row, level, skin);
        }
        let mut head = disc(d.head, d.kind, d.squash, d.angle);
        if d.rings() {
            let [x3, y3, x4, y4] = d.rim;
            head.reach *= 1.0 + (x3.hypot(y3) + x4.hypot(y4)).min(MOST_LOBED);
            let [x, y, r] = d.head;
            self.rim_at = [x, y, r, 1.0];
            self.rim = d.rim_on_screen();
        }
        self.wet(head, level, skin);
        self.liquid = d.head;
        if d.tail[2] > 0.0 {
            self.wet(disc(d.tail, d.kind, 0.0, 0.0), level, skin);
        }
    }

    /// One of the liquid's own shapes.
    fn wet(&mut self, row: Row, level: &Level, skin: &Skin) {
        let thick = if skin.strength > 0.0 {
            skin.thickness
        } else {
            0.0
        };
        let last = if thick > 0.0 {
            let c = skin.glow.map(|v| (v.clamp(0.0, 1.0) * 255.0).round());
            [
                skin.strength,
                (thick * row.size[0]).max(HAIR * (thick / 0.01).min(1.0)),
                c[0] * 256.0 + c[1],
                c[2] * 256.0 + c[3],
            ]
        } else {
            [0.0; 4]
        };
        let group = Group::Accent as i32 as f32 + OWN;
        self.put(row, group, level.opacity, level.shown(skin.water), last);
    }
}

fn disc(at: [f32; 3], kind: Type, squash: f32, angle: f32) -> Row {
    let [x, y, r] = at;
    let boxed = kind == Type::Box;
    Row {
        at: [x, y],
        size: [r, if boxed { r } else { 0.0 }],
        more: [if boxed { ROUNDED * r } else { 0.0 }, 0.0, squash, angle],
        kind,
        reach: r * reach_of(kind) * (1.0 + squash.abs()),
    }
}

/// How much of the dot's rim a glow takes with the dot's middle `d` of the glow's radii from its own: all
/// of it within a quarter, easing to none at one, so a glow eases round as the dot leaves it.
fn follows(d: f32) -> f32 {
    let t = ((d - 0.25) / 0.75).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// The squash, its angle and the rim (screen axes) a glow (x, y, r) takes of the frame's `dots`: the
/// nearest one's, as far as it is on it.
pub fn bend(dots: &[Dot], glow: [f32; 3]) -> ([f32; 2], [f32; 4]) {
    let far = |d: &Dot| (d.head[0] - glow[0]).hypot(d.head[1] - glow[1]);
    let near = dots.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let Some(d) = near else {
        return ([0.0; 2], [0.0; 4]);
    };
    let k = follows(far(d) / glow[2].max(1.0));
    ([d.squash * k, d.angle], d.rim_on_screen().map(|v| v * k))
}

#[cfg(test)]
mod tests {
    use super::super::list::{op, Frame, Step};
    use super::*;

    const SKIN: Skin = Skin {
        water: [0.25, 0.5, 0.75, 0.8],
        strength: 0.6,
        thickness: 0.1,
        glow: [1.0, 0.5, 0.0, 1.0],
        clear: false,
    };

    fn words(op: i32, numbers: &[f32]) -> Vec<u32> {
        let mut w = vec![op as u32];
        w.extend(numbers.iter().map(|v| v.to_bits()));
        w
    }

    /// A dot at (100, 100), 20 round, stretched upward, its tail below, the finger far to the right.
    fn dot() -> Vec<u32> {
        let mut list = words(op::MELT, &[10.0, 0.0, 0.0, 0.0, 0.0, 1.0, 300.0, 100.0]);
        #[rustfmt::skip]
        list.extend(words(op::DOT, &[
            0.0, 100.0, 100.0, 20.0, 0.2, FRAC_PI_2, 0.1, 0.0, 0.0, 0.0,
            100.0, 130.0, 9.0, 1.0, 300.0, 100.0, 0.6, 4.0,
        ]));
        list
    }

    fn read(list: &[u32]) -> Frame {
        let mut f = Frame::default();
        f.read(list, [400.0; 2], false, &SKIN);
        f
    }

    #[test]
    fn a_dot_makes_its_drop_head_and_tail_as_swipely_did() {
        let f = read(&dot());
        let p = &f.passes[0];
        assert_eq!(p.count, 3);
        let shape = |k: usize| &p.shapes[k * FLOATS..(k + 1) * FLOATS];
        // The tip stops at 4 radii; the drop is all the way drawn out (t = 1).
        let drop = shape(0);
        assert_eq!(drop[8], Type::Cone as i32 as f32);
        for (got, want) in drop.iter().zip([100.0, 100.0, 12.0, 2.4, 177.6, 100.0]) {
            assert!((got - want).abs() < 1e-3, "{got} for {want}");
        }
        let head = shape(1);
        assert_eq!(&head[..3], &[100.0, 100.0, 20.0]);
        assert!((head[9] - 20.0 * 1.2 * 1.1).abs() < 1e-3, "its reach");
        assert_eq!(head[10], 2.25, "the liquid's own");
        assert_eq!(&head[12..16], &SKIN.water);
        assert!((head[17] - 2.0).abs() < 1e-5, "its skin, px");
        assert_eq!(&head[18..], &[255.0 * 256.0 + 128.0, 255.0]);
        assert_eq!(&shape(2)[..3], &[100.0, 130.0, 9.0]);
        assert_eq!(p.liquid, [100.0, 100.0, 20.0]);
        // Three lobes a quarter turn round its path: cos 3a turns into -sin 3a.
        assert_eq!(p.rim_at, [100.0, 100.0, 20.0, 1.0]);
        assert!(p.rim[0].abs() < 1e-6 && (p.rim[1] + 0.1).abs() < 1e-6);
        // The liquid fills the drop and the tail.
        assert_eq!(f.dots[0].parts().count(), 2);
    }

    #[test]
    fn a_clear_skins_glow_is_only_added_whatever_the_app_says() {
        let adds = |clear: bool, part: f32, said: f32| {
            let mut list = dot();
            list.extend(words(op::GOO, &[part, said]));
            let mut f = Frame::default();
            f.read(&list, [400.0; 2], false, &Skin { clear, ..SKIN });
            match f.steps[..] {
                [Step::Goo { add, .. }] => add,
                _ => panic!("one step: {:?}", f.steps),
            }
        };
        let (dot, glow) = (2.0, 3.0);
        assert!(adds(true, glow, 0.0) && !adds(false, glow, 1.0));
        assert!(adds(false, dot, 1.0) && !adds(true, dot, 0.0));
    }

    #[test]
    fn a_finger_on_the_dot_pulls_nothing() {
        let d = read(&dot()).dots[0];
        let near = Dot {
            pull: Some([108.0, 100.0]),
            ..d
        };
        assert_eq!(near.drop(), None);
        assert_eq!(Dot { pull: None, ..d }.drop(), None);
        assert_eq!(Dot { share: 0.0, ..d }.drop(), None);
    }

    /// Swipely kept the last frame's rims to bend the glow behind an icon.
    #[test]
    fn a_glow_bends_as_the_dot_on_it_though_the_dot_comes_later() {
        let glow = |x: f32| {
            let mut w = words(op::GLOW_ON_DOT, &[0.0, x, 100.0, 20.0]);
            w.push(0xFFFF_FFFF);
            w
        };
        let bent = |x: f32| {
            let mut list = glow(x);
            list.extend(dot());
            read(&list).quads[0]
        };
        assert_eq!(bent(100.0).c[0], 0.2, "right under it");
        assert!(bent(112.0).c[0] > 0.0 && bent(112.0).c[0] < 0.2, "near it");
        assert_eq!(bent(121.0).c[0], 0.0, "off it");
        assert!(bent(100.0).rect[2] > bent(121.0).rect[2] - 21.0);
    }

    #[test]
    fn a_dimmed_level_is_tinted_and_see_through() {
        let level = Level {
            opacity: 0.5,
            tint: [1.0, 0.0, 0.0, 0.5],
        };
        assert_eq!(level.shown([0.0, 0.0, 1.0, 1.0]), [0.5, 0.0, 0.5, 0.5]);
        let whole = Level {
            opacity: 1.0,
            ..level
        };
        assert_eq!(whole.shown([0.0, 0.0, 1.0, 1.0]), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_band_is_a_ring_an_arc_or_swells() {
        let kinds = |from: f32, to: f32, round: bool, finger: bool| {
            let mut p = Pass::default();
            let b = Band {
                radius: 100.0,
                half: 10.0,
                from,
                to,
                round,
                swell: Swell {
                    at: finger.then_some([90.0, 0.0]),
                    most: 1.5,
                    reach: 50.0,
                    widen: 8.0,
                },
                out: 20.0,
                ..Default::default()
            };
            p.band(&Level::default(), [1.0; 4], &b);
            (Type::of(p.shapes[8]).unwrap(), p.shapes[9], p.shapes[19])
        };
        assert_eq!(kinds(0.0, 7.0, true, false), (Type::Ring, 110.0, 0.0));
        assert_eq!(kinds(1.0, 0.0, true, false), (Type::Arc, 110.0, 0.0));
        assert_eq!(kinds(0.0, 1.0, false, false), (Type::Sector, 110.0, 0.0));
        let swelling = (Type::MagnifiedBand, 124.0, 17.0);
        assert_eq!(kinds(0.0, 1.0, true, true), swelling);
    }

    #[test]
    fn named_shapes_with_no_pass_or_too_many_are_left_out() {
        let box_ = {
            let mut w = vec![op::RECTANGLE as u32, 0xFFFF_FFFF];
            w.extend([0.0f32, 0.0, 9.0, 9.0, 2.0].map(f32::to_bits));
            w
        };
        assert_eq!(read(&box_).pass_n, 0);
        let mut list = words(op::MELT, &[0.0; 8]);
        (0..70).for_each(|_| list.extend(&box_));
        assert_eq!(read(&list).passes[0].count, SHAPES);
    }
}
