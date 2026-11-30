//! Checks SwingAhead and BounceTaps (plan, mix) against what swipely's own Kotlin wrote for
//! `engine/spec/taps/*.txt` (`*.csv`, from `spec/refgen`).

use engine::taps::{BounceTaps, SwingAhead};
use std::fs;
use std::path::PathBuf;

/// Kotlin and Rust maths libraries may round exp/sin/cos/atan2 one unit in the last place apart.
const ABS: f32 = 2e-6;
const REL: f32 = 2e-5;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/taps")
}

fn rows(name: &str) -> Vec<Vec<String>> {
    let csv = fs::read_to_string(spec().join(name)).unwrap_or_else(|_| panic!("{name}"));
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

fn close(g: f32, e: f32) -> bool {
    (g.is_nan() && e.is_nan()) || (g - e).abs() <= ABS + REL * e.abs()
}

fn num(s: &str) -> f32 {
    s.parse().unwrap()
}

#[test]
fn swing_ahead_matches_swipely() {
    let rows = rows("swing.csv");
    assert!(rows.len() >= 9);
    for r in rows {
        let [x, v, wd, sigma, t] = [0, 1, 2, 3, 4].map(|i| num(&r[i]));
        let got = [
            SwingAhead::zero_in(x, v, wd, sigma),
            SwingAhead::peak_in(x, v, wd, sigma),
            SwingAhead::swing_at(x, v, wd, sigma, t),
            SwingAhead::place_at(x, v, wd, sigma, t),
        ];
        for (c, g) in got.iter().enumerate() {
            assert!(close(*g, num(&r[5 + c])), "{r:?} column {c}: rust {g}");
        }
    }
}

#[test]
fn plan_matches_swipely() {
    let rows = rows("plan.csv");
    assert!(rows.len() >= 13);
    for r in rows {
        let [x, v, hz, settle, follow] = [0, 1, 2, 3, 4].map(|i| num(&r[i]));
        let snapped = r[5] == "1";
        let [kick, carry, top] = [6, 7, 8].map(|i| num(&r[i]));
        let mut taps = BounceTaps::new();
        let mut ms = [0f32; BounceTaps::MAX];
        let mut level = [0f32; BounceTaps::MAX];
        let n = if kick != 0.0 {
            // As swipely's generator: the cue's kicked core, then planned with the row's `snapped`.
            let keep = carry.clamp(0.0, 1.0);
            let cx = x * keep;
            let cv = BounceTaps::kicked(cx, v * keep, hz, kick, top);
            BounceTaps::plan(cx, cv, hz, settle, follow, snapped, &mut ms, &mut level)
        } else {
            taps.cue(0, x, v, hz, settle, 0.0, carry, top);
            BounceTaps::plan(x, v, hz, settle, follow, snapped, &mut ms, &mut level)
        };
        assert_eq!(n, r[9].parse::<usize>().unwrap(), "{r:?}: count");
        for i in 0..BounceTaps::MAX {
            assert!(
                close(ms[i], num(&r[10 + 2 * i])),
                "{r:?}: ms{i} rust {}",
                ms[i]
            );
            assert!(
                close(level[i], num(&r[11 + 2 * i])),
                "{r:?}: level{i} rust {}",
                level[i]
            );
        }
    }
}

#[test]
fn mix_matches_swipely() {
    let rows = rows("mix.csv");
    assert!(rows.len() >= 5);
    for r in rows {
        let step: i32 = r[0].parse().unwrap();
        let size: usize = r[1].parse().unwrap();
        let [each, attack, decay, k] = [2, 3, 4, 5].map(|i| num(&r[i]));
        let taps: Vec<f32> = r[6].split(' ').map(num).collect();
        let at: Vec<f32> = taps.iter().step_by(2).copied().collect();
        let lv: Vec<f32> = taps.iter().skip(1).step_by(2).copied().collect();
        let mut amps: Vec<i32> = (0..size)
            .map(|i| if i < 3 { 200 - 60 * i as i32 } else { 0 })
            .collect();
        BounceTaps::mix(&mut amps, step, at.len(), &at, &lv, each, attack, decay, k);
        let want: Vec<i32> = r[7].split(' ').map(|a| a.parse().unwrap()).collect();
        assert_eq!(amps, want, "{r:?}");
        assert!(
            close(BounceTaps::length_ms(at.len(), &at, each), num(&r[8])),
            "{r:?}: length"
        );
    }
}
