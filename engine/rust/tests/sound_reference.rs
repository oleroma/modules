//! Checks the sound (the mixer, its voices, the room, the low cut, the wobble, the goo's sounds and
//! effects, and notes rendered offline) against what swipely's own Kotlin wrote for
//! `engine/spec/sound/scenes.txt` (blocks.csv and offline.csv, from `spec/refgen`).

use engine::sound::{
    curve, offline, Effect, Instrument, Patch, Sound, SoundBank, SynthMixer, Trigger,
};
use std::fs;
use std::path::PathBuf;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/sound")
}

fn crc32(xs: &[f32]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for x in xs {
        for b in x.to_bits().to_le_bytes() {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    (c >> 1) ^ 0xEDB8_8320
                } else {
                    c >> 1
                };
            }
        }
    }
    !c
}

const SIGNALS: [&str; 22] = [
    "kick",
    "size",
    "place",
    "viscosity",
    "damping",
    "tension",
    "stir",
    "flow",
    "eddies",
    "shear",
    "swing",
    "rim",
    "finger",
    "wobble",
    "env_pick",
    "env_open",
    "env_run",
    "env_snap",
    "env_landing",
    "env_rim",
    "env_flash",
    "env_wall",
];
const PARAMS: [&str; 7] = [
    "level",
    "pitch",
    "brightness",
    "decay",
    "hold",
    "pan",
    "reverb",
];
const INSTRUMENTS: [&str; 12] = [
    "ratchet", "sine", "triangle", "square", "saw", "noise", "pluck", "wood", "bell", "glass",
    "soft", "built",
];
const CURVES: [&str; 4] = ["lin", "late", "early", "bell"];

fn idx(list: &[&str], s: &str) -> i32 {
    list.iter()
        .position(|x| *x == s)
        .unwrap_or_else(|| panic!("unknown name {s}")) as i32
}

fn trigger_of(s: &str) -> Trigger {
    engine::bank::trigger_of(s).unwrap_or_else(|| panic!("unknown trigger {s}"))
}

fn effect(a: &[&str]) -> Effect {
    Effect {
        signal: idx(&SIGNALS, a[0]),
        param: idx(&PARAMS, a[1]),
        amount_pct: a[2].parse().unwrap(),
        curve: a.get(3).map_or(curve::LINEAR, |c| idx(&CURVES, c)),
        smooth: a.get(4).map_or(0, |x| x.parse().unwrap()),
        fade_ms: a.get(5).map_or(250, |x| x.parse().unwrap()),
    }
}

fn patch(kvs: &[&str]) -> Patch {
    let mut p = Patch::default();
    for kv in kvs {
        let (k, v) = kv.split_once('=').unwrap();
        let x: f32 = v.parse().unwrap();
        let i = || v.parse::<i32>().unwrap();
        match k {
            "instrument" => p.instrument = Instrument::of(i()),
            "hz" => p.hz = x,
            "level" => p.level = x,
            "pan" => p.pan = x,
            "sharp" => p.sharp = x,
            "ring" => p.ring = i(),
            "body" => p.body = x,
            "delayMs" => p.delay_ms = x,
            "vary" => p.vary = x,
            "seed" => p.seed = i(),
            "attackMs" => p.attack_ms = x,
            "hold" => p.hold = x,
            "releaseMs" => p.release_ms = x,
            "glideFromHz" => p.glide_from_hz = x,
            "glideMs" => p.glide_ms = x,
            "wobDepth" => p.wob_depth = x,
            "wobHz" => p.wob_hz = x,
            "wobSettleMs" => p.wob_settle_ms = x,
            "wobOvershoot" => p.wob_overshoot = x,
            "wobSquash" => p.wob_squash = x,
            "wobRingMs" => p.wob_ring_ms = x,
            "wobAlone" => p.wob_alone = v == "1",
            "reverb" => p.reverb = x,
            "ringK" => p.ring_k = x,
            "bodyK" => p.body_k = x,
            "source" => p.source = i(),
            "kick" => p.kick = x,
            "size" => p.size = x,
            "place" => p.place = x,
            "viscosity" => p.viscosity = x,
            "settleMs" => p.settle_ms = x,
            "liquidHold" => p.liquid_hold = x,
            _ => panic!("unknown patch key {k}"),
        }
    }
    p
}

