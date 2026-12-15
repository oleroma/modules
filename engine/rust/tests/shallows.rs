//! Shallows: what lies on a shape's liquid (letters, icons) raises the floor under it, so the
//! water there is thin, the water it lifts piles round it, and putting something on the liquid
//! stirs it. Off (Shallows 1), nothing changes.

use engine::blocks::shape::Shape;
use engine::fluid::{Domain, Floor, FluidCore, FluidInput, FluidOutput, Marks, Placed};
use std::sync::Arc;

fn frame() -> Arc<Domain> {
    let (hx, hy) = (3.0f32, 1.0f32);
    Arc::new(Domain::polygon(
        &[(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)],
        0.05,
    ))
}

/// A "letter": a box `hw` by `hh` radii each way round (`cx`, 0), on a floor over the frame.
fn letter(cx: f32, hw: f32, hh: f32) -> Arc<Floor> {
    let step = 0.02;
    let (cols, rows) = ((6.0 / step) as usize, (2.0 / step) as usize);
    let mut cover = vec![0f32; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (
                -3.0 + (c as f32 + 0.5) * step,
                -1.0 + (r as f32 + 0.5) * step,
            );
            if (x - cx).abs() < hw && y.abs() < hh {
                cover[r * cols + c] = 1.0;
            }
        }
    }
    Arc::new(Floor {
        x0: -3.0,
        y0: -1.0,
        step,
        cols,
        rows,
        cover,
        parts: Vec::new(),
    })
}

fn input(d: &Arc<Domain>) -> FluidInput {
    let mut i = FluidInput {
        domain: Some(d.clone()),
        r: 20.0,
        dt: 1.0 / 60.0,
        ..FluidInput::default()
    };
    i.look.compress = 1.0;
    i.look.see_through = 1.0;
    i.look.surface_from_liquid = 1.0;
    i
}

fn run(core: &mut FluidCore, i: &FluidInput, o: &mut FluidOutput, steps: usize) {
    for _ in 0..steps {
        core.step(i, o);
    }
}

#[test]
fn the_water_over_a_letter_is_held_at_its_depth_and_piles_round_it() {
    let d = frame();
    let (mut core, mut o) = (FluidCore::new(), FluidOutput::default());
    let mut i = input(&d);
    run(&mut core, &i, &mut o, 10);
    i.floor = Some(letter(0.0, 0.4, 0.5));
    i.shallow = 0.3;
    run(&mut core, &i, &mut o, 240);
    let over = core.depth_at(0.0, 0.0);
    assert!(over < 0.4, "over the letter {over}");
    let beside = core.depth_at(0.7, 0.0);
    assert!(beside > 1.0, "beside the letter {beside}");
    let far = core.depth_at(2.5, 0.0);
    assert!(far > 0.9 && far.is_finite(), "far off {far}");
}

#[test]
fn a_letter_put_on_the_liquid_stirs_it() {
    let d = frame();
    let mut i = input(&d);
    let (mut core, mut o) = (FluidCore::new(), FluidOutput::default());
    // Settle with nothing on it, so what moves after is the letter's doing.
    i.look.motion.turbulence = 0.0;
    run(&mut core, &i, &mut o, 120);
    let calm = core.swirl_mean();
    i.floor = Some(letter(-1.0, 0.15, 0.3));
    i.shallow = 0.0;
    i.shallow_rise = 0.05;
    let mut most = 0f32;
    for _ in 0..30 {
        core.step(&i, &mut o);
        most = most.max(core.swirl_mean());
    }
    assert!(
        most > calm * 2.0 + 1e-3,
        "calm {calm}, after the letter {most}"
    );
}

#[test]
fn off_changes_nothing() {
    let d = frame();
    let (mut a, mut b) = (FluidCore::new(), FluidCore::new());
    let (mut oa, mut ob) = (FluidOutput::default(), FluidOutput::default());
    let mut ia = input(&d);
    ia.swirl_burst = 1.0;
    let mut ib = ia.clone();
    ib.floor = Some(letter(0.0, 0.4, 0.5));
    ib.shallow = 1.0;
    for s in 0..60 {
        if s == 1 {
            ia.swirl_burst = 0.0;
            ib.swirl_burst = 0.0;
        }
        a.step(&ia, &mut oa);
        b.step(&ib, &mut ob);
    }
    assert_eq!(oa.liquid[..], ob.liquid[..]);
    assert_eq!(oa.height[..], ob.height[..]);
}

/// The same letter as a shape (a fast SDF) in place of a drawn floor.
fn letter_shape(cx: f32, hw: f32, hh: f32) -> Arc<Marks> {
    Arc::new(Marks {
        shapes: vec![Placed {
            x: cx,
            y: 0.0,
            shape: Shape::Box {
                hx: hw,
                hy: hh,
                round: 0.0,
            },
        }],
        blend: 0.0,
    })
}

#[test]
fn a_letter_as_a_shape_holds_the_water_as_a_drawn_one_does() {
    let d = frame();
    let (mut core, mut o) = (FluidCore::new(), FluidOutput::default());
    let mut i = input(&d);
    run(&mut core, &i, &mut o, 10);
    i.marks = Some(letter_shape(0.0, 0.4, 0.5));
    i.shallow = 0.3;
    run(&mut core, &i, &mut o, 240);
    let over = core.depth_at(0.0, 0.0);
    assert!(over < 0.4, "over the letter {over}");
    let beside = core.depth_at(0.7, 0.0);
    assert!(beside > 1.0, "beside the letter {beside}");
}

#[test]
fn a_shapes_cover_is_the_same_at_any_grid_size() {
    let m = letter_shape(0.0, 0.4, 0.5);
    // Its area summed over cells of each size, radii².
    let area = |size: f32| {
        let n = (4.0 / size) as i32;
        let mut a = 0.0;
        for r in -n..n {
            for c in -n..n {
                let (x, y) = ((c as f32 + 0.5) * size, (r as f32 + 0.5) * size);
                a += m.cover(x, y, size, 0.0) * size * size;
            }
        }
        a
    };
    let exact = 0.8 * 1.0;
    for size in [0.05, 0.1, 0.17, 0.25] {
        let a = area(size);
        assert!((a - exact).abs() < 0.05, "cells {size}: area {a}");
    }
    // Inside and far off are whole and open at every size.
    for size in [0.05, 0.25] {
        assert_eq!(m.cover(0.0, 0.0, size, 0.0), 1.0);
        assert_eq!(m.cover(1.5, 0.0, size, 0.0), 0.0);
    }
}

#[test]
fn close_shapes_melt_together_with_a_smooth_min() {
    let bx = |x: f32| Placed {
        x,
        y: 0.0,
        shape: Shape::Box {
            hx: 0.1,
            hy: 0.3,
            round: 0.05,
        },
    };
    let hard = Marks {
        shapes: vec![bx(-0.15), bx(0.15)],
        blend: 0.0,
    };
    let soft = Marks {
        blend: 0.3,
        ..hard.clone()
    };
    // Between the two (0.05 off each): open when hard, covered when they melt.
    assert!(hard.sd(0.0, 0.0, 1.0) > 0.0);
    assert!(soft.sd(0.0, 0.0, 1.0) < 0.0);
    // Well nearer one than the other, the blend changes nothing.
    assert!((soft.sd(1.6, 0.0, 3.0) - hard.sd(1.6, 0.0, 3.0)).abs() < 1e-5);
}
