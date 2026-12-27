//! Goo lab's liquid: the engine's host part (`engine::host`: the liquid in its shape, its text,
//! its pushes and what the look's shader takes) in a circle, rounded square, pill or Oryx's input
//! that the mouse drags about as Oryx's window is dragged (and that springs back when let go),
//! with a stream of ink the right button pours, each pour a new colour.

use engine::host::settings::S;
use engine::host::Shown;
pub use engine::host::{Host, Map, Shape, BACK, PROCESSOR_MOST_CELLS};
use engine::pushes::Finger;

const JET: f32 = 25.0;
/// The pointer's speed (CSS px a second) from which the stream points the way it moves.
const AIMED: f32 = 30.0;
/// The golden angle round the colour wheel, turns: each new colour unlike the last.
const GOLDEN: f32 = 0.381_966;

/// The right button's stream: where it is on the page (CSS px) and how fast it moves (px a second).
#[derive(Clone, Copy, Default)]
pub struct Stream {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

pub struct Goo {
    /// The liquid and its settings (`vals`), maps and uniforms.
    pub host: Host,
    /// The page, CSS px.
    pub size: (f32, f32),
    /// The right button's stream, while it's held.
    pub stream: Option<Stream>,
    /// How far the shape is from its place (CSS px), how fast it springs back, and whether the
    /// mouse holds it.
    pub offset: (f32, f32),
    off_v: (f32, f32),
    pub held: bool,
    /// The way the stream points (a unit vector): out from the shape's middle where it was
    /// pressed, then the way the pointer last moved.
    jet: (f32, f32),
    hue: f32,
}

impl Default for Goo {
    fn default() -> Self {
        Goo {
            host: Host::default(),
            size: (400.0, 400.0),
            stream: None,
            offset: (0.0, 0.0),
            off_v: (0.0, 0.0),
            held: false,
            jet: (1.0, 0.0),
            hue: 0.12,
        }
    }
}

impl std::ops::Deref for Goo {
    type Target = Host;
    fn deref(&self) -> &Host {
        &self.host
    }
}

impl std::ops::DerefMut for Goo {
    fn deref_mut(&mut self) -> &mut Host {
        &mut self.host
    }
}

impl Goo {
    /// A character typed (`added`) or taken away at `at` (the caret, CSS px on the page): it
    /// pushes the liquid there, out and up as the text goes, back in as it's taken away (Oryx's).
    pub fn typed(&mut self, at: (f32, f32), added: bool) {
        let (x, y) = self.shown();
        self.host.typed((at.0 - x, at.1 - y), added);
    }

    /// The liquid anew, settings and text kept.
    pub fn reset(&mut self) {
        self.host.reset();
        self.settle();
    }

    /// The engine's part made anew ([`Host::restart`]), settings and text kept.
    pub fn restart(&mut self) {
        self.host.restart();
        self.settle();
    }

    /// The shape back in its place, nothing poured.
    fn settle(&mut self) {
        let (host, size) = (std::mem::take(&mut self.host), self.size);
        *self = Goo {
            host,
            size,
            ..Goo::default()
        };
    }

    /// The shape on the page for the page's own use (its text box): its middle as shown, half its
    /// width and height, its corners' radius, CSS px.
    pub fn shown_box(&self) -> [f32; 5] {
        let b = self.shape();
        let (x, y) = self.shown();
        [x, y, b.hx, b.hy, b.rc]
    }

    /// The shape at the Shape and Size settings: circle, rounded square, pill or Oryx's input.
    pub fn shape(&self) -> Shape {
        let (w, h) = self.size;
        // Sized from the view before Zoom: zooming only magnifies (the picture shows the middle
        // of it), the shape keeping its px and its cells.
        let z = self.get(S::ZOOM).round().max(1.0);
        let (vw, vh) = (w * z, h * z);
        let big = (self.get(S::POOL) * 0.5 * vw.min(vh)).max(8.0);
        let (hx, hy, rc) = match self.get(S::SHAPE).round() as i32 {
            1 => (0.88 * big, 0.88 * big, 0.28 * big),
            2 => {
                let hy = 0.62 * big;
                ((1.75 * big).min(0.45 * vw).max(hy), hy, hy)
            }
            // Oryx's input as the launcher opens: its window, 680 × 56 DIPs, ends as round as
            // its side buttons allow (28).
            3 => (340.0, 28.0, 28.0),
            _ => (big, big, big),
        };
        Shape {
            cx: w / 2.0,
            cy: h / 2.0,
            hx,
            hy,
            rc,
        }
    }

