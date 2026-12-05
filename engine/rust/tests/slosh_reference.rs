//! Checks the surface liquid (Slosh) against what swipely's own Kotlin wrote for
//! `engine/spec/slosh/scenes.txt` (frames.csv, from `spec/refgen`).

use engine::fluid::SurfaceMotion;
use engine::slosh::{Grid, Slosh, SloshStep};
use std::fs;
use std::path::PathBuf;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/slosh")
}

pub fn row(s: &Slosh, m: &SurfaceMotion) -> Vec<f32> {
    vec![
        s.energy,
        s.drift_x,
        s.drift_y,
        s.drift_way,
        s.clock,
        s.slip_x,
        s.slip_y,
        s.spin(),
        s.vel_x,
        s.vel_y,
        s.flow_x,
        s.flow_y,
        s.offset_x,
        s.offset_y,
        s.time,
        s.warp,
        s.zoom,
        s.m00,
        s.m01,
        s.m10,
        s.m11,
        s.w1x,
        s.w1y,
        s.w2x,
        s.w2y,
        if s.moves(m) { 1.0 } else { 0.0 },
    ]
}

/// One `motion` setting, as swipely's `SurfaceMotion` names it.
fn set_motion(m: &mut SurfaceMotion, k: &str, v: f32) {
    match k {
        "slosh" => m.slosh = v,
        "settleMs" => m.settle_ms = v,
        "curve" => m.curve = v,
        "inertiaMs" => m.inertia_ms = v,
        "drift" => m.drift = v,
        "turbulence" => m.turbulence = v,
        "finer" => m.finer = v,
        "drive" => m.drive = v,
        "squash" => m.squash = v,
        _ => panic!("motion {k}"),
    }
}

/// How many values matched swipely's bit for bit, and the first that didn't.
#[derive(Default)]
struct Tally {
    values: usize,
    exact: usize,
    first_off: Option<String>,
}

impl Tally {
    /// A row's values held against the reference's columns.
    fn check(&mut self, got: &[f32], want: &[&str], at: &str) {
        for (c, g) in got.iter().enumerate() {
            let want: f32 = want[c].parse().unwrap();
            self.values += 1;
            if g.to_bits() == want.to_bits() || *g == want {
                self.exact += 1;
            } else {
                self.first_off
                    .get_or_insert_with(|| format!("{at} column {c}: rust {g}, swipely {want}"));
            }
        }
    }
}

#[test]
fn slosh_matches_swipely() {
    let text = fs::read_to_string(spec().join("scenes.txt")).unwrap();
    let csv = fs::read_to_string(spec().join("frames.csv")).unwrap();
    let rows: Vec<Vec<&str>> = csv
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    let mut s = Slosh::default();
    let mut m = SurfaceMotion::default();
    let (mut bvx, mut bvy, mut fvx, mut fvy) = (0f32, 0f32, 0f32, 0f32);
    let mut switches = 0i64;
    let mut grid: Option<Grid> = None;
    let (mut flat, mut angle) = (0f32, 0f32);
    let mut noise = true;
    let mut scene = String::new();
    let (mut n, mut r) = (0usize, 0usize);
    let mut tally = Tally::default();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let x = |i: usize| -> f32 { w[i + 1].parse().unwrap() };
        match w[0] {
            "scene" => {
                scene = w[1].to_string();
                s = Slosh::new(w.get(2).map_or(11, |v| v.parse().unwrap()));
                m = SurfaceMotion::default();
                (bvx, bvy, fvx, fvy) = (0.0, 0.0, 0.0, 0.0);
                switches = 0;
                grid = None;
                (flat, angle) = (0.0, 0.0);
                noise = true;
                n = 0;
            }
            "motion" => {
                for kv in &w[1..] {
                    let (k, v) = kv.split_once('=').unwrap();
                    set_motion(&mut m, k, v.parse().unwrap());
                }
            }
            "body" => (bvx, bvy) = (x(0), x(1)),
            "finger" => (fvx, fvy) = (x(0), x(1)),
            "switch" => switches += 1,
            "grid" => {
                grid = Some(Grid {
                    on: true,
                    flow_x: x(0),
                    flow_y: x(1),
                    spin: x(2),
                    kinetic: x(3),
                })
            }
            "nogrid" => grid = None,
            "shape" => (flat, angle) = (x(0), x(1)),
            "noise" => noise = w[1] == "1",
            "step" => {
                let count: usize = w.get(2).map_or(1, |c| c.parse().unwrap());
                for _ in 0..count {
                    s.step(&SloshStep {
                        motion: m,
                        body_vx: bvx,
                        body_vy: bvy,
                        finger_vx: fvx,
                        finger_vy: fvy,
                        switches,
                        dt_ms: x(0),
                        with_noise: noise,
                        grid,
                        flat,
                        angle,
                    });
                    n += 1;
                    let e = &rows[r];
                    r += 1;
                    assert_eq!((e[0], e[1].parse::<usize>().unwrap()), (scene.as_str(), n));
                    let at = format!("{scene} step {n}");
                    tally.check(&row(&s, &m), &e[2..], &at);
                }
            }
            op => panic!("unknown op {op}"),
        }
    }
    assert_eq!(r, rows.len());
    let Tally {
        values,
        exact,
        first_off,
    } = tally;
    println!("slosh: {exact} of {values} values bit for bit; first off: {first_off:?}");
    assert_eq!(exact, values, "not bit for bit: {first_off:?}");
}
