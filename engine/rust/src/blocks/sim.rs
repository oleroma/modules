//! A recipe and the sim that runs it (see `engine/BLOCKS.md`): one shape, a flow, any number of named
//! fields (ink, heat, smoke …), and an ordered list of blocks run once per step. A recipe is JSON, so an
//! experiment is an edit, not new code.
//!
//! swipely's dot (`fluid.rs`) is its own hand-written recipe over the same blocks, kept exactly as
//! swipely does it; this is the open one, for the playground and new effects.

use crate::bank::json::Json;
use crate::blocks::field::Liquid;
use crate::blocks::grid::Grid;
use crate::blocks::push::{calm, carry, grip, splat, squeeze, swirl_keeper};
pub use crate::blocks::shape::Shape;
use crate::jm;

/// One setting of a block: what an editor shows and what a wire may drive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub about: &'static str,
}

/// A kind of block: its name in a recipe, what it does, whether it works on a field, and its settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockInfo {
    pub name: &'static str,
    pub about: &'static str,
    pub takes_field: bool,
    pub settings: &'static [Setting],
}

const fn set(
    name: &'static str,
    unit: &'static str,
    min: f32,
    max: f32,
    default: f32,
    about: &'static str,
) -> Setting {
    Setting {
        name,
        unit,
        min,
        max,
        default,
        about,
    }
}

/// Every block a recipe can use, with its settings (name, unit, range, default). The one table an
/// editor builds from and recipes are read against (`spec/blocks/RECIPES.md`).
pub const BLOCKS: &[BlockInfo] = &[
    BlockInfo {
        name: "swirl",
        about: "Swirl keeper: spins the flow up along its swirls, within a share of what Calm took",
        takes_field: false,
        settings: &[
            set("strength", "", 0.0, 20.0, 3.0, "how hard it spins up"),
            set(
                "share",
                "",
                0.0,
                1.0,
                0.5,
                "most of Calm's loss it may put back",
            ),
        ],
    },
    BlockInfo {
        name: "grip",
        about: "Wall grip: the flow along a wall slows",
        takes_field: false,
        settings: &[set("rate", "1/s", 0.0, 100.0, 6.0, "how fast it slows")],
    },
    BlockInfo {
        name: "squeeze",
        about: "Squeeze: the flow can't be crushed, so it moves aside",
        takes_field: false,
        settings: &[
            set(
                "sweeps",
                "",
                1.0,
                200.0,
                20.0,
                "rounds per step; more for big grids",
            ),
            set(
                "give",
                "",
                0.0,
                1.0,
                0.0,
                "how much it may squeeze and push back",
            ),
        ],
    },
    BlockInfo {
        name: "carry",
        about: "Carry: the flow carries itself along",
        takes_field: false,
        settings: &[],
    },
    BlockInfo {
        name: "calm",
        about: "Calm: the flow slowly comes to rest",
        takes_field: false,
        settings: &[set("rate", "1/s", 0.0, 50.0, 0.5, "how fast it calms")],
    },
    BlockInfo {
        name: "carry_field",
        about: "Carry a field along the flow",
        takes_field: true,
        settings: &[],
    },
    BlockInfo {
        name: "spread",
        about: "Spread: a field blurs into its neighbours (diffusion)",
        takes_field: true,
        settings: &[set(
            "rate",
            "radii²/s",
            0.0,
            1.0,
            0.01,
            "how fast it spreads",
        )],
    },
    BlockInfo {
        name: "fade",
        about: "Fade: a field drifts toward a level (cooling, evaporating)",
        takes_field: true,
        settings: &[
            set("rate", "1/s", 0.0, 50.0, 0.5, "how fast"),
            set("to", "", -10.0, 10.0, 0.0, "the level it fades to"),
        ],
    },
    BlockInfo {
        name: "buoyancy",
        about: "Buoyancy: where a field is above ambient the flow is pushed up (heat rises)",
        takes_field: true,
        settings: &[
            set(
                "lift",
                "radii/s² per unit",
                -100.0,
                100.0,
                4.0,
                "push per unit above ambient; below 0 sinks",
            ),
            set(
                "ambient",
                "",
                -10.0,
                10.0,
                0.0,
                "the level that neither rises nor sinks",
            ),
        ],
    },
];

