//! The liquid in a shape of its own ([`Domain`]): oryx-win's frame, a long rounded rectangle.
//! swipely has no such shape, so there is no reference to match: these check that it behaves
//! (stays in its shape, keeps finite, pours ink where asked, grows its grid with the shape and
//! coarsens past Most cells, carries its flow when the shape changes) and that the dot is untouched.

use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use std::sync::Arc;

/// A rounded rectangle `hx` by `hy` radii each way, corners `round` radii, as a polygon.
fn rounded(hx: f32, hy: f32, round: f32) -> Vec<(f32, f32)> {
    let mut p = Vec::new();
    let corners = [
        (hx - round, hy - round, 0.0f32),
        (-hx + round, hy - round, 90.0),
        (-hx + round, -hy + round, 180.0),
        (hx - round, -hy + round, 270.0),
    ];
    for (cx, cy, a0) in corners {
        for k in 0..=8 {
            let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
            p.push((cx + round * a.cos(), cy + round * a.sin()));
        }
    }
    p
}

fn frame(hx: f32) -> Arc<Domain> {
    Arc::new(Domain::polygon(&rounded(hx, 1.0, 0.9), 0.05))
}

fn input(d: &Arc<Domain>) -> FluidInput {
    let mut i = FluidInput {
        domain: Some(d.clone()),
        r: 20.0,
        cx: 0.0,
        cy: 0.0,
        dt: 1.0 / 60.0,
        ..FluidInput::default()
    };
    i.look.ink = 0.9;
    i.look.brightness = 0.8;
    i.look.compress = 1.0;
    i.look.see_through = 1.0;
    i.look.surface_from_liquid = 1.0;
    i.look.motion.slosh = 1.0;
    i.base_color = 0xFF3050A0u32 as i32;
    i.ink_color = 0xFFFF6AF7u32 as i32;
    i
}

/// Runs `steps` frames, shaking the frame sideways now and then and drifting it.
fn run(core: &mut FluidCore, i: &mut FluidInput, o: &mut FluidOutput, steps: usize) {
    for s in 0..steps {
        i.tick_n = 0;
        if s % 40 < 4 {
            i.tick_ax[0] = if s % 80 < 40 { 9000.0 } else { -9000.0 };
            i.tick_ay[0] = 1500.0;
            i.tick_n = 1;
        }
        i.drift_x = 0.1;
        i.drift_y = -0.05;
        i.drift_way = s as f32 * 0.01;
        core.step(i, o);
        i.fresh = false;
    }
}

#[test]
fn the_sdf_is_negative_inside_and_positive_outside() {
    let d = frame(10.0);
    assert!((d.half_x - 10.0).abs() < 1e-4 && (d.half_y - 1.0).abs() < 1e-4);
    assert!(d.at(0.0, 0.0) < -0.9 && d.at(0.0, 0.0) > -1.1);
    assert!(d.at(9.5, 0.0) < -0.4);
    assert!(d.at(0.0, 1.5) > 0.4);
    assert!(d.at(12.0, 0.0) > 1.9);
    // The corners are round: just inside the box's corner is outside the shape.
    assert!(d.at(9.95, 0.95) > 0.0);
}

#[test]
fn a_long_frame_gets_a_long_grid_of_the_dots_cells() {
    let d = frame(10.0);
    let mut core = FluidCore::new();
    let mut i = input(&d);
    let mut o = FluidOutput::default();
    core.step(&i, &mut o);
    // The dot's cells at rest: 2 · 2.6 radii over 40.
    let h = 2.0 * FluidCore::MIN_R / FluidCore::CELLS as f32;
    assert!(
        o.cells_x as f32 >= 20.0 / h && o.cells_y as f32 >= 2.0 / h,
        "{} {}",
        o.cells_x,
        o.cells_y
    );
    assert!(o.cells_x > 5 * o.cells_y);
    assert!(o.reach_x > 10.0 && o.reach_y > 1.0 && o.reach_y < 1.5);
    assert!(o.height.len() >= ((o.cells_x + 2) * (o.cells_y + 2)) as usize);
    // Past Most cells it coarsens.
    i.most_cells = 2000;
    core.step(&i, &mut o);
    assert!(
        ((o.cells_x + 2) * (o.cells_y + 2)) <= 2000 && o.cells_x > 5 * o.cells_y,
        "{} {}",
        o.cells_x,
        o.cells_y
    );
    assert!(core.cells_across() == o.cells_x as usize && core.cells_down() == o.cells_y as usize);
}