/// A `sound` line's v1 sound.
fn sound_of(a: &[&str]) -> Sound {
    let int = |i: usize| a[i].parse::<i32>().unwrap();
    Sound {
        trigger: Some(trigger_of(a[0])),
        instrument: Instrument::of(idx(&INSTRUMENTS, a[1])),
        hz: int(2),
        sharp_pct: int(3),
        ring_level: int(4),
        body_pct: int(5),
        attack_ms: int(6),
        release_ms: int(7),
        glide_pct: int(8),
        glide_ms: int(9),
        level_pct: int(10),
        reverb_pct: int(11),
        vary_pct: int(12),
        pentatonic: a[13] == "1",
        chance_pct: int(14),
        gap_ms: int(15),
        gate_pct: int(16),
        on: a[17] == "1",
        effects: Vec::new(),
    }
}

/// What the mixer gave block `n` of `scene`, as blocks.csv has it (floats as bits).
fn block_row(scene: &str, n: i32, any: bool, mixer: &SynthMixer) -> Vec<String> {
    let f = |x: f32| x.to_bits().to_string();
    let o = &mixer.out;
    let b = mixer.block;
    let wb = &mixer.wobble;
    let mut row = vec![
        scene.to_string(),
        n.to_string(),
        (any as i32).to_string(),
        crc32(o).to_string(),
    ];
    for v in [
        o[0],
        o[1],
        o[b],
        o[2 * b - 1],
        wb.core,
        wb.core_c,
        wb.s,
        wb.c,
        mixer.stir,
        mixer.flow,
        mixer.side,
        mixer.eddies,
        mixer.shear,
        mixer.finger,
    ] {
        row.push(f(v));
    }
    row
}

/// An `offline` line's note, rendered alone, as notes.csv has it (floats as bits).
fn offline_row(scene: &str, note_n: i32, a: &[&str]) -> Vec<String> {
    let f = |x: f32| x.to_bits().to_string();
    let fl = |i: usize| a[i].parse::<f32>().unwrap();
    let p = patch(&a[1..]);
    let o = offline::render(&p, fl(0));
    let mut row = vec![
        scene.to_string(),
        note_n.to_string(),
        o.len().to_string(),
        crc32(&o).to_string(),
    ];
    for v in [
        o[0],
        o[o.len() / 4],
        o[o.len() / 2],
        o[o.len() - 1],
        offline::length_ms(&p),
    ] {
        row.push(f(v));
    }
    row
}

