//! The box moving (spec/fluid/DOMAIN.md): real sloshing (`move_slosh`), the random swirls
//! (`move_swirls`) as an option, and one burst of them (`swirl_burst`).

use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use std::sync::Arc;

fn frame(hx: f32) -> Arc<Domain> {
    let p = [(-hx, -1.0), (hx, -1.0), (hx, 1.0), (-hx, 1.0)];
    Arc::new(Domain::polygon(&p, 0.05))
}

fn input(d: &Arc<Domain>, swirls: f32, slosh: f32) -> FluidInput {
    let mut i = FluidInput {
        domain: Some(d.clone()),
        r: 20.0,
        dt: 1.0 / 60.0,
        fresh: true,
        move_swirls: swirls,
        move_slosh: slosh,
        ..FluidInput::default()
    };
    i.look.ink = 0.9;
    i.look.compress = 1.0;
    i.look.see_through = 1.0;
    i.look.surface_from_liquid = 1.0;
    i.look.motion.slosh = 1.0;
    i.base_color = 0xFF3050A0u32 as i32;
    i
}

/// The liquid's mean depth (the height map's) over the left and the right third of the frame.
fn ends(o: &FluidOutput) -> (f32, f32) {
    let (w, h) = (o.cells_x as usize + 2, o.cells_y as usize + 2);
    let (mut l, mut ln, mut r, mut rn) = (0f32, 0, 0f32, 0);
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let b = (o.height[j * w + i] as u32 & 0xFF) as f32;
            if b == 0.0 {
                continue;
            }
            if i < w / 3 {
                l += b;
                ln += 1;
            } else if i > 2 * w / 3 {
                r += b;
                rn += 1;
            }
        }
    }
    (l / ln as f32, r / rn as f32)
}

fn step(core: &mut FluidCore, i: &mut FluidInput, o: &mut FluidOutput, ax: f32) {
    i.tick_n = if ax != 0.0 { 1 } else { 0 };
    i.tick_ax[0] = ax;
    i.tick_ay[0] = 0.0;
    core.step(i, o);
    i.fresh = false;
}

#[test]
fn sloshing_piles_the_liquid_against_the_back_wall_then_throws_it_forward() {
    let d = frame(8.0);
    let mut core = FluidCore::new();
    let mut i = input(&d, 0.0, 1.0);
    let mut o = FluidOutput::default();
    for _ in 0..30 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    let (l0, r0) = ends(&o);
    assert!((l0 - r0).abs() < 3.0, "{l0} {r0}");
    // The box speeds up to the right (80 radii a second squared, a fifth of a second): the liquid
    // lags, so it piles up on the left.
    for _ in 0..12 {
        step(&mut core, &mut i, &mut o, 80.0 * 20.0);
    }
    let (l1, r1) = ends(&o);
    assert!(l1 > r1 + 8.0, "{l1} {r1}");
    // It stops in a twentieth of a second: the liquid runs on, and piles up on the right.
    for _ in 0..3 {
        step(&mut core, &mut i, &mut o, -320.0 * 20.0);
    }
    let mut most = f32::MIN;
    for _ in 0..60 {
        step(&mut core, &mut i, &mut o, 0.0);
        let (l2, r2) = ends(&o);
        most = most.max(r2 - l2);
    }
    assert!(most > 4.0, "{most}");
    assert!(o.kinetic.is_finite() && o.kinetic > 0.0);
}

/// The flow's mean speed squared after a jolt.
fn jolted(swirls: f32, slosh: f32) -> f32 {
    let d = frame(8.0);
    let mut core = FluidCore::new();
    let mut i = input(&d, swirls, slosh);
    let mut o = FluidOutput::default();
    for _ in 0..10 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    for _ in 0..4 {
        step(&mut core, &mut i, &mut o, 200.0 * 20.0);
    }
    o.kinetic
}

