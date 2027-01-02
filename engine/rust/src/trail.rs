//! The goo accent's motion along a row of items: where it is drawn, as a fractional item index.
//!
//! Port of swipely `menu/GooTrail.kt` (all but the `BodyDrive` it holds for the liquid, which is
//! the app's to feed: see `drive.rs`). Same `f32` state and the
//! same order of operations, so a scene gives swipely's numbers (`engine/spec/trail`).

// `!(a > b)` is kept as swipely writes it: true for NaN, which `a <= b` is not.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::body::GelBody;
use crate::physics::GooPhysics;
use crate::taps::BounceTaps;

/// Kotlin's `exp`, `cos` and `sin` on a `Float` go through `double`; so do these.
#[inline]
fn exp(x: f32) -> f32 {
    (x as f64).exp() as f32
}
#[inline]
fn cos(x: f32) -> f32 {
    (x as f64).cos() as f32
}
#[inline]
fn sin(x: f32) -> f32 {
    (x as f64).sin() as f32
}

/// A row of items as it is on the screen now: each one's middle and the radius of the dot on it, px.
#[derive(Clone, Copy, Debug, Default)]
pub struct Row<'a> {
    pub xs: &'a [f32],
    pub ys: &'a [f32],
    pub rs: &'a [f32],
    /// How big the dot is drawn, of those radii.
    pub scale: f32,
    /// A point outside the row the dot comes from when it lights up (x, y, and its radius there): a
    /// fan's hub.
    pub from: Option<[f32; 3]>,
}

/// Where a [`GooTrail`]'s dot is on the screen this frame, and how its body bends it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placed {
    /// Its head and the blob that follows it (x, y, radius, px; a tail of 0: none).
    pub head: [f32; 3],
    pub tail: [f32; 3],
    /// Its squash along `angle`, and its rim's lobes round that path: three (cos, sin), four.
    pub squash: f32,
    pub angle: f32,
    pub rim: [f32; 4],
    /// How far its body went this step, px; how many of its radii an item is from the next.
    pub moved: [f32; 2],
    pub per_item: f32,
    /// Still on its way from outside the row.
    pub arriving: bool,
}

impl Placed {
    /// The head at `at`, `r` px round before its body breathes and its lobes take their area.
    fn bind(&mut self, at: [f32; 2], r: f32, t: &GooTrail, rings: bool) {
        let size = if rings && t.rimmed() {
            t.rim_size()
        } else {
            1.0
        };
        self.head = [at[0], at[1], r * t.bounce * size];
    }
}

/// The goo accent's motion along a row of items (swipely's goo dot): its head runs quickly to the
/// hovered item and its tail follows more slowly; drawn as two melting blobs, the accent stretches
/// from one item to the next and snaps together there. `size` grows it in when something is
/// hovered and shrinks it away when nothing is.
///
/// Where the head is going is the frame its gel [`body`](GooTrail::body) swings in: each snap kicks
/// the body, which carries the head past the item and back and flattens it on landing.
#[derive(Clone, Debug)]
pub struct GooTrail {
    pos: f32,
    tail: f32,
    size: f32,
    time: i64,
    moving: bool,
    target: i32,
    snapped: bool,
    way: f32,
    offset: f32,
    bounce: f32,
    squash: f32,
    rim3x: f32,
    rim3y: f32,
    rim4x: f32,
    rim4y: f32,
    pushed: [f32; GelBody::RIMS + 1],
    /// Its gel body: kicked by each snap, it keeps its momentum from one snap to the next.
    pub body: GelBody,
    head_before: f32,
    step_ms: f32,
    jumped: bool,
    finger_speed: f32,
    /// Whether it is on an item, and since when, ms.
    lit: bool,
    lit_at: i64,
}