/// The rows the Rust port gives for the scenes: blocks and offline notes, as the Kotlin writes them.
fn run() -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let text = fs::read_to_string(spec().join("scenes.txt")).unwrap();
    let mut blocks = Vec::new();
    let mut notes = Vec::new();
    let mut scene = String::new();
    let mut mixer = SynthMixer::new(192);
    let mut click: Vec<Effect> = Vec::new();
    let mut sounds: Vec<Sound> = Vec::new();
    let (mut n, mut note_n) = (0, 0);
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let a = &w[1..];
        let fl = |i: usize| a[i].parse::<f32>().unwrap();
        let int = |i: usize| a[i].parse::<i32>().unwrap();
        match w[0] {
            "scene" => {
                scene = a[0].to_string();
                mixer = SynthMixer::new(if a.len() > 1 {
                    a[1].parse().unwrap()
                } else {
                    192
                });
                click.clear();
                sounds.clear();
                n = 0;
                note_n = 0;
            }
            "settings" => {
                mixer.max_voices = int(0);
                mixer.room = fl(1);
                mixer.stereo = fl(2);
                mixer.volume = fl(3);
                mixer.viscosity = fl(4);
                mixer.settle_ms = fl(5);
            }
            "click" => click.push(effect(a)),
            "sound" => sounds.push(sound_of(a)),
            "fx" => sounds.last_mut().unwrap().effects.push(effect(a)),
            "bank" => mixer.set_bank(SoundBank {
                click_effects: click.clone(),
                sounds: sounds.clone(),
            }),
            "note" => {
                mixer.start(&mut patch(a));
            }
            "event" => mixer.event(int(0), fl(1), fl(2), fl(3)),
            "pulse" => mixer.pulse(int(0), fl(1), fl(2)),
            "follow" => {
                let s: Vec<f32> = (0..20).map(|i| fl(1 + i)).collect();
                mixer.follow(&s, fl(0));
            }
            "liquid" => mixer.liquid(fl(0), fl(1), fl(2)),
            "churn" => mixer.churn(fl(0), fl(1)),
            "release" => mixer.release_held(),
            "reset" => mixer.reset(),
            "render" => {
                for _ in 0..int(0) {
                    let any = mixer.render(if a.len() > 1 { fl(1) } else { 1.0 });
                    n += 1;
                    blocks.push(block_row(&scene, n, any, &mixer));
                }
            }
            "offline" => {
                note_n += 1;
                notes.push(offline_row(&scene, note_n, a));
            }
            op => panic!("unknown op {op}"),
        }
    }
    (blocks, notes)
}

/// A Kotlin CSV row with its floats as bits, as [`run`] writes them.
fn expected(file: &str, floats_from: usize) -> Vec<Vec<String>> {
    let text = fs::read_to_string(spec().join(file)).unwrap();
    text.lines()
        .skip(1)
        .map(|l| {
            l.split(',')
                .enumerate()
                .map(|(i, c)| {
                    if i >= floats_from {
                        c.parse::<f32>().unwrap().to_bits().to_string()
                    } else {
                        c.to_string()
                    }
                })
                .collect()
        })
        .collect()
}

/// The blocks that differ from Swipely's Kotlin on purpose: a new bank lets the old one's sounds
/// go, and one held on a state fades from as loud as it was. The Kotlin lifted it to its full
/// level first (Olex's review list 2026-12-23, number 17).
const MOVED: (&str, std::ops::RangeInclusive<i32>) = ("edges", 74..=83);

#[test]
fn sound_matches_swipely() {
    let (blocks, notes) = run();
    let want_blocks = expected("blocks.csv", 4);
    let want_notes = expected("offline.csv", 4);
    assert_eq!(blocks.len(), want_blocks.len(), "blocks");
    assert_eq!(notes.len(), want_notes.len(), "offline notes");
    let mut bad = Vec::new();
    let mut moved = Vec::new();
    for (got, want) in blocks
        .iter()
        .zip(&want_blocks)
        .chain(notes.iter().zip(&want_notes))
    {
        if got != want && want[0] == MOVED.0 && MOVED.1.contains(&want[1].parse().unwrap()) {
            moved.push(want[1].clone());
        } else if got != want {
            bad.push(format!(
                "{}#{}: got {:?}\n  want {:?}",
                want[0], want[1], got, want
            ));
        }
    }
    assert_eq!(moved.len(), MOVED.1.count(), "blocks that moved: {moved:?}");
    let values = (want_blocks.len() + want_notes.len()) * 18;
    assert!(
        bad.is_empty(),
        "{} of {} rows differ; first:\n{}",
        bad.len(),
        blocks.len() + notes.len(),
        bad[..bad.len().min(4)].join("\n")
    );
    println!(
        "sound: {} blocks and {} offline notes bit for bit (~{values} values)",
        blocks.len(),
        notes.len()
    );
}
