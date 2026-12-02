//! The playground's liquid dot on the processor: it steps, a finger stirs it, a tap pours ink, and
//! the uniforms fill the look's block and the dot's.

use playground::goo::{Finger, Goo};

fn stirred() -> Goo {
    let mut g = Goo::default();
    g.size = (400.0, 300.0);
    g.dpr = 2.0;
    g.pour(200.0, 150.0);
    for k in 0..60 {
        let x = 150.0 + k as f32 * 2.0;
        g.finger = Finger {
            x,
            y: 150.0,
            vx: 240.0,
            vy: 0.0,
            down: true,
        };
        g.advance(1.0 / 60.0);
    }
    g
}

#[test]
fn a_finger_stirs_the_liquid_and_the_maps_follow() {
    let g = stirred();
    assert!(g.steps >= 100, "{} steps", g.steps);
    let [liq, ink, hgt, glints] = &g.maps;
    for m in [liq, ink, hgt, glints] {
        assert_eq!(m.rgba.len(), (m.w * m.h * 4) as usize);
    }
    assert!(
        liq.w > 42 && liq.w == liq.h,
        "a pool many ripples across: {}x{}",
        liq.w,
        liq.h
    );
    // The flow map holds flow (red and green off 128 somewhere) and the dye map colour.
    assert!(liq.rgba.chunks(4).any(|p| (p[0] as i32 - 128).abs() > 8));
    assert!(ink.rgba.chunks(4).any(|p| p[3] > 0));
}

#[test]
fn the_uniforms_fill_every_slot_of_the_look_and_the_dot() {
    let g = stirred();
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    g.uniforms(&names, &mut u);
    assert_eq!(u.len(), names.len() * 4 + 7 * 4);
    assert!(u.iter().all(|x| x.is_finite()));
    let look = names.len() * 4;
    // The dot's middle and radius, device px.
    assert_eq!(&u[look..look + 3], &[400.0, 300.0, 240.0]);
    // Its maps are on once it stepped.
    assert_eq!(u[look + 11], 1.0);
}

#[test]
fn the_stirred_pool_draws_inked_and_lit() {
    let g = stirred();
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    g.uniforms(&names, &mut u);
    let maps = std::array::from_fn(|k| g.maps[k].clone());
    let cpu = playground::cpu::Cpu { u, names, maps };
    let (w, h) = (800usize, 600usize);
    let rgba = cpu.draw(w, h);
    if let Ok(path) = std::env::var("PLAYGROUND_PICTURE") {
        std::fs::write(path, engine::look::golden::png::encode(w, h, &rgba)).unwrap();
    }
    let lit = (0..w * h)
        .filter(|&i| {
            let p = engine::look::rt::V2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            cpu.field(p) < 0.0 && rgba[i * 4..i * 4 + 3].iter().any(|&c| c > 25)
        })
        .count();
    assert!(lit > 10_000, "only {lit} lit pixels inside the pool");
}