#[test]
fn the_liquid_moves_stays_finite_and_keeps_to_its_shape() {
    let d = frame(10.0);
    let mut core = FluidCore::new();
    let mut i = input(&d);
    i.fresh = true;
    let mut o = FluidOutput::default();
    let mut moved = 0f32;
    for _ in 0..6 {
        run(&mut core, &mut i, &mut o, 50);
        assert!(o.kinetic.is_finite() && o.top.is_finite() && o.swirl.is_finite());
        moved = moved.max(o.kinetic);
    }
    assert!(moved > 1e-4, "the shakes stir it: {moved}");
    let n = core.sparkle_count();
    assert!(
        n > 1000,
        "sparkles fill the whole frame, as many to the area as the dot: {n}"
    );
    let mut placed = 0;
    for k in 0..n {
        let x = core.sparkle_x(k);
        if x.is_nan() {
            continue;
        }
        placed += 1;
        assert!(
            d.at(x, core.sparkle_y(k)) < 0.02,
            "sparkle {k} at {x} {}",
            core.sparkle_y(k)
        );
    }
    assert!(placed > n * 9 / 10);
    // Glints stay on their grid.
    assert!(o.glints_drawn && (o.glint_cols * o.glint_rows) as usize <= o.glints.len());
    assert!(o.glint_cols > 4 * o.glint_rows);
    // It calms when left alone.
    let mut still = i.clone();
    still.drift_x = 0.0;
    still.drift_y = 0.0;
    still.tick_n = 0;
    for _ in 0..600 {
        core.step(&still, &mut o);
    }
    assert!(o.kinetic < moved * 0.05, "{} {moved}", o.kinetic);
}

#[test]
fn ink_pours_where_asked() {
    let d = frame(10.0);
    let mut core = FluidCore::new();
    let mut i = input(&d);
    i.pour_x = -6.0;
    i.fresh = true;
    let mut o = FluidOutput::default();
    for _ in 0..60 {
        core.step(&i, &mut o);
        i.fresh = false;
    }
    assert!(o.ink_drawn);
    let w = (o.cells_x + 2) as usize;
    let at = |x: f32| {
        let c = ((x + o.reach_x) / (2.0 * o.reach_x) * o.cells_x as f32 + 0.5) as usize;
        let r = (o.cells_y as usize + 2) / 2;
        o.ink[r * w + c]
    };
    let red = |c: i32| (c >> 16) & 0xFF;
    // The pink ink is at -6, the blue base far from it.
    assert!(
        red(at(-6.0)) > red(at(6.0)) + 60,
        "{:x} {:x}",
        at(-6.0),
        at(6.0)
    );
}

#[test]
fn a_frame_that_grows_keeps_its_flow() {
    let mut core = FluidCore::new();
    let small = frame(8.0);
    let mut i = input(&small);
    i.fresh = true;
    let mut o = FluidOutput::default();
    run(&mut core, &mut i, &mut o, 30);
    let before = o.kinetic;
    assert!(before > 0.0);
    let big = frame(10.0);
    i.domain = Some(big.clone());
    i.tick_n = 0;
    core.step(&i, &mut o);
    assert!(o.kinetic > before * 0.3, "{} {before}", o.kinetic);
    assert!(o.cells_x as f32 > 20.0 / (2.0 * FluidCore::MIN_R / 40.0));
}

