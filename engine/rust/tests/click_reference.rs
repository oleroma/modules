//! Checks the click maker (ClickTuning, RatchetSynth.fill, SoundFx.noteAt, Melodies) against what
//! swipely's own Kotlin wrote for `engine/spec/click/cases.txt` (patches.csv and notes.csv, from
//! `spec/refgen`).

use engine::click::{fill, ClickTuning, SoundFx};
use engine::sound::Patch;
use std::fs;
use std::path::PathBuf;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/click")
}

fn f(x: f32) -> String {
    // Java's Float.toString, for the values these cases give: shortest digits, "x.0" for whole ones.
    let s = format!("{x:?}");
    if let Some(e) = s.find('e') {
        let (m, e) = s.split_at(e);
        let m = if m.contains('.') {
            m.to_string()
        } else {
            format!("{m}.0")
        };
        return format!("{m}E{}", &e[1..]);
    }
    s
}

fn tuning(kvs: &[&str]) -> ClickTuning {
    let mut t = ClickTuning::default();
    for kv in kvs {
        let (k, v) = kv.split_once('=').unwrap();
        let i = || v.parse::<i32>().unwrap();
        match k {
            "pitchPct" => t.pitch_pct = i(),
            "pitchNote" => t.pitch_note = i(),
            "sharpness" => t.sharpness_pct = i(),
            "ring" => t.ring_level = i(),
            "body" => t.body_pct = i(),
            "double" => t.double_pct = i(),
            "variation" => t.variation_pct = i(),
            "contrast" => t.contrast_pct = i(),
            "wobbleOvershoot" => t.wobble_overshoot_pct = i(),
            "wobbleSquash" => t.wobble_squash_pct = i(),
            "wobbleHz" => t.wobble_hz_tenths = i(),
            "wobbleSettle" => t.wobble_settle_ms = i(),
            "wobbleDepth" => t.wobble_depth_cents = i(),
            "octave" => t.octave = i(),
            "instrument" => t.instrument = v.to_string(),
            "attack" => t.attack_ms = i(),
            "hold" => t.hold_pct = i(),
            "release" => t.release_ms = i(),
            "repeat" => t.repeat_count = i(),
            "gap" => t.repeat_gap_ms = i(),
            "fade" => t.repeat_fade_pct = i(),
            _ => panic!("unknown key {k}"),
        }
    }
    t
}

#[test]
fn the_click_maker_matches_swipely() {
    let cases = fs::read_to_string(spec().join("cases.txt")).unwrap();
    let patches = fs::read_to_string(spec().join("patches.csv")).unwrap();
    let notes = fs::read_to_string(spec().join("notes.csv")).unwrap();
    let mut want_p = patches.lines().skip(1);
    let mut want_n = notes.lines().skip(1);
    let mut n = 0;
    for line in cases.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        n += 1;
        let a: Vec<&str> = line.split_whitespace().collect();
        match a[0] {
            "fill" => {
                let t = tuning(&a[4..]);
                let mut p = Patch::default();
                fill(
                    &mut p,
                    &t,
                    a[1].parse().unwrap(),
                    a[2].parse().unwrap(),
                    a[3].parse().unwrap(),
                );
                let (count, gap, fade) = t.pulses();
                let got = [
                    n.to_string(),
                    p.instrument.id().to_string(),
                    f(p.hz),
                    f(p.level),
                    f(p.sharp),
                    p.ring.to_string(),
                    f(p.body),
                    f(p.vary),
                    p.seed.to_string(),
                    f(p.attack_ms),
                    f(p.hold),
                    f(p.release_ms),
                    f(p.wob_depth),
                    f(p.wob_hz),
                    f(p.wob_settle_ms),
                    f(p.wob_overshoot),
                    f(p.wob_squash),
                    f(p.wob_ring_ms),
                    f(p.ring_k),
                    f(p.body_k),
                    count.to_string(),
                    f(gap),
                    f(fade),
                ]
                .join(",");
                assert_eq!(got, want_p.next().unwrap(), "case {n}: {line}");
            }
            "note" => {
                let fx = SoundFx {
                    melody: a[1].into(),
                    melody_mode: a[2].into(),
                    scale: a[3].into(),
                    step_cents: a[4].parse().unwrap(),
                    direction: a[5].into(),
                    ..SoundFx::default()
                };
                let c = fx.note_at(a[6].parse().unwrap(), a[7].parse().unwrap());
                let got = format!("{n},{}", c.map(f).unwrap_or_default());
                assert_eq!(got, want_n.next().unwrap(), "case {n}: {line}");
            }
            _ => panic!("unknown case {line}"),
        }
    }
}
