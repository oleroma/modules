//! Checks the feedback core (finger, frame clock, signals, snap events, BodyDrive) against what
//! swipely's own Kotlin wrote for `engine/spec/feedback/scenes.txt` (frames.csv, events.csv,
//! drive.csv, from `spec/refgen`).

use engine::body::GelBody;
use engine::feedback::{BodyDrive, Feedback};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Kotlin and Rust maths libraries may round exp/sin/cos/atan2 one unit in the last place apart.
const ABS: f32 = 2e-6;
const REL: f32 = 2e-5;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/feedback")
}

fn rows(name: &str) -> Vec<Vec<String>> {
    let csv = fs::read_to_string(spec().join(name)).unwrap_or_else(|_| panic!("{name}"));
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

static INEXACT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn close(g: f32, e: f32) -> bool {
    if !(g.to_bits() == e.to_bits() || (g == e) || (g.is_nan() && e.is_nan())) {
        INEXACT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    (g.is_nan() && e.is_nan()) || g == e || (g - e).abs() <= ABS + REL * e.abs()
}

fn num(s: &str) -> f32 {
    s.parse().unwrap_or_else(|_| panic!("number: {s}"))
}

#[test]
fn feedback_matches_swipely() {
    let text = fs::read_to_string(spec().join("scenes.txt")).unwrap();
    let frames = rows("frames.csv");
    let events = rows("events.csv");
    let drives = rows("drive.csv");
    let mut fb = Feedback::new();
    let mut bodies: HashMap<u64, GelBody> = HashMap::new();
    let mut drive = BodyDrive::new();
    let (mut fr, mut er, mut dr) = (0, 0, 0);
    let mut scene = String::new();
    let mut checked = 0;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| num(w[i + 1]);
        let id = || w[1].parse::<u64>().unwrap();
        let mut frame_row = false;
        let mut drive_row: Option<(usize, [f32; 16])> = None;
        match w[0] {
            "scene" => scene = w[1].to_string(),
            "frame" => fb.begin_frame(w[1].parse().unwrap()),
            "finger" => fb.finger.add(w[1].parse().unwrap(), n(1), n(2)),
            "lift" => fb.finger.reset(),
            "row" => fb.row_step(n(0), n(1)),
            "dot" => fb.dot_x = n(0),
            "make" => {
                bodies.insert(id(), GelBody::new());
            }
            "config" => bodies.get_mut(&id()).unwrap().configure(n(1), n(2)),
            "springs" => bodies.get_mut(&id()).unwrap().rim_springs(n(1), n(2), n(3)),
            "kick" => bodies.get_mut(&id()).unwrap().kick(
                n(1),
                n(2),
                n(3),
                n(4),
                w[6].parse().unwrap(),
                w[7] == "1",
            ),
            "advance" => bodies.get_mut(&id()).unwrap().advance_to(fb.frame_ms()),
            "bind" => fb.bind(id()),
            "end" => {
                let b = fb.frame_body().and_then(|i| bodies.get(&i));
                fb.end_frame(b, n(0), n(1), n(2), n(3), n(4), n(5));
                frame_row = true;
            }
            "sleep" => {
                fb.sleep();
                frame_row = true;
            }
            "dreset" => {
                drive.reset();
                drive_row = Some((0, [0.0; 16]));
            }
            "dmove" => {
                drive.move_by(n(0), n(1), n(2), w[4].parse().unwrap());
                drive_row = Some((0, [0.0; 16]));
            }
            "ddrop" => {
                drive.drop_ticks();
                drive_row = Some((0, [0.0; 16]));
            }
            "dtake" => {
                let size: usize = w[1].parse().unwrap();
                let from: usize = w.get(2).map_or(0, |s| s.parse().unwrap());
                let mut xs = vec![0f32; size];
                let mut ys = vec![0f32; size];
                let k = drive.take(&mut xs, &mut ys, from);
                let mut out = [0f32; 16];
                for i in 0..k {
                    out[2 * i] = xs[i];
                    out[2 * i + 1] = ys[i];
                }
                drive_row = Some((k, out));
            }
            op => panic!("unknown op {op}"),
        }
        if frame_row {
            let r = &frames[fr];
            fr += 1;
            assert_eq!(r[0], scene);
            let at = format!("frames.csv row {fr} ({scene} {line})");
            assert_eq!(r[2].parse::<i64>().unwrap(), fb.frame_ms(), "{at} frame_ms");
            assert_eq!(r[4].parse::<i64>().unwrap(), fb.frame_id(), "{at} frame_id");
            let shown = fb.bound_body().and_then(|i| bodies.get(&i));
            let mut got = vec![
                fb.dt_ms(),
                fb.finger.vx(),
                fb.finger.vy(),
                fb.finger.speed(),
                fb.finger_items(),
                Feedback::snap_level(shown),
                Feedback::snap_gain(shown),
            ];
            got.extend_from_slice(fb.signals());
            let want: Vec<f32> = std::iter::once(&r[3])
                .chain(&r[5..])
                .map(|s| num(s))
                .collect();
            assert_eq!(got.len(), want.len(), "{at} columns");
            for (c, (g, e)) in got.iter().zip(&want).enumerate() {
                assert!(close(*g, *e), "{at} column {c}: rust {g}, swipely {e}");
                checked += 1;
            }
            for ev in fb.take_events() {
                let r = &events[er];
                er += 1;
                let at = format!("events.csv row {er}");
                assert_eq!(r[2].parse::<i32>().unwrap(), ev.kind, "{at} kind");
                assert_eq!(r[3].parse::<i64>().unwrap(), ev.time_ms, "{at} time");
                assert!(close(ev.size, num(&r[4])), "{at} size {}", ev.size);
                assert!(close(ev.way, num(&r[5])), "{at} way {}", ev.way);
                checked += 4;
            }
        }
        if let Some((k, out)) = drive_row {
            let r = &drives[dr];
            dr += 1;
            let at = format!("drive.csv row {dr} ({line})");
            assert_eq!(r[4].parse::<i64>().unwrap(), drive.frame(), "{at} frame");
            assert_eq!(
                r[5].parse::<usize>().unwrap(),
                drive.pending(),
                "{at} pending"
            );
            assert_eq!(r[6].parse::<usize>().unwrap(), k, "{at} n");
            let got = [drive.vel_x(), drive.vel_y()].into_iter().chain(out);
            let want = [2, 3].into_iter().chain(7..23).map(|i| num(&r[i]));
            for (c, (g, e)) in got.zip(want).enumerate() {
                assert!(close(g, e), "{at} value {c}: rust {g}, swipely {e}");
                checked += 1;
            }
        }
    }
    assert_eq!(fr, frames.len(), "frames rows");
    assert_eq!(er, events.len(), "events rows");
    assert_eq!(dr, drives.len(), "drive rows");
    println!(
        "feedback: {checked} values, {} not bit for bit",
        INEXACT.load(std::sync::atomic::Ordering::Relaxed)
    );
}