impl Default for GooTrail {
    fn default() -> Self {
        Self {
            pos: 0.0,
            tail: 0.0,
            size: 0.0,
            time: 0,
            moving: false,
            target: -1,
            snapped: false,
            way: 0.0,
            offset: 0.0,
            bounce: 1.0,
            squash: 0.0,
            rim3x: 0.0,
            rim3y: 0.0,
            rim4x: 0.0,
            rim4y: 0.0,
            pushed: [0.0; GelBody::RIMS + 1],
            body: GelBody::new(),
            head_before: 0.0,
            step_ms: 0.0,
            jumped: false,
            finger_speed: f32::NAN,
            lit: false,
            lit_at: 0,
        }
    }
}

impl GooTrail {
    /// Time constants, ms: the head is nearly there in three frames.
    pub const HEAD_MS: f32 = 16.0;
    pub const TAIL_MS: f32 = 42.0;
    pub const SIZE_MS: f32 = 22.0;
    const FRAME_MS: f32 = 8.3;
    /// A frame older than this, ms, no longer says what the body does or how fast the finger moves (`cue`).
    pub const CUE_FRAME_MS: i64 = 100;
    /// The longest frame the accent steps over at once, ms: a stall doesn't jump it.
    pub const MAX_STEP_MS: f32 = 50.0;
    /// How far full Elasticity throws the head past the item at one swing, in items, and how much
    /// one swing of the rim flattens it at full Softness.
    pub const OVERSHOOT: f32 = 0.35;
    pub const FLATTEN: f32 = 0.35;
    /// The head's overshoot is as the body has it up to `OFFSET_KNEE` items, never past `OFFSET_TOP`.
    pub const OFFSET_KNEE: f32 = 0.4;
    pub const OFFSET_TOP: f32 = 0.6;
    /// The rim's swing as it is up to `FLAT_KNEE`, never past `FLAT_TOP`.
    pub const FLAT_KNEE: f32 = 1.0;
    pub const FLAT_TOP: f32 = 1.5;
    /// The rim's lobes and its breathing as they are up to `RIM_KNEE` swings, never past `RIM_TOP`.
    pub const RIM_KNEE: f32 = 0.7;
    pub const RIM_TOP: f32 = 1.0;
    /// The most the lobes bend the rim by, of its radius, all told.
    pub const RIM_MOST: f32 = 0.37;
    /// How fast the liquid's flow tugs the core, and its motion at the wall drives the rim, a second.
    pub const TUG_RATE: f32 = 6.0;
    pub const RIM_RATE: f32 = 10.0;
    /// How long it takes from a point outside the row to its first item, ms, and how much thinner it
    /// is halfway.
    pub const JUMP_MS: f32 = 110.0;
    pub const JUMP_THIN: f32 = 0.3;

    pub fn new() -> Self {
        Self::default()
    }

    /// Where the head is drawn: on its way, plus its overshoot.
    pub fn head(&self) -> f32 {
        self.pos + self.offset
    }
    pub fn tail(&self) -> f32 {
        self.tail
    }
    pub fn size(&self) -> f32 {
        self.size
    }
    /// Its size, per its own (breathing).
    pub fn bounce(&self) -> f32 {
        self.bounce
    }
    /// Its squash along its path (0 round, more stretched, less flattened).
    pub fn squash(&self) -> f32 {
        self.squash
    }
    /// Its rim's lobes as shares of its radius: three along its path and a quarter of a lobe round, and four.
    pub fn rim3x(&self) -> f32 {
        self.rim3x
    }
    pub fn rim3y(&self) -> f32 {
        self.rim3y
    }
    pub fn rim4x(&self) -> f32 {
        self.rim4x
    }
    pub fn rim4y(&self) -> f32 {
        self.rim4y
    }
    pub fn rimmed(&self) -> bool {
        self.rim3x != 0.0 || self.rim3y != 0.0 || self.rim4x != 0.0 || self.rim4y != 0.0
    }
    /// How much smaller its radius is drawn so its lobes keep its area.
    pub fn rim_size(&self) -> f32 {
        1.0 / (1.0
            + 0.5
                * (self.rim3x * self.rim3x
                    + self.rim3y * self.rim3y
                    + self.rim4x * self.rim4x
                    + self.rim4y * self.rim4y))
            .sqrt()
    }
    /// Which way along the row it last moved: -1 back, 1 on, 0 not yet.
    pub fn direction(&self) -> f32 {
        self.way
    }
    /// Where the head was before the last step, and how long that step was, ms.
    pub fn head_before(&self) -> f32 {
        self.head_before
    }
    pub fn step_ms(&self) -> f32 {
        self.step_ms
    }
    /// How fast the finger moved along the row at the last step, items a second (NaN unknown).
    pub fn finger_speed(&self) -> f32 {
        self.finger_speed
    }

