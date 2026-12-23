//! The frame-time governor's reference scenes (engine/spec/governor). `GOVERNOR_REGEN=1 cargo test
//! --test governor_reference` writes expected.csv again, after a change to the spec.

use engine::governor::{ladder, pick_cells, Base, Governor, Mode, Plan, FLOOR_FPS};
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
    // The frame rate down to 24, then the brake (one grid level coarser) last.
    let fps: Vec<i32> = l.iter().map(|p| p.fps).collect();
    assert_eq!(fps, [120, 90, 72, 60, 45, 40, 30, 24, 24]);
    let cells: Vec<i32> = l.iter().map(|p| p.liquid_cells).collect();
    assert_eq!(cells, [80, 80, 80, 80, 80, 80, 80, 80, 56]);
    // Nothing else ever changes.
    assert!(l
        .iter()
        .all(|p| p.liquid_hz == 120 && p.sparkles == 1.0 && p.rim_lobes == 4));
    // Each rung changes one thing.
    for w in l.windows(2) {
        let d = (w[0].fps != w[1].fps) as i32 + (w[0].liquid_cells != w[1].liquid_cells) as i32;
        assert_eq!(d, 1, "{:?} -> {:?}", w[0], w[1]);
    }
    // At the coarsest level there's no brake.
    let low = Base {
        liquid_cells: 28,
        ..base
    };
    assert!(ladder(Mode::Normal, 120, low)
        .iter()
        .all(|p| p.liquid_cells == 28));
    assert_eq!(Mode::Battery.targets(120), (30, 30));
    assert_eq!(Mode::Performance.targets(60), (60, 60));
    assert_eq!(Mode::Normal.targets(144), (144, 60));
}

#[test]
fn the_brake_sticks_but_the_frame_rate_comes_back() {
    let base = Base {
        liquid_cells: 56,
        liquid_hz: 120,
        sparkles: 1.0,
        rim_lobes: 4,
    };
    let mut g = Governor::new(Mode::Normal, 120, base);
    // Far too slow even at 24 fps: down through the frame rates and the brake.
    for _ in 0..200 {
        let p = g.plan();
        g.frame(45.0, 45.0f32.max(p.period_ms()));
    }
    assert!(g.braked);
    assert_eq!(g.plan().liquid_cells, 40);
    // Then light for a long while: back to 120 fps, still at 40 cells.
    for _ in 0..20_000 {
        let p = g.plan();
        g.frame(1.0, p.period_ms());
    }
    assert_eq!((g.plan().fps, g.plan().liquid_cells), (120, 40));
    assert!(g.rungs().iter().all(|p| p.liquid_cells == 40));
}

#[test]
fn launch_picks_the_finest_grid_that_fits() {
    // A step costs 1 ms at 40 cells, growing with the cells' cube (area times solver sweeps).
    let cost = |c: i32| (c as f32 / 40.0).powi(3);
    // Normal keeps 60 fps: the liquid may take 0.35 x 16.7 = 5.8 ms a frame, 2 steps at 120 Hz.
    assert_eq!(pick_cells(Mode::Normal, 120, 80, 120, cost), 56);
    assert_eq!(pick_cells(Mode::Normal, 120, 40, 120, cost), 40);
    // Performance keeps 120: 2.9 ms, 1 step.
    assert_eq!(pick_cells(Mode::Performance, 120, 80, 120, cost), 56);
    // A slow device gets the coarsest level.
    assert_eq!(
        pick_cells(Mode::Normal, 60, 80, 120, |c| 10.0 * cost(c)),
        28
    );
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

#[test]
fn short_swipes_climb_back_once_a_load_is_gone() {
    // Swipely stayed at 40 fps, swipe after swipe, long after the music that had slowed it was
    // over: each step down taught the governor that a frame at the higher rate cost more (the load
    // had come between the two), and each pause between two swipes started its wait again.
    let base = Base {
        liquid_cells: 56,
        liquid_hz: 120,
        sparkles: 1.0,
        rim_lobes: 4,
    };
    let mut g = Governor::new(Mode::Normal, 120, base);
    let mut swipe = |ms: f32| {
        for _ in 0..40 {
            let p = g.plan();
            g.frame(ms, ms.max(p.period_ms()));
        }
        g.frame(1.0, 1500.0);
        g.plan().fps
    };
    for _ in 0..4 {
        swipe(20.0);
    }
    assert!(swipe(20.0) <= 40, "the load slows it");
    let rates: Vec<i32> = (0..12).map(|_| swipe(5.0)).collect();
    assert_eq!(rates.last(), Some(&120), "after the load: {rates:?}");
}
