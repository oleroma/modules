//! The frame's CPU parts against swipely's own Kotlin (engine/spec/frame), bit for bit.

use engine::frame::glow::{self, GlowMotion, InnerFx};
use engine::frame::lamp::{self, Lamp};
use engine::frame::quality::{self, AnimQuality};
use engine::frame::sleep::{self, EngineSleep};
use std::path::PathBuf;

fn rows(name: &str) -> Vec<Vec<String>> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../spec/frame")
        .join(name);
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(str::to_string).collect())
        .collect()
}

fn f(s: &str) -> f32 {
    s.parse().unwrap_or_else(|_| panic!("not a float: {s}"))
}
fn i(s: &str) -> i64 {
    s.parse().unwrap_or_else(|_| panic!("not an int: {s}"))
}
fn opt(s: &str) -> Option<i32> {
    (s != "-").then(|| i(s) as i32)
}
fn same(what: &str, got: f32, want: &str) {
    let w = f(want);
    assert!(
        got.to_bits() == w.to_bits() || (got.is_nan() && w.is_nan()),
        "{what}: {got} but swipely {want}"
    );
}

#[test]
fn lamp_matches_swipely() {
    let r = rows("lamp.csv");
    for row in &r {
        let on = match row[0].as_str() {
            "-" => None,
            s => Some(s == "1"),
        };
        let l = Lamp::of(
            on,
            opt(&row[1]),
            opt(&row[2]),
            opt(&row[3]),
            opt(&row[4]),
            opt(&row[5]),
        );
        let what = row[..6].join(",");
        same(&what, l.strength, &row[6]);
        assert_eq!(l.color as i64, i(&row[7]), "{what} colour");
        let got = [
            l.x,
            l.y,
            l.z,
            l.ambient,
            l.shade_x(),
            l.shade_y(),
            l.half_x(),
            l.half_y(),
            l.half_z(),
        ];
        for (k, g) in got.iter().enumerate() {
            same(&format!("{what} #{k}"), *g, &row[8 + k]);
        }
    }
    assert_eq!(r.len(), 3528);
}

#[test]
fn shell_matches_swipely() {
    for row in rows("shell.csv") {
        let (cz, h, k, n) = (f(&row[0]), f(&row[1]), f(&row[2]), f(&row[3]));
        let what = row[..4].join(",");
        same(&format!("way {what}"), glow::way(cz, h, n), &row[4]);
        same(
            &format!("light {what}"),
            glow::shell_light(cz, h, k, n),
            &row[5],
        );
        same(
            &format!("cover {what}"),
            glow::shell_cover(cz, h, k, n),
            &row[6],
        );
        same(&format!("dome {what}"), glow::dome_cos(cz), &row[7]);
    }
}

#[test]
fn fx_matches_swipely() {
    for row in rows("fx.csv") {
        let x = InnerFx {
            thickness: f(&row[0]),
            strength: f(&row[1]),
            clarity: f(&row[2]),
            motion: f(&row[3]),
            ..InnerFx::default()
        };
        let snap = f(&row[4]);
        let flare = GlowMotion::flare(&row[5] == "1", f(&row[6]));
        let what = row[..7].join(",");
        same(&format!("tau {what}"), x.tau(), &row[7]);
        assert_eq!(x.clear(), &row[8] == "1", "clear {what}");
        assert_eq!(x.animated(snap, flare), &row[9] == "1", "animated {what}");
        same(&format!("gain {what}"), x.gain(snap, flare), &row[10]);
        same(
            &format!("thickness {what}"),
            x.thickness_now(flare),
            &row[11],
        );
        same(&format!("flare {what}"), flare, &row[12]);
    }
}

#[test]
fn conversions_match_swipely() {
    for row in rows("convert.csv") {
        let a: Vec<i32> = row[1..5].iter().map(|s| i(s) as i32).collect();
        let got = match row[0].as_str() {
            "thicknessOf" => glow::thickness_of(a[0], a[1]),
            "clarityOf" => glow::clarity_of(a[0] == 1, a[1]),
            "glowOf" => glow::glow_of(a[0], a[1], a[2], a[3]),
            "falloffOf" => glow::falloff_of(a[0], a[1]),
            "thicknessStep" => glow::thickness_step(a[0]) as i32,
            "pctOf" => lamp::pct_of(a[0]),
            w => panic!("{w}"),
        };
        assert_eq!(got as i64, i(&row[5]), "{}", row.join(","));
    }
}

#[test]
fn motion_matches_swipely() {
    let mut m = GlowMotion::default();
    for row in rows("motion.csv") {
        m.frame(i(&row[0]), f(&row[1]), f(&row[2]), i(&row[3]));
        let what = row[..4].join(",");
        same(&what, m.dt, &row[4]);
        assert_eq!(m.frame_id, i(&row[5]), "{what}");
        assert_eq!(m.switches, i(&row[6]), "{what}");
        same(&what, m.x, &row[7]);
        same(&what, m.y, &row[8]);
        assert_eq!(m.now(), i(&row[9]), "{what}");
    }
}

#[test]
fn sleep_matches_swipely() {
    let mut s = EngineSleep::default();
    for row in rows("sleep.csv") {
        let what = row.join(",");
        let out = match row[0].as_str() {
            "energy" => {
                same(
                    &what,
                    sleep::energy(
                        f(&row[1]),
                        f(&row[2]),
                        f(&row[3]),
                        f(&row[4]),
                        &row[5] == "1",
                    ),
                    &row[6],
                );
                continue;
            }
            "frame" => s
                .frame(
                    i(&row[1]),
                    i(&row[2]),
                    &row[3] == "1",
                    f(&row[4]),
                    &row[5] == "1",
                )
                .to_string(),
            "input" => {
                s.input(i(&row[1]));
                "-".into()
            }
            "moved" => (s.moved(f(&row[1]), f(&row[2]), f(&row[3])) as i32).to_string(),
            "skip" => {
                s.skip(i(&row[1]));
                "-".into()
            }
            "resumes" => (s.resumes(i(&row[1])) as i32).to_string(),
            "reset" => {
                s.reset();
                "-".into()
            }
            w => panic!("{w}"),
        };
        assert_eq!(out, row[6], "{what}");
        assert_eq!(s.state as i64, i(&row[7]), "state {what}");
        same(&format!("level {what}"), s.level, &row[8]);
    }
}

#[test]
fn quality_matches_swipely() {
    for row in rows("quality.csv") {
        let mode = match row[0].as_str() {
            "battery" => quality::BATTERY,
            "balanced" => quality::BALANCED,
            "smooth" => quality::SMOOTH,
            "custom" => quality::CUSTOM,
            _ => -1,
        };
        let mut q = AnimQuality::default();
        q.read(
            mode,
            i(&row[1]) as i32,
            i(&row[2]) as i32,
            i(&row[3]) as i32,
            i(&row[4]) as i32,
        );
        let what = row[..5].join(",");
        let ints = [q.fps_cap as i64, q.liquid_hz as i64];
        assert_eq!(ints, [i(&row[5]), i(&row[6])], "{what}");
        same(&what, q.sparkles, &row[7]);
        assert_eq!(
            [
                q.liquid_cells as i64,
                q.rim_lobes as i64,
                q.liquid_rim as i64,
                q.idle_fps as i64
            ],
            [i(&row[8]), i(&row[9]), i(&row[10]), i(&row[11])],
            "{what}"
        );
        same(&what, q.idle_period_ms(), &row[12]);
        assert_eq!(q.liquid_step_ms(), i(&row[13]), "{what}");
        same(&what, q.frame_period_ms(), &row[14]);
    }
}