    fn no_rim(&mut self) {
        self.rim3x = 0.0;
        self.rim3y = 0.0;
        self.rim4x = 0.0;
        self.rim4y = 0.0;
    }

    /// The liquid inside pushes the body back over `dt_s` seconds: `flow_along` is how fast it flows
    /// along the dot's path next to the dot, radii a second (`per_item` radii to an item); `push` how
    /// it moves at the wall, shape by shape, in screen axes, the path at `angle` (`None`: not known).
    #[allow(clippy::too_many_arguments)]
    pub fn liquid_push(
        &mut self,
        physics: &GooPhysics,
        flow_along: f32,
        per_item: f32,
        push: Option<&[f32; 6]>,
        angle: f32,
        dt_s: f32,
        lobes: i32,
    ) {
        let l = physics.liquid_rim;
        if l <= 0.0 || !self.snapped || !(dt_s > 0.0) {
            return;
        }
        let dt = dt_s.min(0.05);
        if physics.overshoot > 0.0 && per_item > 0.05 && flow_along.is_finite() {
            self.body.tug(
                l * Self::TUG_RATE * dt * flow_along
                    / (Self::OVERSHOOT * physics.overshoot * per_item),
            );
        }
        let Some(push) = push else { return };
        if physics.squash <= 0.0 {
            return;
        }
        let k = l * physics.skin_yield() * 1f32.min(Self::RIM_RATE * dt);
        self.pushed = [0.0; GelBody::RIMS + 1];
        let gain = physics.squash * physics.rim;
        if gain > 0.02 {
            if lobes >= 3 {
                let c = cos(3.0 * angle);
                let s = sin(3.0 * angle);
                self.pushed[GelBody::RIM3] = k * (push[0] * c + push[1] * s)
                    / (gain * crate::tune::get(crate::tune::K::RIM3_K));
                self.pushed[GelBody::RIM3 + 1] = k * (-push[0] * s + push[1] * c)
                    / (gain * crate::tune::get(crate::tune::K::RIM3_K));
            }
            if lobes >= 4 {
                let c = cos(4.0 * angle);
                let s = sin(4.0 * angle);
                self.pushed[GelBody::RIM4] = k * (push[2] * c + push[3] * s)
                    / (gain * crate::tune::get(crate::tune::K::RIM4_K));
                self.pushed[GelBody::RIM4 + 1] = k * (-push[2] * s + push[3] * c)
                    / (gain * crate::tune::get(crate::tune::K::RIM4_K));
            }
        }
        let breath = physics.squash * physics.breath;
        if breath > 0.02 {
            self.pushed[GelBody::BREATH] =
                k * push[4] / (breath * crate::tune::get(crate::tune::K::BREATH_K));
        }
        // Drawn out along its path is flat the other way.
        if physics.squash > 0.02 {
            self.pushed[GelBody::RIMS] = -k * push[5] / (Self::FLATTEN * physics.squash);
        }
        for q in self.pushed.iter_mut() {
            if !q.is_finite() {
                *q = 0.0;
            }
        }
        let pushed = self.pushed;
        self.body.push(&pushed);
    }