    /// The shape's middle on the page, CSS px: where it is, moved by the mouse.
    pub fn shown(&self) -> (f32, f32) {
        let b = self.shape();
        (b.cx + self.offset.0, b.cy + self.offset.1)
    }

    /// One ripple (the engine's radius), CSS px, in the shape now.
    pub fn ripple(&self) -> f32 {
        self.host.ripple(&self.shape())
    }

    /// One grid cell, CSS px, in the shape now.
    pub fn cell(&self) -> f32 {
        self.host.cell(&self.shape())
    }

    /// One grid cell as the liquid on the processor has it now, CSS px, the cost limit counted.
    pub fn cell_in_use(&self) -> f32 {
        self.host.cell_in_use(&self.shape())
    }

    /// A point on the page (CSS px) in the engine's frame: where it is in the shape as it's now.
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.offset.0, y - self.offset.1)
    }

    /// The mouse takes the shape.
    pub fn grab(&mut self) {
        self.held = true;
        self.off_v = (0.0, 0.0);
    }

    /// The mouse moves the shape by (dx, dy), CSS px; the liquid feels it as Oryx's does a window
    /// moving.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.offset.0 += dx;
        self.offset.1 += dy;
        self.host.moved(dx, dy);
    }

    /// The mouse lets go: the shape springs back to its place, and the liquid is thrown as a tab
    /// switch throws Oryx's, the way the shape goes back.
    pub fn release(&mut self) {
        self.held = false;
        let (ox, oy) = self.offset;
        let d = ox.hypot(oy);
        if d > 4.0 {
            self.host.kick((-ox / d, -oy / d));
        }
    }

    /// The right button: the stream on (at (x, y), moving (vx, vy), CSS px) or off.
    pub fn stream_at(&mut self, s: Option<Stream>) {
        // Each press pours a new colour, kept for that whole stream.
        if let (Some(st), None) = (s, self.stream) {
            let b = self.shape();
            let (x, y) = self.local(st.x, st.y);
            let (dx, dy) = (x - b.cx, y - b.cy);
            let d = dx.hypot(dy);
            self.jet = if d > 1e-3 {
                (dx / d, dy / d)
            } else {
                (1.0, 0.0)
            };
            self.next_hue();
        }
        // Let go: the pour stops there and then (Olex 2026-12-14: "it should stop pouring as
        // soon as we release it").
        if s.is_none() && self.stream.is_some() {
            let b = self.shape();
            self.host.pour(&b, (0.0, 0.0), 0);
        }
        self.stream = s;
    }

    /// The shape springing back to its place when the mouse let go of it, as a gel body does
    /// (the Gel body group: it rings as Stiffness and Density say and settles as Damping says;
    /// still, with no Elasticity or Softness, it comes straight back). What it moves, the liquid
    /// feels, as the mouse's moves.
    fn spring(&mut self, dt: f32) {
        if self.held {
            return;
        }
        let (w, zeta) = match self.host.physics(&Default::default()) {
            Some(p) => {
                let w = std::f32::consts::TAU * p.hz.max(0.1);
                (w, (1000.0 / p.settle_ms.max(1.0) / w).min(1.0))
            }
            None => {
                let s = self.host.gel_settings(&Default::default());
                let hz = engine::physics::GooPhysics::hz_of(s.stiffness, s.density);
                (std::f32::consts::TAU * hz, 1.0)
            }
        };
        let n = 4;
        let h = dt / n as f32;
        let was = self.offset;
        for _ in 0..n {
            let (o, v) = (self.offset, self.off_v);
            let a = (
                -w * w * o.0 - 2.0 * zeta * w * v.0,
                -w * w * o.1 - 2.0 * zeta * w * v.1,
            );
            self.off_v = (v.0 + a.0 * h, v.1 + a.1 * h);
            self.offset = (o.0 + self.off_v.0 * h, o.1 + self.off_v.1 * h);
        }
        if self.offset.0.hypot(self.offset.1) < 0.05 && self.off_v.0.hypot(self.off_v.1) < 1.0 {
            self.offset = (0.0, 0.0);
            self.off_v = (0.0, 0.0);
        }
        self.host
            .moved(self.offset.0 - was.0, self.offset.1 - was.1);
    }

    /// A tap at (x, y), CSS px: a new colour pours in there.
    pub fn pour(&mut self, x: f32, y: f32) {
        let b = self.shape();
        let (x, y) = self.local(x, y);
        self.next_hue();
        self.host
            .pour_from(&b, (x - b.cx, y - b.cy), self.bucket(), self.random_hue());
    }

    /// The bucket a tap pours from (Pouring › From bucket).
    fn bucket(&self) -> usize {
        self.get(S::INK_BUCKET).round().max(1.0) as usize
    }

    /// The hue a pour takes in place of its bucket's: this pour's, with the bucket's Random
    /// colours on.
    fn random_hue(&self) -> Option<f32> {
        self.host.random_colours(self.bucket()).then_some(self.hue)
    }

    /// The next pour's hue, with Random colours: a new one each time, as far from the last as can
    /// be (the golden angle round the wheel).
    fn next_hue(&mut self) {
        self.hue = (self.hue + GOLDEN) % 1.0;
    }

    /// A tab switch, as Oryx's: the liquid thrown sideways and landing, and the new tab's icon
    /// colour poured in on the side it went to (each switch the other way).
    pub fn shake(&mut self) {
        let forward = self.host.switches() % 2 == 1;
        let way = if forward { 1.0 } else { -1.0 };
        let b = self.shape();
        let (x, y) = self.shown();
        self.pour(x + way * 0.6 * b.hx, y);
        self.host.switched(forward);
    }

    /// Moves on by `dt` seconds, a step at a time at the Steps a second setting. True when it
    /// stepped (the maps are new).
    pub fn advance(&mut self, dt: f32) -> bool {
        let n = self.host.due(dt);
        for _ in 0..n {
            let step = self.host.step_len();
            self.step(step);
        }
        if n > 0 {
            self.host.make_maps();
        }
        n > 0
    }

    fn step(&mut self, dt: f32) {
        self.spring(dt);
        let b = self.shape();
        let (cx, cy) = (b.cx, b.cy);
        // The stream: ink of its own colour pouring out where the right button is, pushed out
        // steadily the way it points (its nozzle: out from the middle, then the way the mouse
        // moves) and by the mouse's own moving. The right button is swipely's finger on the
        // liquid.
        let stream = self.stream.map(|st| {
            let (x, y) = self.local(st.x, st.y);
            (x, y, st.vx, st.vy)
        });
        let finger = stream.map(|(x, y, vx, vy)| {
            let speed = vx.hypot(vy);
            if speed > AIMED {
                self.jet = (vx / speed, vy / speed);
            }
            let (k, hue) = (self.bucket(), self.random_hue());
            self.host.pour_from(&b, (x - cx, y - cy), k, hue);
            let jet = JET * self.get(S::STREAM) * engine::pushes::UNIT;
            (
                Finger {
                    x: x - cx,
                    y: y - cy,
                    vx,
                    vy,
                },
                (jet * self.jet.0, jet * self.jet.1),
            )
        });
        self.host.step(dt, &b, finger);
    }

    /// The look's uniforms, four floats each in `names`' order (`engine::look::wgsl_uniforms`),
    /// then the dot's own block (host.wgsl's `Dot`).
    pub fn uniforms(&mut self, names: &[&str], out: &mut Vec<f32>) {
        let (x, y) = self.shown();
        let at = Shown {
            x,
            y,
            pointer: self.stream.map(|st| (st.x, st.y)),
        };
        let b = self.shape();
        self.host.shape_dome(&b);
        self.host.uniforms(names, &b, &at, out);
    }
}
