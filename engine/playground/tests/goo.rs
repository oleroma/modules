//! The playground's liquid shape on the processor: it steps, the stream of ink stirs it, dragging
//! sloshes it and letting go springs it back, and the uniforms fill the look's block and the
//! shape's.

use playground::goo::{Goo, Stream};
use playground::settings::S;

fn stirred() -> Goo {
    let mut g = Goo::default();
    g.size = (400.0, 300.0);
    g.dpr = 2.0;
    g.pour(200.0, 150.0);
    for k in 0..60 {
        let x = 170.0 + k as f32;
        g.stream_at(Some(Stream {
            x,
            y: 150.0,
            vx: 60.0,
            vy: 0.0,
        }));
        g.advance(1.0 / 60.0);
    }
    g.stream_at(None);
    g
}

/// How much the liquid moves: the flow map's red and green off still, summed.
fn flow(g: &Goo) -> i64 {
    g.maps[0]
        .rgba
        .chunks(4)
        .map(|p| (p[0] as i64 - 128).abs() + (p[1] as i64 - 128).abs())
        .sum()
}

#[test]
fn dragging_sloshes_and_letting_go_springs_back() {
    let mut g = Goo::default();
    g.size = (400.0, 300.0);
    for _ in 0..60 {
        g.advance(1.0 / 60.0);
    }
    let still = flow(&g);
    g.grab();
    for _ in 0..20 {
        g.drag(6.0, 0.0);
        g.advance(1.0 / 60.0);
    }
    let dragged = flow(&g);
    assert!(
        dragged > still + 200,
        "dragging sloshes: {still} -> {dragged}"
    );
    assert_eq!(g.offset, (120.0, 0.0));
    g.release();
    for _ in 0..240 {
        g.advance(1.0 / 60.0);
    }
    assert_eq!(g.offset, (0.0, 0.0), "back in its place");
}

#[test]
fn every_shape_fills_with_liquid() {
    for kind in 0..3 {
        let mut g = Goo::default();
        g.size = (400.0, 300.0);
        g.vals[S::SHAPE as usize] = kind as f32;
        for _ in 0..10 {
            g.advance(1.0 / 60.0);
        }
        let b = g.shape();
        let m = &g.maps[0];
        assert!(m.w > 4 && m.h > 4, "shape {kind}: {}x{}", m.w, m.h);
        // A pill is wider than tall, the others as wide as tall.
        if kind == 2 {
            assert!(b.hx > 1.5 * b.hy && m.w > m.h, "pill {}x{}", m.w, m.h);
        } else {
            assert_eq!(b.hx, b.hy);
        }
    }
}

#[test]
fn the_stream_stirs_the_liquid_and_the_maps_follow() {
    let g = stirred();
    assert!(g.steps >= 100, "{} steps", g.steps);
    let [liq, ink, hgt, glints] = &g.maps;
    for m in [liq, ink, hgt, glints] {
        assert_eq!(m.rgba.len(), (m.w * m.h * 4) as usize);
    }
    assert!(
        liq.w > 42 && liq.w == liq.h,
        "a shape many ripples across: {}x{}",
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
    assert_eq!(u.len(), names.len() * 4 + 8 * 4);
    assert!(u.iter().all(|x| x.is_finite()));
    let look = names.len() * 4;
    // The shape's middle and corners (a circle: as round as it is big), device px; its half size.
    let r = 0.55 * 0.5 * 300.0 * 2.0;
    assert_eq!(&u[look..look + 3], &[400.0, 300.0, r]);
    assert_eq!(&u[look + 28..look + 31], &[r, r, r]);
    // Its maps are on once it stepped.
    assert_eq!(u[look + 11], 1.0);
}

#[test]
fn the_stirred_shape_draws_inked_and_lit() {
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
    assert!(lit > 10_000, "only {lit} lit pixels inside the shape");
}