    /// A tick is about to play for item `to` (-1: none), at `now`, ms: tells the haptics (`taps`)
    /// what the next [`step`](Self::step) does to the body, the snap it makes of it and how hard, by
    /// the finger's speed as the last frame had it. Without `physics` there is no body, and no taps.
    pub fn cue(&self, to: i32, physics: Option<&GooPhysics>, now: i64, taps: &mut BounceTaps) {
        let Some(physics) = physics else {
            taps.clear();
            return;
        };
        let snap = to >= 0 && self.target >= 0 && to != self.target && self.size > 0.5;
        let recent = (0..=Self::CUE_FRAME_MS).contains(&now.wrapping_sub(self.time));
        let kick = if snap {
            (if to > self.target { 1.0 } else { -1.0 })
                * physics.throw_gain(if recent { self.finger_speed } else { f32::NAN })
        } else {
            0.0
        };
        let ringing = self.body.awake() && recent;
        taps.cue(
            now,
            if ringing { self.body.swing() } else { 0.0 },
            if ringing { self.body.swing_vel() } else { 0.0 },
            physics.hz,
            physics.settle_ms,
            kick,
            physics.carry,
            physics.build_top,
        );
    }

    /// Forgets the motion: the next step puts the accent straight where it belongs.
    pub fn reset(&mut self) {
        self.finger_speed = f32::NAN;
        self.time = 0;
        self.size = 0.0;
        self.lit = false;
        self.moving = false;
        self.target = -1;
        self.snapped = false;
        self.offset = 0.0;
        self.bounce = 1.0;
        self.squash = 0.0;
        self.no_rim();
        self.body.reset();
        self.head_before = self.head();
        self.step_ms = 0.0;
    }

    /// Moves toward item `to` (-1: none) for the frame at `now`, ms, its body ringing with `physics`
    /// (`None`: none) as it snaps to the next item, kicked harder the faster the finger moves along
    /// the row (`finger_items`, items a second; NaN unknown). `rim_lobes` is the animation
    /// quality's most lobes (swipely `AnimQuality.rimLobes`). True while it still moves.
    pub fn step(
        &mut self,
        to: i32,
        now: i64,
        physics: Option<&GooPhysics>,
        finger_items: f32,
        rim_lobes: i32,
    ) -> bool {
        let before = self.head();
        let moved = self.glide(to, now, finger_items);
        let snap = self.snap_to(to);
        let lag = (self.pos - self.tail).abs();
        self.ring(before, moved, snap, lag, physics, rim_lobes)
    }

    /// The first part of a step: the head, tail and size ease on toward item `to`.
    fn glide(&mut self, to: i32, now: i64, finger_items: f32) -> bool {
        if to >= 0 && !self.lit {
            self.lit_at = now;
        }
        self.lit = to >= 0;
        self.jumped = false;
        self.finger_speed = finger_items;
        self.step_to(to, now)
    }

    /// The second: whether it snaps to `to` from another item.
    fn snap_to(&mut self, to: i32) -> bool {
        let mut snap = false;
        if to >= 0 && to != self.target {
            if self.target >= 0 && self.size > 0.5 {
                snap = true;
                self.snapped = true;
                self.way = if to > self.target { 1.0 } else { -1.0 };
            }
            self.target = to;
        }
        snap
    }

