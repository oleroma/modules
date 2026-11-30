//! Checks the goo dot's liquid (FluidCore) against what swipely's own Kotlin wrote for
//! `engine/spec/fluid/scenes.txt` (steps.csv, maps.csv, from `spec/refgen`).

use engine::fluid::{FluidCore, FluidInput, FluidOutput};
use std::fs;
use std::path::PathBuf;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/fluid")
}

fn rows(name: &str) -> Vec<Vec<String>> {
    let csv = fs::read_to_string(spec().join(name)).unwrap_or_else(|_| panic!("{name}"));
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

fn num(s: &str) -> f32 {
    s.parse().unwrap_or_else(|_| panic!("number: {s}"))
}

/// CRC-32 (IEEE), as java.util.zip.CRC32.
fn crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// What one step gives, in steps.csv's order after scene and step.
pub fn step_row(core: &FluidCore, o: &FluidOutput) -> (Vec<f32>, String) {
    let mut v = vec![
        o.ink_unrest,
        o.reach,
        o.top,
        o.swirl,
        o.flow_x,
        o.flow_y,
        o.core_x,
        o.core_y,
        o.kinetic,
        o.curl,
        o.shear,
    ];
    v.extend_from_slice(&o.push);
    let drawn: String = [o.glints_drawn, o.height_drawn, o.liquid_drawn, o.ink_drawn]
        .iter()
        .map(|&b| if b { '1' } else { '0' })
        .collect();
    let mut tail = vec![o.cells as f32];
    tail.push(o.glint_n as f32);
    tail.push(o.wall_n as f32);
    tail.extend_from_slice(&o.glint_ev);
    tail.extend_from_slice(&o.wall_ev);
    let (mut sx, mut sy, mut sp) = (0f32, 0f32, 0f32);
    for k in 0..core.sparkle_count() {
        let px = core.sparkle_x(k);
        if px.is_nan() {
            continue;
        }
        sx += px;
        sy += core.sparkle_y(k);
        sp += core.sparkle_phase(k);
    }
    tail.push(core.sparkle_count() as f32);
    tail.extend_from_slice(&[
        sx,
        sy,
        sp,
        core.swirl_mean(),
        core.squeeze_mean(),
        core.depth_top(),
        core.ink_total(3),
    ]);
    v.extend(tail);
    (v, drawn)
}

#[test]
fn fluid_matches_swipely() {
    let text = fs::read_to_string(spec().join("scenes.txt")).unwrap();
    let steps = rows("steps.csv");
    let maps = rows("maps.csv");
    let mut core = FluidCore::new();
    let mut inp = FluidInput::default();
    let mut out = FluidOutput::default();
    let mut scene = String::new();
    let mut n = 0;
    let (mut sr, mut mr) = (0, 0);
    let (mut values, mut exact, mut worst_rel) = (0, 0, 0f32);
    let mut first_off: Option<String> = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let x = |i: usize| num(w[i + 1]);
        match w[0] {
            "scene" => {
                scene = w[1].to_string();
                core = FluidCore::new();
                inp = FluidInput::default();
                out = FluidOutput::default();
                n = 0;
            }
            "look" => {
                for kv in &w[1..] {
                    let (k, v) = kv.split_once('=').unwrap();
                    let f = || -> f32 { v.parse().unwrap() };
                    let l = &mut inp.look;
                    match k {
                        "density" => l.density = f(),
                        "brightness" => l.brightness = f(),
                        "size" => l.size = f(),
                        "twinkle" => l.twinkle = f(),
                        "ink" => l.ink = f(),
                        "inkPour" => l.ink_pour = f(),
                        "inkDiffusion" => l.ink_diffusion = f(),
                        "flakeGlow" => l.flake_glow = f(),
                        "pearl" => l.pearl = f(),
                        "surfaceFromLiquid" => l.surface_from_liquid = f(),
                        "compress" => l.compress = f(),
                        "seeThrough" => l.see_through = f(),
                        "depthGlow" => l.depth_glow = v == "1",
                        "flowGlow" => l.flow_glow = v == "1",
                        "flowClear" => l.flow_clear = v == "1",
                        "cloud" => l.cloud = f(),
                        "slosh" => l.motion.slosh = f(),
                        "settleMs" => l.motion.settle_ms = f(),
                        "curve" => l.motion.curve = f(),
                        "turbulence" => l.motion.turbulence = f(),
                        "drive" => l.motion.drive = f(),
                        _ => panic!("look {k}"),
                    }
                }
            }
            "dot" => {
                inp.cx = x(0);
                inp.cy = x(1);
                inp.r = x(2);
                inp.shape = w[4].parse().unwrap();
                inp.squash = x(4);
                inp.angle = x(5);
            }
            "part" => {
                for k in 0..6 {
                    inp.parts[inp.part_n * 6 + k] = x(k);
                }
                inp.part_n += 1;
            }
            "noparts" => inp.part_n = 0,
            "colors" => {
                inp.base_color = u32::from_str_radix(w[1], 16).unwrap() as i32;
                inp.ink_color = u32::from_str_radix(w[2], 16).unwrap() as i32;
            }
            "sparkles" => inp.sparkles = x(0),
            "finger" => {
                inp.finger_x = x(0);
                inp.finger_y = x(1);
                inp.finger_vx = x(2);
                inp.finger_vy = x(3);
            }
            "nofinger" => {
                inp.finger_x = f32::NAN;
                inp.finger_y = f32::NAN;
                inp.finger_vx = 0.0;
                inp.finger_vy = 0.0;
            }
            "body" => {
                inp.body_vx = x(0);
                inp.body_vy = x(1);
            }
            "tick" => {
                inp.tick_ax[inp.tick_n] = x(0);
                inp.tick_ay[inp.tick_n] = x(1);
                inp.tick_n += 1;
            }
            "drift" => {
                inp.drift_x = x(0);
                inp.drift_y = x(1);
                inp.drift_way = x(2);
            }
            "cells" => inp.cells = w[1].parse().unwrap(),
            "rim" => {
                for (k, r) in inp.rim.iter_mut().enumerate() {
                    *r = x(k);
                }
            }
            "push" => inp.want_push = w[1] == "1",
            "fresh" => inp.fresh = true,
            "forget" => inp.forget = true,
            "dt" => inp.dt = x(0),
            "slow" => inp.slow = x(0),
            "step" => {
                let count: usize = w.get(1).map_or(1, |s| s.parse().unwrap());
                for _ in 0..count {
                    core.step(&inp, &mut out);
                    n += 1;
                    inp.tick_n = 0;
                    inp.fresh = false;
                    inp.forget = false;
                    let r = &steps[sr];
                    sr += 1;
                    assert_eq!(r[0], scene);
                    assert_eq!(r[1].parse::<usize>().unwrap(), n);
                    let (got, drawn) = step_row(&core, &out);
                    let want: Vec<f32> = r[2..19]
                        .iter()
                        .chain(&r[19..20])
                        .chain(&r[21..])
                        .map(|s| num(s))
                        .collect();
                    assert_eq!(r[20], drawn, "{scene} step {n} drawn");
                    assert_eq!(got.len(), want.len(), "columns");
                    for (c, (g, e)) in got.iter().zip(&want).enumerate() {
                        values += 1;
                        if g.to_bits() == e.to_bits() || (g.is_nan() && e.is_nan()) || g == e {
                            exact += 1;
                        } else {
                            let rel = (g - e).abs() / e.abs().max(1e-3);
                            worst_rel = worst_rel.max(rel);
                            first_off.get_or_insert_with(|| {
                                format!("{scene} step {n} column {c}: rust {g}, swipely {e}")
                            });
                        }
                    }
                }
            }
            "maps" => {
                for (name, px) in [
                    ("glints", &out.glints),
                    ("height", &out.height),
                    ("liquid", &out.liquid),
                    ("ink", &out.ink),
                ] {
                    let r = &maps[mr];
                    mr += 1;
                    assert_eq!((r[0].as_str(), r[2].as_str()), (scene.as_str(), name));
                    let bytes: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
                    let crc = crc32(&bytes) as u64;
                    let mut sums = [0u64; 4];
                    let mut nonzero = 0;
                    for &p in px.iter() {
                        if p != 0 {
                            nonzero += 1;
                        }
                        for (c, s) in sums.iter_mut().enumerate() {
                            *s += ((p as u32 >> (24 - 8 * c)) & 0xFF) as u64;
                        }
                    }
                    let want_sums: Vec<u64> = r[5..9].iter().map(|s| s.parse().unwrap()).collect();
                    assert_eq!(
                        (crc, nonzero, sums.to_vec()),
                        (
                            r[3].parse::<u64>().unwrap(),
                            r[4].parse::<usize>().unwrap(),
                            want_sums
                        ),
                        "{scene} {name} map at step {n}"
                    );
                }
            }
            op => panic!("unknown op {op}"),
        }
    }
    assert_eq!(sr, steps.len());
    assert_eq!(mr, maps.len());
    println!("fluid: {exact} of {values} values bit for bit, worst {worst_rel:e} relative; first off: {first_off:?}");
    assert_eq!(exact, values, "not bit for bit: {first_off:?}");
}
