//! Compares a browser's picture with the processor's, from the same uniforms and maps: run the
//! page's test (build/playground/check), then `cargo run --release --example compare -- <dir>`.
//! The dir holds u.f32 (the uniforms), map0..3.rgba (width, height as u32, then RGBA bytes),
//! gpu.raw (the card's picture, RGBA) and gpu.dim ("w h"). Judged as the look's golden pictures
//! are between GPUs (engine/spec/look/SPEC.md): at most 3 % of pixels off by more than 2, 0.5 % by
//! more than 8, 0.1 % by more than 24, none by more than 64.
use playground::cpu::Cpu;
use playground::goo::Map;
use std::path::Path;

fn main() {
    let dir = std::env::args().nth(1).expect("the dump's folder");
    let dir = Path::new(&dir);
    let u: Vec<f32> = std::fs::read(dir.join("u.f32"))
        .unwrap()
        .chunks(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let maps = std::array::from_fn(|k| {
        let b = std::fs::read(dir.join(format!("map{k}.rgba"))).unwrap();
        let w = u32::from_le_bytes(b[0..4].try_into().unwrap());
        let h = u32::from_le_bytes(b[4..8].try_into().unwrap());
        Map {
            w,
            h,
            rgba: b[8..].to_vec(),
        }
    });
    let cpu = Cpu {
        u,
        names: engine::look::wgsl_uniforms(),
        maps,
    };
    let dim = std::fs::read_to_string(dir.join("gpu.dim")).unwrap();
    let wh: Vec<usize> = dim.split_whitespace().map(|n| n.parse().unwrap()).collect();
    let (w, h) = (wh[0], wh[1]);
    let gpu = std::fs::read(dir.join("gpu.raw")).unwrap();
    let mine = cpu.draw(w, h);
    std::fs::write(
        dir.join("cpu.png"),
        engine::look::golden::png::encode(w, h, &mine),
    )
    .unwrap();
    let n = w * h;
    let off = |t: i32| {
        (0..n)
            .filter(|&i| (0..3).any(|c| (gpu[i * 4 + c] as i32 - mine[i * 4 + c] as i32).abs() > t))
            .count()
    };
    let worst = (0..n * 4)
        .filter(|i| i % 4 != 3)
        .map(|i| (gpu[i] as i32 - mine[i] as i32).abs())
        .max()
        .unwrap_or(0);
    let pct = |k: usize| 100.0 * k as f64 / n as f64;
    let (o2, o8, o24, o64) = (off(2), off(8), off(24), off(64));
    println!(
        "{w}x{h}: worst {worst}; off >2 {:.2} %, >8 {:.2} %, >24 {:.3} %, >64 {o64} px",
        pct(o2),
        pct(o8),
        pct(o24)
    );
    let pass = pct(o2) <= 3.0 && pct(o8) <= 0.5 && pct(o24) <= 0.1 && o64 == 0;
    println!("{}", if pass { "pass" } else { "FAIL" });
    std::process::exit(if pass { 0 } else { 1 });
}