    /// The last: its body rings on, kicked by a `snap`, and says how the dot is thrown, squashed and
    /// bent. `before`: the head before the step; `moved`: whether it was still on its way; `lag`: how
    /// far the tail is behind, items.
    fn ring(
        &mut self,
        before: f32,
        moved: bool,
        snap: bool,
        lag: f32,
        physics: Option<&GooPhysics>,
        rim_lobes: i32,
    ) -> bool {
        let now = self.time;
        self.offset = 0.0;
        self.bounce = 1.0;
        self.squash = 0.0;
        self.no_rim();
        let Some(physics) = physics else {
            self.body.reset();
            self.head_before = if self.jumped { self.head() } else { before };
            return moved;
        };
        self.body.configure(physics.hz, physics.settle_ms);
        self.body
            .rim_springs(physics.tension, physics.mode_damp, physics.skin_tension);
        self.body.advance_to(now);
        let breathes = physics.breath > 0.0 && physics.squash > 0.0;
        if snap {
            self.body.kick(
                self.way,
                physics.throw_gain(self.finger_speed),
                physics.carry,
                physics.build_top,
                physics.lobes(rim_lobes),
                breathes,
            );
        }
        if !self.lit || !self.snapped {
            self.head_before = if self.jumped { self.head() } else { before };
            return moved;
        }
        // Its rim's lobes and its size, as Softness and Rim wobble show them.
        let lobes = physics.squash * physics.rim;
        if lobes > 0.0 {
            let r = &self.body.rim;
            let lim = |x: f32| GelBody::limit(x, Self::RIM_KNEE, Self::RIM_TOP);
            self.rim3x = lobes * crate::tune::get(crate::tune::K::RIM3_K) * lim(r[GelBody::RIM3]);
            self.rim3y =
                lobes * crate::tune::get(crate::tune::K::RIM3_K) * lim(r[GelBody::RIM3 + 1]);
            self.rim4x = lobes * crate::tune::get(crate::tune::K::RIM4_K) * lim(r[GelBody::RIM4]);
            self.rim4y =
                lobes * crate::tune::get(crate::tune::K::RIM4_K) * lim(r[GelBody::RIM4 + 1]);
        }
        if breathes {
            self.bounce = 1.0
                + physics.squash
                    * physics.breath
                    * crate::tune::get(crate::tune::K::BREATH_K)
                    * GelBody::limit(
                        self.body.rim[GelBody::BREATH],
                        Self::RIM_KNEE,
                        Self::RIM_TOP,
                    );
        }
        // Thrown past the item and back; never so far it reads as the next item.
        self.offset = GelBody::limit(
            physics.overshoot * Self::OVERSHOOT * self.body.swing(),
            Self::OFFSET_KNEE,
            Self::OFFSET_TOP,
        );
        // Drawn out along its path while the tail lags, flattened as it lands.
        self.squash = physics.squash
            * ((lag * 0.8).min(0.7)
                - Self::FLATTEN
                    * GelBody::limit(self.body.flat(), Self::FLAT_KNEE, Self::FLAT_TOP));
        self.head_before = if self.jumped { self.head() } else { before };
        moved || self.body.awake()
    }

    /// How far it is on its way from a point outside the row ([`Row::from`]) to the item it lit up
    /// on, 0 to 1, slowing down as it gets there.
    fn arrival(&self) -> f32 {
        let gone = (self.time - self.lit_at) as f32 / Self::JUMP_MS;
        1.0 - (1.0 - gone.clamp(0.0, 1.0)).powi(3)
    }

    /// Where the dot is on the screen, along `row`.
    pub fn place(&self, row: &Row) -> Placed {
        let n = row.xs.len().min(row.ys.len()).min(row.rs.len());
        let at = |v: &[f32], f: f32| Self::at(v, n, f);
        let on = |f: f32| [at(row.xs, f), at(row.ys, f)];
        let (head, before) = (on(self.head()), on(self.head_before));
        let mut p = Placed {
            moved: [head[0] - before[0], head[1] - before[1]],
            ..Default::default()
        };
        // Its path where it is, and how long an item is there.
        const NEAR: f32 = 0.05;
        let near = if self.way < 0.0 { -NEAR } else { NEAR };
        let (ahead, behind) = (on(self.head() + near), on(self.head() - near));
        let (px, py) = (ahead[0] - behind[0], ahead[1] - behind[1]);
        let item = px.hypot(py) / (2.0 * NEAR);
        let (mut r, mut head) = (at(row.rs, self.head()) * self.size, head);
        if let Some([x, y, from]) = row.from {
            let k = self.arrival();
            head = [x + (head[0] - x) * k, y + (head[1] - y) * k];
            // Drawn thin halfway.
            r = (from + (r - from) * k) * (1.0 - Self::JUMP_THIN * sin(std::f32::consts::PI * k));
            p.arriving = k < 1.0;
        }
        let tail = on(self.tail);
        let tail_r = self.tail_r(at(row.rs, self.tail)) * self.size * row.scale;
        p.tail = [tail[0], tail[1], tail_r];
        if n > 1 {
            self.shape(&mut p, py.atan2(px));
        }
        p.bind(head, r * row.scale, self, n > 1);
        p.per_item = if n > 1 {
            item / (r * row.scale).max(1.0)
        } else {
            0.0
        };
        p
    }

