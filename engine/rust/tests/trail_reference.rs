//! Runs `engine/spec/trail/scenes.txt` on the Rust trail and `physics.txt` through
//! `GooPhysics::of`, and checks every value against what swipely's own Kotlin wrote
//! (`engine/spec/trail/*.csv`, from `spec/refgen`).

use engine::physics::{GooPhysics, Settings};
use engine::taps::BounceTaps;
use engine::trail::GooTrail;
use std::fs;
use std::path::PathBuf;

/// Allowed difference per value: the Kotlin and Rust maths libraries may round exp/sin/cos one
/// unit apart in the last place, nothing more.
const ABS: f32 = 2e-6;
const REL: f32 = 2e-5;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/trail")
}

fn opt(s: &str) -> Option<i32> {
    if s == "-" {
        None
    } else {
        Some(s.parse().unwrap())
    }
}

fn settings(a: &[&str]) -> Settings {
    Settings {
        elasticity: opt(a[0]),
        softness: opt(a[1]),
        stiffness: opt(a[2]),
        damping: opt(a[3]),
        density: opt(a[4]),
        throw_pct: opt(a[5]),
        carry_pct: opt(a[6]),
        build_pct: opt(a[7]),
        tension_pct: opt(a[8]),
        viscosity_step: opt(a[9]),
        rim_pct: opt(a[10]),
        compress_pct: opt(a[11]),
        liquid_rim_pct: opt(a[12]),
        skin_pct: opt(a[13]),
    }
}

fn ops(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().filter_map(|raw| {
        let line = raw.split('#').next().unwrap().trim();
        (!line.is_empty()).then(|| line.split_whitespace().collect())
    })
}

/// One `cue` op's result: scene, time, item, follow, delay, then the taps (count, ms and level each).
type Cue = (String, Vec<f32>);
/// Each scene's name and rows.
type Scenes = Vec<(String, Vec<Vec<f32>>)>;

/// Each scene's name and its rows, as the Rust trail gives them, and the cue ops' taps.
fn run_scenes() -> (Scenes, Vec<Cue>) {
    let mut cues: Vec<Cue> = Vec::new();
    let mut taps = BounceTaps::new();
    let text = fs::read_to_string(spec().join("scenes.txt")).expect("scenes.txt");
    let mut out: Vec<(String, Vec<Vec<f32>>)> = Vec::new();
    let mut trail = GooTrail::new();
    let mut physics: Option<GooPhysics> = None;
    let mut lobes = 3;
    let mut now = 0i64;
    for w in ops(&text) {
        let a = &w[1..];
        let n = |i: usize| -> f32 { a[i].parse().unwrap() };
        match w[0] {
            "scene" => {
                out.push((a[0].to_string(), Vec::new()));
                trail = GooTrail::new();
                physics = None;
                now = 0;
                lobes = 3;
            }
            "physics" => physics = GooPhysics::of(&settings(a)),
            "nophysics" => physics = None,
            "lobes" => lobes = a[0].parse().unwrap(),
            "reset" => trail.reset(),
            "cue" => {
                let to: i32 = a[0].parse().unwrap();
                let follow = n(1);
                let delay: i64 = a.get(2).map_or(0, |d| d.parse().unwrap());
                trail.cue(to, physics.as_ref(), now, &mut taps);
                let mut ms = [0f32; BounceTaps::MAX];
                let mut level = [0f32; BounceTaps::MAX];
                let k = taps.take(now + delay, follow, &mut ms, &mut level);
                let mut row = vec![now as f32, to as f32, follow, delay as f32, k as f32];
                for i in 0..BounceTaps::MAX {
                    row.push(ms[i]);
                    row.push(level[i]);
                }
                cues.push((out.last().expect("cue before scene").0.clone(), row));
            }
            "liquid" => {
                let push = (a[4] != "-").then(|| std::array::from_fn::<f32, 6, _>(|i| n(4 + i)));
                trail.liquid_push(
                    physics.as_ref().unwrap(),
                    n(0),
                    n(1),
                    push.as_ref(),
                    n(2),
                    n(3),
                    lobes,
                );
            }
            "step" => {
                let to: i32 = a[0].parse().unwrap();
                let dt: i64 = a[1].parse().unwrap();
                let count: usize = a.get(2).map_or(1, |c| c.parse().unwrap());
                let finger = a.get(3).map_or(f32::NAN, |f| f.parse().unwrap());
                for _ in 0..count {
                    now += dt;
                    let moving = trail.step(to, now, physics.as_ref(), finger, lobes);
                    let t = &trail;
                    let b = &t.body;
                    out.last_mut().expect("step before scene").1.push(vec![
                        now as f32,
                        t.head(),
                        t.tail(),
                        t.size(),
                        t.bounce(),
                        t.squash(),
                        t.rim3x(),
                        t.rim3y(),
                        t.rim4x(),
                        t.rim4y(),
                        t.rim_size(),
                        t.head_before(),
                        t.step_ms(),
                        t.direction(),
                        b.swing(),
                        b.flat(),
                        if b.awake() { 1.0 } else { 0.0 },
                        if moving { 1.0 } else { 0.0 },
                    ]);
                }
            }
            op => panic!("unknown op: {op}"),
        }
    }
    (out, cues)
}