#[test]
fn the_random_swirls_are_an_option_and_neither_way_leaves_it_still() {
    let off = jolted(0.0, 0.0);
    let swirls = jolted(1.0, 0.0);
    let slosh = jolted(0.0, 1.0);
    assert!(swirls > 10.0 * off.max(1e-3), "{off} {swirls}");
    assert!(slosh > 10.0 * off.max(1e-3), "{off} {slosh}");
    assert!(jolted(0.5, 0.0) < swirls, "{swirls}");
}

#[test]
fn a_burst_stirs_still_liquid_once() {
    let d = frame(8.0);
    let mut core = FluidCore::new();
    let mut i = input(&d, 0.0, 1.0);
    let mut o = FluidOutput::default();
    for _ in 0..30 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    let still = o.kinetic;
    i.swirl_burst = 1.0;
    step(&mut core, &mut i, &mut o, 0.0);
    i.swirl_burst = 0.0;
    for _ in 0..3 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    assert!(
        o.kinetic > 20.0 * still.max(1e-4) && o.kinetic.is_finite(),
        "{still} {}",
        o.kinetic
    );
}

#[test]
fn with_sloshing_a_wall_moving_in_piles_the_liquid_up_ahead_of_it() {
    let mut core = FluidCore::new();
    let d = frame(8.0);
    let mut i = input(&d, 0.0, 1.0);
    let mut o = FluidOutput::default();
    for _ in 0..30 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    // The right wall moves in 0.4 radii a frame (24 a second) for 8 frames; the left stays.
    for k in 1..=8 {
        let hx = 8.0 - 0.4 * k as f32;
        i.domain = Some(frame(hx));
        i.shift_x = -0.2;
        step(&mut core, &mut i, &mut o, 0.0);
        i.shift_x = 0.0;
    }
    let (l, r) = ends(&o);
    assert!(r > l + 5.0, "{l} {r}");
}

/// The flow's mean speed squared after the right wall moves in at 2 radii a second for a quarter
/// of a second, the shape changing `hz` times a second.
fn pushed(hz: f32) -> f32 {
    let mut core = FluidCore::new();
    let d = frame(8.0);
    let mut i = input(&d, 0.0, 1.0);
    i.dt = 1.0 / hz;
    let mut o = FluidOutput::default();
    for _ in 0..(hz as usize / 2) {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    let n = (hz / 4.0) as usize;
    for k in 1..=n {
        i.domain = Some(frame(8.0 - 2.0 * k as f32 / hz));
        i.shift_x = -1.0 / hz;
        step(&mut core, &mut i, &mut o, 0.0);
        i.shift_x = 0.0;
    }
    o.kinetic
}

#[test]
fn a_walls_push_doesnt_grow_with_how_often_the_shape_changes() {
    let (slow, fast) = (pushed(60.0), pushed(240.0));
    assert!(
        slow > 0.0 && fast < 1.5 * slow && fast > slow / 1.5,
        "{slow} {fast}"
    );
}

#[test]
fn a_violent_throw_rocks_the_liquid_without_flooding_the_flow_map() {
    let d = frame(8.0);
    let mut core = FluidCore::new();
    let mut i = input(&d, 0.0, 1.0);
    let mut o = FluidOutput::default();
    for _ in 0..10 {
        step(&mut core, &mut i, &mut o, 0.0);
    }
    for _ in 0..12 {
        step(&mut core, &mut i, &mut o, 20000.0 * 20.0);
    }
    let n = ((o.cells_x + 2) * (o.cells_y + 2)) as usize;
    let pinned = o.liquid[..n]
        .iter()
        .filter(|&&c| {
            let (r, g) = ((c as u32 >> 16) & 0xFF, (c as u32 >> 8) & 0xFF);
            r <= 1 || r >= 255 || g <= 1 || g >= 255
        })
        .count();
    assert!(pinned * 4 < n, "{pinned} of {n}");
    assert!(o.kinetic.is_finite() && o.kinetic > 0.0);
}