    /// How its body bends it, along `angle`.
    fn shape(&self, p: &mut Placed, angle: f32) {
        p.angle = angle;
        p.squash = self.squash;
        p.rim = [self.rim3x, self.rim3y, self.rim4x, self.rim4y];
    }

    fn step_to(&mut self, to: i32, now: i64) -> bool {
        if self.time == 0 {
            if to >= 0 {
                self.pos = to as f32;
                self.tail = self.pos;
            }
            self.size = if to >= 0 { 1.0 } else { 0.0 };
            self.time = now;
            self.moving = false;
            self.jumped = true;
            self.step_ms = 0.0;
            return false;
        }
        // After a rest the first step is one frame's, not the whole pause's.
        let mut dt = ((now - self.time) as f32).clamp(0.0, Self::MAX_STEP_MS);
        if !self.moving {
            dt = dt.min(Self::FRAME_MS);
        }
        self.time = now;
        self.step_ms = dt;
        if to >= 0 {
            // From nothing it grows in where it is going.
            if self.size < 0.05 {
                self.pos = to as f32;
                self.tail = self.pos;
                self.jumped = true;
            }
            let t = to as f32;
            self.pos = approach(self.pos, t, dt, Self::HEAD_MS);
            self.tail = approach(self.tail, t, dt, Self::TAIL_MS);
            self.size = approach(self.size, 1.0, dt, Self::SIZE_MS);
            self.moving =
                (self.pos - t).abs() > 0.002 || (self.tail - t).abs() > 0.002 || self.size < 0.998;
        } else {
            self.size = approach(self.size, 0.0, dt, Self::SIZE_MS);
            self.moving = self.size > 0.002;
        }
        if !self.moving {
            if to >= 0 {
                self.pos = to as f32;
                self.tail = self.pos;
                self.size = 1.0;
            } else {
                self.size = 0.0;
            }
        }
        self.moving
    }

    /// Radius of the tail's blob for a head of radius `r`: none once it caught up.
    pub fn tail_r(&self, r: f32) -> f32 {
        r * 1f32.min((self.head() - self.tail).abs() * 1.5) * 0.9
    }

    /// `xs`' value at fractional index `f` of `n`, straight between its neighbours.
    pub fn at(xs: &[f32], n: usize, f: f32) -> f32 {
        if n == 0 {
            return 0.0;
        }
        let i0 = (f.floor() as i32).clamp(0, n as i32 - 1) as usize;
        let i1 = (i0 + 1).min(n - 1);
        let t = (f - i0 as f32).clamp(0.0, 1.0);
        xs[i0] + (xs[i1] - xs[i0]) * t
    }
}

/// The goo dot over items in two directions (a grid's): [`GooTrail`]'s motion, its body thrown the
/// way each snap goes. The trail it steps keeps the body, its size and its clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plane {
    head: [f32; 2],
    tail: [f32; 2],
    before: [f32; 2],
    /// The item it is on or going to, where that is, and its place in the row of all it snapped to.
    item: i32,
    target: [f32; 2],
    snaps: i32,
    angle: f32,
    /// From an item to the next, px.
    pitch: f32,
}

/// Where a [`Plane`] goes this frame: item `to` (-1: none) at `at`, px, its items `pitch` px apart;
/// the finger's velocity, px a second (NaN unknown).
#[derive(Clone, Copy, Debug)]
pub struct Toward {
    pub to: i32,
    pub at: [f32; 2],
    pub pitch: f32,
    pub finger: [f32; 2],
}

impl Plane {
    /// How fast the finger goes along a path at `angle`, items a second.
    fn finger(&self, t: &Toward, angle: f32) -> f32 {
        let (s, c) = angle.sin_cos();
        (t.finger[0] * c + t.finger[1] * s).abs() / t.pitch.max(1.0)
    }