fn close(g: f32, e: f32) -> bool {
    (g.is_nan() && e.is_nan()) || (g - e).abs() <= ABS + REL * e.abs()
}

fn table(csv: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut lines = csv.lines();
    let header = lines.next().unwrap().split(',').map(String::from).collect();
    (
        header,
        lines
            .map(|l| l.split(',').map(String::from).collect())
            .collect(),
    )
}

#[test]
fn trail_matches_swipely() {
    let (scenes, _) = run_scenes();
    assert!(scenes.len() >= 7, "expected the reference scenes");
    for (name, rows) in &scenes {
        let csv = fs::read_to_string(spec().join(format!("{name}.csv")))
            .unwrap_or_else(|_| panic!("{name}.csv"));
        let (header, want) = table(&csv);
        assert_eq!(want.len(), rows.len(), "{name}: frame count");
        for (i, (got, exp)) in rows.iter().zip(&want).enumerate() {
            assert_eq!(got.len(), exp.len(), "{name}: columns");
            for c in 0..got.len() {
                let e: f32 = exp[c].parse().unwrap();
                assert!(
                    close(got[c], e),
                    "{name} step {i} (t {} ms) {}: rust {} swipely {e}",
                    exp[0],
                    header[c],
                    got[c]
                );
            }
        }
    }
}

#[test]
fn physics_matches_swipely() {
    let text = fs::read_to_string(spec().join("physics.txt")).expect("physics.txt");
    let csv = fs::read_to_string(spec().join("physics.csv")).expect("physics.csv");
    let (header, want) = table(&csv);
    let lines: Vec<Vec<&str>> = ops(&text).collect();
    assert_eq!(lines.len(), want.len());
    for (a, exp) in lines.iter().zip(&want) {
        let p = GooPhysics::of(&settings(a));
        let Some(p) = p else {
            assert_eq!(exp[1], "null", "{}", exp[0]);
            continue;
        };
        assert_eq!(exp[1], "some", "{}", exp[0]);
        let got = [
            p.overshoot,
            p.squash,
            p.hz,
            p.settle_ms,
            p.throw_k,
            p.carry,
            p.build_top,
            p.tension,
            p.mode_damp,
            p.rim,
            p.breath,
            p.liquid_rim,
            p.skin_tension,
            p.skin_yield(),
            p.throw_gain(f32::NAN),
            p.throw_gain(0.0),
            p.throw_gain(3.0),
            p.throw_gain(6.0),
            p.throw_gain(12.0),
            p.throw_gain(40.0),
            p.lobes(2) as f32,
            p.lobes(3) as f32,
            p.lobes(4) as f32,
        ];
        for (c, g) in got.iter().enumerate() {
            let e: f32 = exp[c + 2].parse().unwrap();
            assert!(
                close(*g, e),
                "{} {}: rust {g} swipely {e}",
                exp[0],
                header[c + 2]
            );
        }
    }
}

#[test]
fn cues_match_swipely() {
    let (_, cues) = run_scenes();
    let csv = fs::read_to_string(spec().join("cues.csv")).expect("cues.csv");
    let (header, want) = table(&csv);
    assert_eq!(cues.len(), want.len(), "cue count");
    assert!(cues.len() >= 10);
    for ((scene, got), exp) in cues.iter().zip(&want) {
        assert_eq!(scene, &exp[0]);
        for (c, g) in got.iter().enumerate() {
            let e: f32 = exp[c + 1].parse().unwrap();
            assert!(
                close(*g, e),
                "{scene} t {} {}: rust {g} swipely {e}",
                exp[1],
                header[c + 1]
            );
        }
    }
}
