//! The frame-time governor's reference scenes (engine/spec/governor). `GOVERNOR_REGEN=1 cargo test
//! --test governor_reference` writes expected.csv again, after a change to the spec.

use engine::governor::{ladder, Base, Governor, Mode, Plan, FLOOR_FPS};
use std::fmt::Write as _;
use std::path::PathBuf;

fn spec(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../spec/governor")
        .join(name)
}

fn mode_of(s: &str) -> Mode {
    match s {
        "battery" => Mode::Battery,
        "normal" => Mode::Normal,
        "performance" => Mode::Performance,
        _ => Mode::Custom(s.strip_prefix("custom:").expect(s).parse().unwrap()),
    }
}

/// The made-up device's work for a frame at `p`, ms.
fn work(p: &Plan, fixed: f32, liquid: f32) -> f32 {
    let c = p.liquid_cells as f32 / 40.0;
    let steps = (p.liquid_hz as f32 / p.fps as f32).min(1.0);
    fixed + liquid * c * c * c * steps * (0.5 + 0.5 * p.sparkles) + 0.3 * (p.rim_lobes - 2) as f32
}

fn row(out: &mut String, name: &str, frame: usize, g: &Governor) {
    let p = g.plan();
    writeln!(
        out,
        "{name},{frame},{},{},{},{},{},{},{},{}",
        g.rung(),
        p.fps,
        p.liquid_cells,
        p.liquid_hz,
        (p.sparkles * 100.0).round() as i32,
        p.rim_lobes,
        g.downs,
        g.ups
    )
    .unwrap();
}

fn run() -> String {
    let text = std::fs::read_to_string(spec("scenes.txt")).unwrap();
    let mut out =
        String::from("scene,frame,rung,fps,cells,liquid_hz,sparkles,rim_lobes,downs,ups\n");
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let w: Vec<&str> = line.split_whitespace().collect();
        let name = w[0];
        let screen: i32 = w[2].parse().unwrap();
        let base = Base {
            liquid_cells: w[3].parse().unwrap(),
            liquid_hz: w[4].parse().unwrap(),
            sparkles: w[5].parse::<i32>().unwrap() as f32 / 100.0,
            rim_lobes: w[6].parse().unwrap(),
        };
        let mut g = Governor::new(mode_of(w[1]), screen, base);
        let lowest = *g.rungs().last().unwrap();
        let mut frame = 0usize;
        for seg in &w[7..] {
            if *seg == "pause" {
                g.frame(1.0, 1000.0);
                row(&mut out, name, frame, &g);
                continue;
            }
            let (n, rest) = seg.split_once('x').unwrap();
            let (fixed, liquid) = rest.split_once('+').unwrap();
            let (n, fixed, liquid): (usize, f32, f32) = (
                n.parse().unwrap(),
                fixed.parse().unwrap(),
                liquid.parse().unwrap(),
            );
            for i in 0..n {
                let p = g.plan();
                assert!(p.fps >= FLOOR_FPS, "{name}: {} fps", p.fps);
                let ms = work(&p, fixed, liquid);
                g.frame(ms, ms.max(p.period_ms()));
                frame += 1;
                if (i + 1) % 120 == 0 && i + 1 != n {
                    row(&mut out, name, frame, &g);
                }
            }
            row(&mut out, name, frame, &g);
        }
        assert!(g.plan().fps >= lowest.fps);
    }
    out
}

#[test]
fn scenes_match_the_spec() {
    let got = run();
    if std::env::var("GOVERNOR_REGEN").is_ok() {
        std::fs::write(spec("expected.csv"), &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(spec("expected.csv")).unwrap();
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "expected.csv line {}", i + 1);
    }
    assert_eq!(got.lines().count(), want.lines().count());
}

#[test]
fn idle_devices_stay_at_full_fidelity() {
    for mode in [Mode::Battery, Mode::Normal, Mode::Performance] {
        let base = Base {
            liquid_cells: 56,
            liquid_hz: 120,
            sparkles: 1.0,
            rim_lobes: 4,
        };
        let mut g = Governor::new(mode, 120, base);
        for _ in 0..5000 {
            let p = g.plan();
            g.frame(1.5, p.period_ms());
        }
        assert_eq!((g.rung(), g.downs), (0, 0), "{mode:?}");
    }
}

#[test]
fn ladder_order_and_floor() {
    let base = Base {
        liquid_cells: 80,
        liquid_hz: 120,
        sparkles: 1.0,
        rim_lobes: 4,
    };
    let l = ladder(Mode::Normal, 120, base);
    // Frame rate above 60 first, then the liquid grid, and 24 fps last.
    assert_eq!((l[0].fps, l[1].fps, l[2].fps), (120, 90, 72));
    let first_fid = l.iter().position(|p| p.liquid_cells < 80).unwrap();
    assert_eq!(l[first_fid].fps, 60);
    assert!(l[..first_fid].iter().all(|p| p.liquid_cells == 80));
    assert_eq!(l.last().unwrap().fps, FLOOR_FPS);
    assert_eq!(l.last().unwrap().liquid_cells, 28);
    // The grid stays at 40 or finer until the liquid's rate, sparkles and rim lobes are down.
    let coarse = l.iter().position(|p| p.liquid_cells < 40).unwrap();
    assert!(l[..coarse].iter().all(|p| p.fps >= 60));
    assert_eq!(l[coarse - 1].rim_lobes, 2);
    assert_eq!(l[coarse - 1].liquid_hz, 30);
    // Each rung changes one thing.
    for w in l.windows(2) {
        let d = (w[0].fps != w[1].fps) as i32
            + (w[0].liquid_cells != w[1].liquid_cells) as i32
            + (w[0].liquid_hz != w[1].liquid_hz) as i32
            + (w[0].sparkles != w[1].sparkles) as i32
            + (w[0].rim_lobes != w[1].rim_lobes) as i32;
        assert_eq!(d, 1, "{:?} -> {:?}", w[0], w[1]);
    }
    assert_eq!(Mode::Battery.targets(120), (30, 30));
    assert_eq!(Mode::Performance.targets(60), (60, 60));
    assert_eq!(Mode::Normal.targets(144), (144, 60));
}

#[test]
fn fixed_stays_at_rung_zero() {
    let base = Base {
        liquid_cells: 40,
        liquid_hz: 60,
        sparkles: 1.0,
        rim_lobes: 3,
    };
    let mut g = Governor::new(Mode::Normal, 120, base);
    g.fixed = true;
    for _ in 0..600 {
        g.frame(50.0, 50.0);
    }
    assert_eq!(g.plan(), ladder(Mode::Normal, 120, base)[0]);
}

#[test]
fn a_spike_does_not_stick() {
    // Two slow frames (a GC) don't step down; three do, and it comes back up within seconds.
    let base = Base {
        liquid_cells: 40,
        liquid_hz: 60,
        sparkles: 1.0,
        rim_lobes: 3,
    };
    let mut g = Governor::new(Mode::Normal, 120, base);
    for _ in 0..100 {
        g.frame(2.0, 8.33);
    }
    g.frame(30.0, 30.0);
    g.frame(30.0, 30.0);
    assert_eq!(g.rung(), 0);
    g.frame(30.0, 30.0);
    assert!(g.rung() > 0);
    for _ in 0..600 {
        let p = g.plan();
        g.frame(2.0, p.period_ms());
    }
    assert_eq!(g.rung(), 0);
}