#[test]
fn the_same_run_gives_the_same_numbers_and_the_dot_is_untouched() {
    let d = frame(10.0);
    let go = || {
        let mut core = FluidCore::new();
        let mut i = input(&d);
        i.fresh = true;
        let mut o = FluidOutput::default();
        run(&mut core, &mut i, &mut o, 120);
        (o.kinetic, o.swirl, o.top, o.ink.clone(), o.glints.clone())
    };
    assert!(go() == go());
    // A core that ran a shape, back on the dot, steps as a fresh dot core does.
    let dot = |core: &mut FluidCore| {
        let mut i = FluidInput {
            r: 30.0,
            fresh: true,
            ..FluidInput::default()
        };
        i.look.ink = 0.5;
        let mut o = FluidOutput::default();
        core.step(&i, &mut o);
        (o.cells, o.cells_x, o.cells_y, o.reach, o.glint_cols)
    };
    let mut used = FluidCore::new();
    let mut i = input(&d);
    let mut o = FluidOutput::default();
    used.step(&i, &mut o);
    i.domain = None;
    let fresh = dot(&mut FluidCore::new());
    assert_eq!(dot(&mut used), fresh);
    assert_eq!(fresh.1, 40);
}

#[test]
fn a_move_is_felt_all_through_a_long_frame_not_only_its_middle() {
    let d = frame(10.0);
    let mut core = FluidCore::new();
    let mut i = input(&d);
    i.look.motion.drift = 0.0;
    i.fresh = true;
    let mut o = FluidOutput::default();
    core.step(&i, &mut o);
    i.fresh = false;
    for _ in 0..3 {
        i.tick_ax[0] = 6000.0;
        i.tick_ay[0] = 0.0;
        i.tick_n = 1;
        core.step(&i, &mut o);
    }
    i.tick_n = 0;
    core.step(&i, &mut o);
    // How far each third of the frame's columns is from still (the liquid map's rg).
    let cols = (o.cells_x + 2) as usize;
    let rows = (o.cells_y + 2) as usize;
    let mut thirds = [0f32; 3];
    for y in 1..rows - 1 {
        for x in 1..cols - 1 {
            let c = o.liquid[y * cols + x] as u32;
            let (r, g) = (
                ((c >> 16) & 0xFF) as f32 - 128.0,
                ((c >> 8) & 0xFF) as f32 - 128.0,
            );
            thirds[(3 * (x - 1) / (cols - 2)).min(2)] += r.abs() + g.abs();
        }
    }
    assert!(thirds[1] > 0.0, "{thirds:?}");
    assert!(
        thirds[0] > 0.3 * thirds[1] && thirds[2] > 0.3 * thirds[1],
        "{thirds:?}"
    );
}

#[test]
fn a_frame_that_grows_on_one_side_keeps_its_liquid_where_it_was_and_its_wall_pulls() {
    // Ink poured at the left end, then the frame grows 4 radii to the right only: its middle
    // moves 2 radii right, so the ink stays at the left end, not drawn toward the new middle.
    let small = frame(8.0);
    let mut core = FluidCore::new();
    let mut i = input(&small);
    i.look.motion.slosh = 0.0;
    i.fresh = true;
    i.pour_x = -6.0;
    let mut o = FluidOutput::default();
    for _ in 0..60 {
        core.step(&i, &mut o);
        i.fresh = false;
    }
    let ink_x = |o: &FluidOutput| {
        let cols = (o.cells_x + 2) as usize;
        let rows = (o.cells_y + 2) as usize;
        let (mut sum, mut at) = (0f32, 0f32);
        for y in 1..rows - 1 {
            for x in 1..cols - 1 {
                // The poured ink is redder than the base liquid.
                let c = o.ink[y * cols + x] as u32;
                let a = (((c >> 16) & 0xFF) as f32 - 0x60 as f32).max(0.0);
                sum += a;
                at += a * ((x as f32 - 0.5) / o.cells_x as f32 * 2.0 - 1.0) * o.reach_x;
            }
        }
        at / sum.max(1e-6)
    };
    let before = ink_x(&o);
    let kinetic = o.kinetic;
    i.domain = Some(frame(10.0));
    i.shift_x = 2.0;
    core.step(&i, &mut o);
    let after = ink_x(&o);
    // In the new frame's own terms, the ink is 2 radii further left than it was.
    assert!((after - (before - 2.0)).abs() < 0.6, "{before} {after}");
    // The right wall moved out 4 radii and drew the liquid after it.
    assert!(o.kinetic > kinetic, "{} {kinetic}", o.kinetic);
}