/// A block kind by its recipe name.
pub fn info(name: &str) -> Option<&'static BlockInfo> {
    BLOCKS.iter().find(|b| b.name == name)
}

/// The whole table as JSON, for an editor on any platform.
pub fn blocks_json() -> String {
    // f32 settings written as their shortest decimal (0.01, not 0.009999999776…).
    let n = |x: f32| Json::Num(x.to_string().parse().unwrap_or(0.0));
    let s = |x: &str| Json::Str(x.to_string());
    Json::Arr(
        BLOCKS
            .iter()
            .map(|b| {
                Json::Obj(vec![
                    ("block".into(), s(b.name)),
                    ("about".into(), s(b.about)),
                    ("field".into(), Json::Bool(b.takes_field)),
                    (
                        "settings".into(),
                        Json::Arr(
                            b.settings
                                .iter()
                                .map(|st| {
                                    Json::Obj(vec![
                                        ("name".into(), s(st.name)),
                                        ("unit".into(), s(st.unit)),
                                        ("min".into(), n(st.min)),
                                        ("max".into(), n(st.max)),
                                        ("default".into(), n(st.default)),
                                        ("about".into(), s(st.about)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
    .write()
}

/// One block in a recipe, with its settings. Fields are named by their place in [`Sim::fields`].
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Swirl keeper: puts back up to `share` of what Calm took, as spin along the swirls, `strength` hard.
    Swirl { strength: f32, share: f32 },
    /// Wall grip: flow along a wall slows at `rate` per second.
    Grip { rate: f32 },
    /// Squeeze: the flow can't be crushed (`sweeps` rounds; more for big grids), or gives a little with
    /// `give` (0 to 1).
    Squeeze { sweeps: usize, give: f32 },
    /// Carry: the flow carries itself along.
    Carry,
    /// Calm: the flow loses `rate` of itself per second.
    Calm { rate: f32 },
    /// Carry a field along the flow.
    CarryField { field: usize },
    /// Spread: a field blurs into its neighbours, `rate` radii² per second (diffusion).
    Spread { field: usize, rate: f32 },
    /// Fade: a field drifts toward `to` at `rate` per second (cooling, evaporating).
    Fade { field: usize, rate: f32, to: f32 },
    /// Buoyancy: where a field is above `ambient`, the flow is pushed up by `lift` per unit per second
    /// (below it, down). Heat rises, heavy ink sinks (negative `lift`).
    Buoyancy {
        field: usize,
        lift: f32,
        ambient: f32,
    },
}

/// A named amount at every cell (ink, heat, smoke …).
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub data: Vec<f32>,
    scratch: Vec<f32>,
}

/// A recipe running: its shape's grid, the flow, the fields and the blocks in order.
#[derive(Clone, Debug)]
pub struct Sim {
    /// Always 2 for now; a 3D grid is another kind of shape later, so recipes say which they are.
    pub dims: u32,
    pub shape: Shape,
    pub grid: Grid,
    pub liquid: Liquid,
    pub fields: Vec<Field>,
    pub blocks: Vec<Block>,
    calm_loss: f32,
    scratch: Vec<f32>,
}

impl Sim {
    /// A sim on `shape`, `cells` cells across its wider side, with the named fields, all at 0, and no
    /// blocks yet.
    pub fn new(shape: Shape, cells: usize, fields: &[&str]) -> Sim {
        let (hx, hy) = shape.half();
        let cells = cells.clamp(8, 512);
        let h = 2.0 * hx.max(hy) / cells as f32;
        // The grid reaches a cell past the shape each way, so its edge is always a wall.
        let nx = ((2.0 * hx / h).ceil() as usize + 2).max(4);
        let ny = ((2.0 * hy / h).ceil() as usize + 2).max(4);
        let (w, wy) = (nx + 2, ny + 2);
        let mut grid = Grid {
            r: hx.max(hy),
            rx: nx as f32 * h / 2.0,
            ry: ny as f32 * h / 2.0,
            n: cells,
            nx,
            ny,
            w,
            wy,
            h,
            solid: vec![true; w * wy],
        };
        for j in 1..=ny {
            for i in 1..=nx {
                grid.solid[j * w + i] = shape.sd(grid.at(i), grid.at_y(j)) >= 0.0;
            }
        }
        let len = w * wy;
        Sim {
            dims: 2,
            shape,
            grid,
            liquid: Liquid::new(len),
            fields: fields
                .iter()
                .map(|n| Field {
                    name: n.to_string(),
                    data: vec![0.0; len],
                    scratch: vec![0.0; len],
                })
                .collect(),
            blocks: Vec::new(),
            calm_loss: 0.0,
            scratch: vec![0.0; len],
        }
    }

    /// The sim a JSON recipe describes, or why it can't be read. See `engine/spec/blocks/RECIPES.md`.
    pub fn from_json(text: &str) -> Result<Sim, String> {
        let j = Json::parse(text).ok_or("not JSON")?;
        let dims = j.get("dims").and_then(Json::num).unwrap_or(2.0) as u32;
        if dims != 2 {
            return Err(format!("dims {dims}: only 2 for now"));
        }
        let num =
            |o: &Json, k: &str, def: f32| o.get(k).and_then(Json::num).map_or(def, |v| v as f32);
        let shape = match j.get("shape") {
            None => Shape::Box {
                hx: 1.0,
                hy: 1.0,
                round: 0.0,
            },
            Some(s) => match s.str_or("kind", "box") {
                "circle" => Shape::Circle {
                    r: num(s, "r", 1.0).max(0.05),
                },
                "box" => Shape::Box {
                    hx: num(s, "hx", 1.0).max(0.05),
                    hy: num(s, "hy", 1.0).max(0.05),
                    round: num(s, "round", 0.0),
                },
                k => return Err(format!("shape kind {k}")),
            },
        };
        let names: Vec<String> = j
            .get("fields")
            .and_then(Json::arr)
            .unwrap_or(&[])
            .iter()
            .filter_map(|f| f.str().map(str::to_string))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let cells = j.int_or("cells", 96, 8, 512) as usize;
        let mut sim = Sim::new(shape, cells, &refs);
        let field = |b: &Json| -> Result<usize, String> {
            let n = b.str_or("field", "");
            names
                .iter()
                .position(|f| f == n)
                .ok_or(format!("no field named \"{n}\""))
        };
        for b in j.get("blocks").and_then(Json::arr).unwrap_or(&[]) {
            let name = b.str_or("block", "");
            let info = info(name).ok_or(format!("block \"{name}\""))?;
            // Each setting as written, kept inside its range; missing ones take their default.
            let v = |k: &str| {
                let st = info.settings.iter().find(|st| st.name == k).unwrap();
                num(b, k, st.default).clamp(st.min, st.max)
            };
            let block = match name {
                "swirl" => Block::Swirl {
                    strength: v("strength"),
                    share: v("share"),
                },
                "grip" => Block::Grip { rate: v("rate") },
                "squeeze" => Block::Squeeze {
                    sweeps: v("sweeps") as usize,
                    give: v("give"),
                },
                "carry" => Block::Carry,
                "calm" => Block::Calm { rate: v("rate") },
                "carry_field" => Block::CarryField { field: field(b)? },
                "spread" => Block::Spread {
                    field: field(b)?,
                    rate: v("rate"),
                },
                "fade" => Block::Fade {
                    field: field(b)?,
                    rate: v("rate"),
                    to: v("to"),
                },
                "buoyancy" => Block::Buoyancy {
                    field: field(b)?,
                    lift: v("lift"),
                    ambient: v("ambient"),
                },
                _ => unreachable!("every block in BLOCKS is read here"),
            };
            sim.blocks.push(block);
        }
        Ok(sim)
    }

    /// A field's place by name.
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    /// A push (`fx`, `fy`) at (`x`, `y`) radii from the middle, `s` radii wide, felt on the next step.
    pub fn poke(&mut self, x: f32, y: f32, s: f32, fx: f32, fy: f32) {
        let l = &mut self.liquid;
        splat::poke(&self.grid, &mut l.flow_u, &mut l.flow_v, x, y, s, fx, fy);
    }

    /// A spin of `k` round (`x`, `y`), `s` radii wide, felt on the next step.
    pub fn twirl(&mut self, x: f32, y: f32, s: f32, k: f32) {
        let l = &mut self.liquid;
        splat::twirl(&self.grid, &mut l.flow_u, &mut l.flow_v, x, y, s, k);
    }

    /// Adds `amount` of field `f` at (`x`, `y`), `s` radii wide.
    pub fn dab(&mut self, f: usize, x: f32, y: f32, s: f32, amount: f32) {
        if let Some(fl) = self.fields.get_mut(f) {
            splat::dab(&self.grid, &mut fl.data, x, y, s, amount);
        }
    }

    /// One step of `dt` seconds: the pokes since the last step, then every block in order.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }
        let g = &self.grid;
        let l = &mut self.liquid;
        for k in 0..g.w * g.wy {
            if !g.solid[k] {
                l.u[k] += l.flow_u[k] * dt;
                l.v[k] += l.flow_v[k] * dt;
            }
            l.flow_u[k] = 0.0;
            l.flow_v[k] = 0.0;
        }
        let omega = 2.0 / (1.0 + jm::sin(std::f32::consts::PI / (0.2 * g.nx.max(g.ny) as f32)));
        for b in self.blocks.clone() {
            let g = &self.grid;
            let l = &mut self.liquid;
            match b {
                Block::Swirl { strength, share } => {
                    swirl_keeper::swirl_keeper(g, l, strength, share, self.calm_loss, dt)
                }
                Block::Grip { rate } => grip::wall_grip(g, l, dt, rate),
                Block::Squeeze { sweeps, give } => squeeze::squeeze(g, l, sweeps, omega, give, dt),
                Block::Carry => carry::carry(g, l, dt),
                Block::Calm { rate } => {
                    let keep = jm::exp(-dt * rate.max(0.0));
                    self.calm_loss = 1.0 - keep * keep;
                    calm::calm(g, l, keep);
                }
                Block::CarryField { field } => {
                    if let Some(f) = self.fields.get_mut(field) {
                        let d = dt / g.h;
                        carry::carry_scalar(g, l, &mut f.scratch, &f.data, d, None);
                        for k in 0..g.w * g.wy {
                            if !g.solid[k] {
                                f.data[k] = f.scratch[k];
                            }
                        }
                        g.fill_walls(&mut f.data);
                    }
                }
                Block::Spread { field, rate } => {
                    if let Some(f) = self.fields.get_mut(field) {
                        spread(
                            g,
                            &mut f.data,
                            &mut f.scratch,
                            &mut self.scratch,
                            rate * dt / (g.h * g.h),
                        );
                    }
                }
                Block::Fade { field, rate, to } => {
                    if let Some(f) = self.fields.get_mut(field) {
                        let keep = jm::exp(-dt * rate.max(0.0));
                        for k in 0..g.w * g.wy {
                            f.data[k] = to + (f.data[k] - to) * keep;
                        }
                    }
                }
                Block::Buoyancy {
                    field,
                    lift,
                    ambient,
                } => {
                    if let Some(f) = self.fields.get(field) {
                        for k in 0..g.w * g.wy {
                            if !g.solid[k] {
                                // Up is toward the top row (y below 0).
                                l.v[k] -= lift * (f.data[k] - ambient) * dt;
                            }
                        }
                    }
                }
            }
        }
    }

    /// The fastest flow in any cell (|u| + |v|), radii per second.
    pub fn top_speed(&self) -> f32 {
        let (g, l) = (&self.grid, &self.liquid);
        (0..g.w * g.wy)
            .filter(|&k| !g.solid[k])
            .map(|k| l.u[k].abs() + l.v[k].abs())
            .fold(0.0, f32::max)
    }
}

/// 🟥 Spread: `f` blurs into its open neighbours by `a` (rate × dt / h²), implicitly (four Jacobi
/// rounds), so it's stable at any rate. Walls don't take any.
fn spread(g: &Grid, f: &mut [f32], x: &mut [f32], y: &mut [f32], a: f32) {
    if a <= 0.0 {
        return;
    }
    let w = g.w;
    x.copy_from_slice(f);
    y.copy_from_slice(f);
    for _ in 0..4 {
        for j in 1..=g.ny {
            for i in 1..=g.nx {
                let k = j * w + i;
                if g.solid[k] {
                    y[k] = x[k];
                    continue;
                }
                let mut sum = 0f32;
                let mut cnt = 0f32;
                for n in [k - 1, k + 1, k - w, k + w] {
                    if !g.solid[n] {
                        sum += x[n];
                        cnt += 1.0;
                    }
                }
                y[k] = (f[k] + a * sum) / (1.0 + a * cnt);
            }
        }
        x.copy_from_slice(y);
    }
    f.copy_from_slice(x);
}
