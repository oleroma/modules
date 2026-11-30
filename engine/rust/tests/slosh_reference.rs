//! Checks the surface liquid (Slosh) against what swipely's own Kotlin wrote for
//! `engine/spec/slosh/scenes.txt` (frames.csv, from `spec/refgen`).

use engine::fluid::SurfaceMotion;
use engine::slosh::{Grid, Slosh};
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
    let (mut values, mut exact) = (0, 0);
    let mut first_off: Option<String> = None;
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
                    let v: f32 = v.parse().unwrap();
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
                    s.step(
                        &m,
                        bvx,
                        bvy,
                        fvx,
                        fvy,
                        switches,
                        x(0),
                        noise,
                        grid.as_ref(),
                        flat,
                        angle,
                    );
                    n += 1;
                    let e = &rows[r];
                    r += 1;
                    assert_eq!((e[0], e[1].parse::<usize>().unwrap()), (scene.as_str(), n));
                    for (c, g) in row(&s, &m).iter().enumerate() {
                        let want: f32 = e[2 + c].parse().unwrap();
                        values += 1;
                        if g.to_bits() == want.to_bits() || *g == want {
                            exact += 1;
                        } else {
                            first_off.get_or_insert_with(|| {
                                format!("{scene} step {n} column {c}: rust {g}, swipely {want}")
                            });
                        }
                    }
                }
            }
            op => panic!("unknown op {op}"),
        }
    }
    assert_eq!(r, rows.len());
    println!("slosh: {exact} of {values} values bit for bit; first off: {first_off:?}");
    assert_eq!(exact, values, "not bit for bit: {first_off:?}");
}
