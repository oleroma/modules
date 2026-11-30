//! Runs `engine/spec/body/scenes.txt` on the Rust gel body and checks every frame against the
//! traces swipely's own Kotlin wrote (`engine/spec/body/<scene>.csv`, from `spec/refgen`).

use engine::body::GelBody;
use std::fs;
use std::path::PathBuf;

/// Allowed difference per value: the Kotlin and Rust maths libraries may round exp/sin/cos one
/// unit apart in the last place, nothing more.
const ABS: f32 = 2e-6;
const REL: f32 = 2e-5;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/body")
}

fn row(t: i64, b: &GelBody) -> Vec<f32> {
    let mut r = vec![t as f32, b.swing(), b.swing_vel(), b.flat(), b.flat_vel()];
    r.extend_from_slice(&b.rim);
    r.extend_from_slice(&b.rim_vel);
    r.push(if b.awake() { 1.0 } else { 0.0 });
    r.push(b.energy());
    r.push(b.level());
    r.push(b.rim_hz());
    r
}

/// Each scene's name and its rows, as the Rust body gives them.
fn run_scenes() -> Vec<(String, Vec<Vec<f32>>)> {
    let text = fs::read_to_string(spec().join("scenes.txt")).expect("scenes.txt");
    let mut out: Vec<(String, Vec<Vec<f32>>)> = Vec::new();
    let mut body = GelBody::new();
    let mut now = 0i64;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| -> f32 { w[i + 1].parse().unwrap() };
        match w[0] {
            "scene" => {
                out.push((w[1].to_string(), Vec::new()));
                body = GelBody::new();
                now = 0;
                body.advance_to(now);
            }
            "configure" => body.configure(n(0), n(1)),
            "springs" => body.rim_springs(n(0), n(1), n(2)),
            "kick" => body.kick(n(0), n(1), n(2), n(3), w[5].parse().unwrap(), w[6] == "1"),
            "push" => {
                let mut dv = [0f32; GelBody::RIMS + 1];
                for (i, d) in dv.iter_mut().enumerate() {
                    *d = n(i);
                }
                body.push(&dv);
            }
            "tug" => body.tug(n(0)),
            "reset" => body.reset(),
            "frame" => {
                let dt: i64 = w[1].parse().unwrap();
                let count: usize = w.get(2).map_or(1, |c| c.parse().unwrap());
                for _ in 0..count {
                    now += dt;
                    body.advance_to(now);
                    out.last_mut()
                        .expect("frame before scene")
                        .1
                        .push(row(now, &body));
                }
            }
            op => panic!("unknown op: {op}"),
        }
    }
    out
}

#[test]
fn gel_body_matches_swipely() {
    let scenes = run_scenes();
    assert!(scenes.len() >= 7, "expected the reference scenes");
    let mut worst = (0f32, String::new());
    for (name, rows) in &scenes {
        let csv = fs::read_to_string(spec().join(format!("{name}.csv")))
            .unwrap_or_else(|_| panic!("{name}.csv"));
        let mut lines = csv.lines();
        let header: Vec<&str> = lines.next().unwrap().split(',').collect();
        let want: Vec<Vec<f32>> = lines
            .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
            .collect();
        assert_eq!(want.len(), rows.len(), "{name}: frame count");
        for (i, (got, exp)) in rows.iter().zip(&want).enumerate() {
            assert_eq!(got.len(), exp.len(), "{name}: columns");
            for c in 0..got.len() {
                let (g, e) = (got[c], exp[c]);
                let d = (g - e).abs();
                let allowed = ABS + REL * e.abs();
                assert!(
                    d <= allowed,
                    "{name} frame {i} (t {} ms) {}: rust {g} swipely {e} (off by {d})",
                    exp[0],
                    header[c]
                );
                let r = d / allowed;
                if r > worst.0 {
                    worst = (r, format!("{name} t {} {}", exp[0], header[c]));
                }
            }
        }
    }
    eprintln!(
        "worst value used {:.0}% of its tolerance ({})",
        worst.0 * 100.0,
        worst.1
    );
}
