//! The playground's liquid shape on the processor: it steps, the stream of ink stirs it, dragging
//! sloshes it and letting go springs it back, and the uniforms fill the look's block and the
//! shape's.

use engine::fluid::FluidCore;
use playground::goo::{Goo, Stream};
use playground::settings::S;

fn stirred() -> Goo {
    let mut g = Goo::default();
    g.vals[S::SHAPE as usize] = 0.0;
    g.vals[S::FEATURE_CELLS as usize] = 1.0 / FluidCore::H_REF;
    g.vals[S::DETAIL as usize] = 24.0 * FluidCore::H_REF;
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
    for kind in 0..4 {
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
        if kind >= 2 {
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
    let [liq, ink, hgt, glints, _, _] = &g.maps;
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
    let mut g = stirred();
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    g.uniforms(&names, &mut u);
    assert_eq!(u.len(), names.len() * 4 + 8 * 4);
    assert!(u.iter().all(|x| x.is_finite()));
    let look = names.len() * 4;
    // The shape's middle and corners (a circle: as round as it is big), device px; its half size.
    let r = 0.55 * 0.5 * 300.0 * 2.0;
    assert_eq!(g.get(playground::settings::S::SHAPE), 0.0, "a circle");
    assert_eq!(&u[look..look + 3], &[400.0, 300.0, r]);
    assert_eq!(&u[look + 28..look + 31], &[r, r, r]);
    // Its maps are on once it stepped.
    assert_eq!(u[look + 11], 1.0);
}

#[test]
fn the_stirred_shape_draws_inked_and_lit() {
    let mut g = stirred();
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

#[test]
fn text_makes_the_water_over_it_shallow() {
    let mut g = Goo::default();
    g.size = (400.0, 300.0);
    g.dpr = 2.0;
    // A bar of "text" across the middle, 120 x 24 CSS px.
    let (w, h) = (300u32, 200u32);
    let mut cover = vec![0u8; (w * h) as usize];
    for y in 76..124 {
        for x in 30..270 {
            cover[(y * w + x) as usize] = 255;
        }
    }
    g.set_text(w, h, &cover);
    for _ in 0..90 {
        g.advance(1.0 / 60.0);
    }
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    g.uniforms(&names, &mut u);
    let shoal = names.iter().position(|n| *n == "shoal").unwrap();
    assert!(u[shoal * 4] > 0.5, "the look thins the water over it");
    assert_eq!(u[names.len() * 4 + 31], 1.0, "text on");
    // The surface map's alpha: lower (shallower) under the bar than away from it.
    let m = &g.maps[2];
    let a = |x: u32, y: u32| m.rgba[((y * m.w + x) * 4 + 3) as usize];
    let (mx, my) = (m.w / 2, m.h / 2);
    assert!(
        a(mx, my) < a(mx, my + m.h / 4),
        "under the text {} vs away {}",
        a(mx, my),
        a(mx, my + m.h / 4)
    );
    let maps = std::array::from_fn(|k| g.maps[k].clone());
    let cpu = playground::cpu::Cpu { u, names, maps };
    let rgba = cpu.draw(800, 600);
    if let Ok(path) = std::env::var("PLAYGROUND_TEXT_PICTURE") {
        std::fs::write(path, engine::look::golden::png::encode(800, 600, &rgba)).unwrap();
    }
}

#[test]
fn each_press_of_the_stream_pours_its_own_colour() {
    // With the bucket's Random colours (off, each press pours its bucket's own colour).
    let mut g = Goo::default();
    g.vals[S::B1_RANDOM as usize] = 1.0;
    let at = |x| {
        Some(Stream {
            x,
            y: 200.0,
            vx: 0.0,
            vy: 0.0,
        })
    };
    let mut colours = Vec::new();
    for press in 0..2 {
        for k in 0..30 {
            g.stream_at(at(150.0 + k as f32 + press as f32 * 60.0));
            g.advance(1.0 / 60.0);
            if k == 1 || k == 29 {
                colours.push(g.ink());
            }
        }
        g.stream_at(None);
    }
    assert_eq!(colours[0], colours[1], "one colour all through a press");
    assert_eq!(colours[2], colours[3]);
    assert_ne!(colours[0], colours[2], "a new colour each press");
}

/// Typing pushes the liquid at the caret, and a burst swirls it all through (Oryx's).
#[test]
fn typing_and_a_burst_stir_the_still_liquid() {
    let still = || {
        let mut g = Goo::default();
        g.vals[S::SHAPE as usize] = 2.0;
        g.size = (400.0, 300.0);
        g.dpr = 2.0;
        for _ in 0..30 {
            g.advance(1.0 / 60.0);
        }
        g
    };
    let mut calm = still();
    let mut typed = still();
    let mut burst = still();
    for k in 0..5 {
        typed.typed((200.0 + 8.0 * k as f32, 150.0), true);
        for _ in 0..4 {
            typed.advance(1.0 / 60.0);
        }
    }
    burst.burst();
    for _ in 0..20 {
        calm.advance(1.0 / 60.0);
        burst.advance(1.0 / 60.0);
    }
    assert!(
        flow(&typed) > 2 * flow(&calm) + 10,
        "typing: {} calm: {}",
        flow(&typed),
        flow(&calm)
    );
    assert!(
        flow(&burst) > 2 * flow(&calm) + 10,
        "burst: {} calm: {}",
        flow(&burst),
        flow(&calm)
    );
}

/// One grid: cells of Cell size, and a shape too big for the processor's cost limit gets coarser
/// cells, the ripple (Feature size) as it was.
#[test]
fn a_shape_too_big_for_the_cost_limit_gets_coarser_cells_and_keeps_its_ripple() {
    let most = playground::goo::PROCESSOR_MOST_CELLS;
    let mut g = Goo::default();
    g.size = (1200.0, 800.0);
    g.vals[S::SHAPE as usize] = 0.0;
    g.vals[S::DETAIL as usize] = 0.8;
    g.vals[S::FEATURE_CELLS as usize] = 17.5;
    assert!((g.ripple() - 14.0).abs() < 1e-3);
    assert_eq!(g.cell(), 0.8);
    g.advance(1.0 / 60.0);
    let o = g.out();
    assert!(
        (o.cells_x + 2) * (o.cells_y + 2) <= most,
        "{}x{}",
        o.cells_x,
        o.cells_y
    );
    assert!(g.cell_in_use() > 1.2 * g.cell(), "{}", g.cell_in_use());
    assert!((g.ripple() - 14.0).abs() < 1e-3);
    // A small shape keeps the cells asked for.
    g.size = (300.0, 300.0);
    g.vals[S::DETAIL as usize] = 5.0;
    g.vals[S::FEATURE_CELLS as usize] = 5.6;
    g.advance(1.0 / 60.0);
    assert!((g.cell() - 5.0).abs() < 0.2, "cell {}", g.cell());
    assert!((g.cell_in_use() - g.cell()).abs() < 1e-3);
}

/// Fine cells and big ripples: past the dot's 80 cells (15.4 a ripple), a shape's grid takes as
/// many cells a ripple as asked, and the liquid still moves.
#[test]
fn a_shape_takes_many_cells_a_ripple() {
    let mut g = Goo::default();
    g.size = (300.0, 300.0);
    g.vals[S::SHAPE as usize] = 0.0;
    g.vals[S::DETAIL as usize] = 1.0;
    g.vals[S::FEATURE_CELLS as usize] = 30.0;
    assert!((g.ripple() - 30.0).abs() < 0.3, "ripple {}", g.ripple());
    g.pour(150.0, 150.0);
    for _ in 0..30 {
        g.stream_at(Some(Stream {
            x: 150.0,
            y: 150.0,
            vx: 400.0,
            vy: 0.0,
        }));
        g.advance(1.0 / 60.0);
    }
    let o = g.out();
    assert!(o.cells_x > 150, "{}", o.cells_x);
    assert!(o.kinetic.is_finite() && o.kinetic > 0.0, "{}", o.kinetic);
}

#[test]
fn the_stream_stops_pouring_when_the_right_button_lets_go() {
    // Olex 2026-12-14: "when we press right button to pour, it should stop pouring as soon as we
    // release it" (each press left a dot pouring until the next one).
    let mut g = Goo::default();
    g.size = (400.0, 300.0);
    let (x, y) = (200.0, 150.0);
    g.stream_at(Some(Stream { x, y, vx: 0.0, vy: 0.0 }));
    g.advance(0.05);
    assert_ne!(g.ink(), 0, "the held stream doesn't pour");
    g.stream_at(None);
    g.advance(0.05);
    assert_eq!(g.ink(), 0, "the pour goes on after the button let go");
}