    /// Moves `trail`'s dot for the frame at `now`, ms, as [`GooTrail::step`] does along a row.
    pub fn step(
        &mut self,
        trail: &mut GooTrail,
        t: &Toward,
        now: i64,
        physics: Option<&GooPhysics>,
        rim_lobes: i32,
    ) -> bool {
        let fresh = trail.time == 0;
        if fresh {
            *self = Plane::default();
        }
        let was = self.drawn(trail);
        self.pitch = t.pitch.max(1.0);
        let on = t.to >= 0;
        let other = on && (self.snaps == 0 || t.to != self.item);
        if other {
            let (dx, dy) = (t.at[0] - self.target[0], t.at[1] - self.target[1]);
            if self.snaps > 0 && dx.hypot(dy) > 1e-3 {
                let angle = dy.atan2(dx);
                trail.body.turn(angle - self.angle);
                self.angle = angle;
            }
            self.item = t.to;
            self.snaps += 1;
        }
        if on {
            self.target = t.at;
        }
        let place = if on { self.snaps } else { -1 };
        let mut moved = trail.glide(place, now, self.finger(t, self.angle));
        if trail.jumped && on {
            (self.head, self.tail) = (self.target, self.target);
        }
        let [hx, hy] = self.head;
        let [tx, ty] = self.tail;
        if on {
            let to = self.target;
            let ease =
                |v: [f32; 2], tau: f32| [0, 1].map(|k| approach(v[k], to[k], trail.step_ms, tau));
            self.head = ease([hx, hy], GooTrail::HEAD_MS);
            self.tail = ease([tx, ty], GooTrail::TAIL_MS);
            let far = (self.tail[0] - to[0]).hypot(self.tail[1] - to[1]);
            if far < 0.002 * self.pitch {
                (self.head, self.tail) = (to, to);
            } else {
                // (The items may move under it, so it can lag with no snap.)
                trail.moving = true;
                moved = true;
            }
        }
        let snap = trail.snap_to(place);
        let lag = self.lag();
        let on_its_way = trail.ring(0.0, moved, snap, lag, physics, rim_lobes);
        self.before = if trail.jumped { self.drawn(trail) } else { was };
        on_its_way
    }

    /// How far the tail is behind, items.
    fn lag(&self) -> f32 {
        (self.head[0] - self.tail[0]).hypot(self.head[1] - self.tail[1]) / self.pitch.max(1.0)
    }

    /// Where the head is drawn: on its way, plus how far its body throws it.
    fn drawn(&self, trail: &GooTrail) -> [f32; 2] {
        let (s, c) = self.angle.sin_cos();
        let far = trail.offset * self.pitch;
        [self.head[0] + c * far, self.head[1] + s * far]
    }

    /// What the haptics are told before the tick of item `t.to` plays ([`GooTrail::cue`]).
    pub fn cue(
        &self,
        trail: &GooTrail,
        to: i32,
        physics: Option<&GooPhysics>,
        now: i64,
        taps: &mut BounceTaps,
    ) {
        let place = match to {
            _ if to < 0 => -1,
            _ if self.snaps > 0 && to == self.item => self.snaps,
            _ => self.snaps + 1,
        };
        trail.cue(place, physics, now, taps);
    }

    /// Where the dot is on the screen, `r` px round on its item, drawn `scale` times as big.
    pub fn place(&self, trail: &GooTrail, r: f32, scale: f32) -> Placed {
        let head = self.drawn(trail);
        let r = r * trail.size * scale;
        let gone = (head[0] - self.tail[0]).hypot(head[1] - self.tail[1]) / self.pitch.max(1.0);
        let mut p = Placed {
            tail: [self.tail[0], self.tail[1], r * (gone * 1.5).min(1.0) * 0.9],
            moved: [head[0] - self.before[0], head[1] - self.before[1]],
            per_item: self.pitch / r.max(1.0),
            ..Default::default()
        };
        trail.shape(&mut p, self.angle);
        p.bind(head, r, trail, true);
        p
    }
}

