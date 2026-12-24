//! The slider audit: what each setting does to the picture and the motion. Each setting run at
//! its lowest, its default and its highest through the same scene (a pour, a stream, the shape
//! dragged and let go, text on it), drawn by the look on the processor. Prints a table and the
//! pairs of settings that change the picture the same way.
//! `cargo test --release --test audit -- --ignored --nocapture`

use playground::goo::{Goo, Stream};
use playground::settings::{S, SETTINGS};

const W: usize = 240;
const H: usize = 180;

/// The scene with setting `i` at `v` (None: all defaults): the last picture and how much the
/// liquid moved over the run (the flow map off still, summed each frame).
fn scene(i: Option<usize>, v: f32) -> (Vec<u8>, f64) {
    let mut g = Goo::default();
    g.vals[S::SHAPE as usize] = 0.0;
    g.size = (W as f32, H as f32);
    g.dpr = dpr();
    // AUDIT_LAMP=1: the lamp on (what only shows in its light); AUDIT_SURFACE=1: a surface pattern.
    if std::env::var("AUDIT_LAMP").is_ok() {
        g.vals[S::LAMP as usize] = 100.0;
    }
    if let Some(b) = std::env::var("AUDIT_SPARKLES")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        g.vals[S::SPARKLES as usize] = b;
    }
    if std::env::var("AUDIT_SURFACE").is_ok() {
        g.vals[S::SURFACE as usize] = 5.0;
    }
    if let Some(i) = i {
        g.vals[i] = v;
    }
    // A bar of "text" across the middle.
    let (tw, th) = (120u32, 90u32);
    let mut cover = vec![0u8; (tw * th) as usize];
    for y in 38..52 {
        for x in 20..100 {
            cover[(y * tw + x) as usize] = 255;
        }
    }
    g.set_text(tw, th, &cover);
    g.pour(120.0, 90.0);
    let mut moved = 0.0f64;
    let mut pics = Vec::new();
    let flow = |g: &Goo| {
        g.maps[0]
            .rgba
            .chunks(4)
            .map(|p| (p[0] as f64 - 128.0).abs() + (p[1] as f64 - 128.0).abs())
            .sum::<f64>()
            / (g.maps[0].rgba.len() / 4).max(1) as f64
    };
    for k in 0..150 {
        if k < 40 {
            let a = k as f32 * 0.15;
            g.stream_at(Some(Stream {
                x: 120.0 + 30.0 * a.cos(),
                y: 90.0 + 20.0 * a.sin(),
                vx: -300.0 * a.sin(),
                vy: 200.0 * a.cos(),
            }));
        } else if k == 40 {
            g.stream_at(None);
            g.grab();
        } else if k < 70 {
            g.drag(if k % 10 < 5 { 6.0 } else { -6.0 }, 0.0);
        } else if k == 70 {
            g.release();
        }
        g.advance(1.0 / 60.0);
        moved += flow(&g);
        // The picture while the stream stirs and while the shape is dragged too (AUDIT_TIMES=1):
        // what changes only while it moves shows there.
        if std::env::var("AUDIT_TIMES").is_ok() && (k == 30 || k == 60) {
            pics.extend(draw(&mut g));
        }
    }
    pics.extend(draw(&mut g));
    (pics, moved / 150.0)
}

/// The picture now, drawn by the look on the processor.
fn draw(g: &mut Goo) -> Vec<u8> {
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    g.uniforms(&names, &mut u);
    let maps = std::array::from_fn(|k| g.maps[k].clone());
    let cpu = playground::cpu::Cpu { u, names, maps };
    let d = dpr() as usize;
    cpu.draw(W * d, H * d)
}

/// AUDIT_DPR=3: device pixels a point (sparkles are a pixel or two at 1).
fn dpr() -> f32 {
    std::env::var("AUDIT_DPR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0)
}

/// AUDIT_ONLY=a,b: only these settings (by name).
fn only(name: &str) -> bool {
    std::env::var("AUDIT_ONLY").map_or(true, |v| v.split(',').any(|n| n == name))
}

fn diff(a: &[u8], b: &[u8]) -> Vec<f32> {
    a.chunks(4)
        .zip(b.chunks(4))
        .flat_map(|(p, q)| (0..3).map(move |c| p[c] as f32 - q[c] as f32))
        .collect()
}

/// The share of pixels changed by more than 8 of 255 in a channel, %.
fn changed(d: &[f32]) -> f32 {
    100.0
        * d.chunks(3)
            .filter(|p| p.iter().any(|x| x.abs() > 8.0))
            .count() as f32
        / (d.len() / 3) as f32
}

fn mean_abs(d: &[f32]) -> f32 {
    d.iter().map(|x| x.abs()).sum::<f32>() / d.len() as f32
}

#[test]
#[ignore]
fn audit() {
    let (base, base_m) = scene(None, 0.0);
    let (again, _) = scene(None, 0.0);
    println!(
        "noise (default twice): {:.3}",
        mean_abs(&diff(&base, &again))
    );
    println!("setting | look at lowest (mean, pixels changed) | at highest | motion lowest / default / highest");
    let mut spans = Vec::new();
    for (i, d) in SETTINGS.iter().enumerate() {
        if !only(d.name) {
            continue;
        }
        // A direction's ends are the same way: its other end is half way round.
        let top = if d.name == "lamp_direction" {
            (d.default + 180.0) % 360.0
        } else {
            d.max
        };
        let (lo, lo_m) = scene(Some(i), d.min);
        let (hi, hi_m) = scene(Some(i), top);
        let (dl, dh) = (diff(&lo, &base), diff(&hi, &base));
        println!(
            "{:22} {:9} | {:6.2} {:5.1}% | {:6.2} {:5.1}% | {:6.2} / {:6.2} / {:6.2}",
            d.label,
            d.group,
            mean_abs(&dl),
            changed(&dl),
            mean_abs(&dh),
            changed(&dh),
            lo_m,
            base_m,
            hi_m
        );
        spans.push((d.label, diff(&hi, &lo)));
    }
    println!("pairs changing the picture the same way (|cos| > 0.85):");
    for a in 0..spans.len() {
        for b in a + 1..spans.len() {
            let (x, y) = (&spans[a].1, &spans[b].1);
            let (nx, ny) = (
                x.iter().map(|v| v * v).sum::<f32>().sqrt(),
                y.iter().map(|v| v * v).sum::<f32>().sqrt(),
            );
            if nx < 1.0 || ny < 1.0 {
                continue;
            }
            let c = x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>() / (nx * ny);
            if c.abs() > 0.85 {
                println!("  {} ~ {} ({c:.2})", spans[a].0, spans[b].0);
            }
        }
    }
}