fn approach(v: f32, to: f32, dt: f32, tau: f32) -> f32 {
    to + (v - to) * exp(-dt / tau)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn physics() -> GooPhysics {
        GooPhysics {
            overshoot: 1.0,
            squash: 1.0,
            hz: 5.0,
            settle_ms: 200.0,
            throw_k: 0.0,
            carry: 1.0,
            build_top: 2.0,
            tension: 0.0,
            mode_damp: 0.0,
            rim: 1.0,
            breath: 1.0,
            liquid_rim: 0.0,
            skin_tension: 0.0,
        }
    }

    const N: f32 = f32::NAN;

    #[test]
    fn over_a_plane_it_moves_along_a_line_as_in_a_row() {
        let p = physics();
        let xs: Vec<f32> = (0..4).map(|k| 50.0 + 60.0 * k as f32).collect();
        let (ys, rs) = ([20.0; 4], [15.0; 4]);
        let row = Row {
            xs: &xs,
            ys: &ys,
            rs: &rs,
            scale: 1.0,
            from: None,
        };
        let (mut along, mut trail, mut plane) =
            (GooTrail::new(), GooTrail::new(), Plane::default());
        for k in 0..60 {
            let to = (k / 15) % 4;
            let now = 1000 + 8 * k as i64;
            along.step(to, now, Some(&p), N, 4);
            let t = Toward {
                to,
                at: [xs[to as usize], 20.0],
                pitch: 60.0,
                finger: [N, N],
            };
            plane.step(&mut trail, &t, now, Some(&p), 4);
            let (a, b) = (along.place(&row), plane.place(&trail, 15.0, 1.0));
            for (x, y) in a.head.iter().zip(&b.head).chain(a.tail.iter().zip(&b.tail)) {
                // (A row's dot stops at its last item; over a plane there is no last one.)
                assert!(k >= 45 || (x - y).abs() < 0.3, "{k}: {a:?} {b:?}");
            }
            assert!((a.squash - b.squash).abs() < 0.02, "{k}: {a:?} {b:?}");
        }
    }

    #[test]
    fn a_turn_throws_it_the_new_way_and_keeps_its_rims_lobes_where_they_are() {
        let p = physics();
        let (mut trail, mut plane) = (GooTrail::new(), Plane::default());
        let mut go = |to: i32, at: [f32; 2], now: i64| {
            let t = Toward {
                to,
                at,
                pitch: 60.0,
                finger: [N, N],
            };
            plane.step(&mut trail, &t, now, Some(&p), 4);
            plane.place(&trail, 15.0, 1.0)
        };
        go(0, [0.0, 0.0], 1000);
        for k in 1..8 {
            go(1, [60.0, 0.0], 1000 + 8 * k);
        }
        // Down: thrown past the item below, and hardly to the side any more.
        let mut most: f32 = 0.0;
        for k in 8..40 {
            let at = go(7, [60.0, 60.0], 1000 + 8 * k);
            most = most.max(at.head[1]);
            assert!((at.angle - 90f32.to_radians()).abs() < 1e-4);
        }
        assert!(most > 70.0, "{most}");
        // None: it shrinks away where it is.
        let mut gone = go(-1, [0.0, 0.0], 1400);
        for k in 0..40 {
            gone = go(-1, [0.0, 0.0], 1408 + 8 * k);
        }
        assert_eq!(gone.head[2], 0.0);
    }

    #[test]
    fn it_comes_out_of_a_point_outside_the_row() {
        let (xs, ys, rs) = ([100.0, 200.0], [50.0, 50.0], [20.0, 20.0]);
        let row = Row {
            xs: &xs,
            ys: &ys,
            rs: &rs,
            scale: 2.0,
            from: Some([0.0, 0.0, 10.0]),
        };
        let mut t = GooTrail::new();
        t.step(-1, 1000, None, N, 4);
        t.step(1, 1008, None, N, 4);
        let first = t.place(&row);
        assert_eq!(first.head, [0.0, 0.0, 20.0]);
        assert!(first.arriving);
        let mut thin = f32::MAX;
        for k in 1..16 {
            t.step(1, 1008 + 8 * k, None, N, 4);
            thin = thin.min(t.place(&row).head[2]);
        }
        let there = t.place(&row);
        assert!((there.head[0] - 200.0).abs() < 1.0 && !there.arriving);
        assert!(thin < 28.0, "thin on the way: {thin}");
    }
}
