//! What the processor feeds the graphics chip's liquid for a step ([`FluidCore::feed`]).

use engine::fluid::{Domain, FluidCore, FluidInput};

/// A box `hx` radii each way across and one down.
fn frame(hx: f32) -> std::sync::Arc<Domain> {
    let p = [(-hx, -1.0), (hx, -1.0), (hx, 1.0), (-hx, 1.0)];
    std::sync::Arc::new(Domain::polygon(&p, 0.05))
}

/// The push at the middle row of a feed, `x` radii from the shape's middle.
fn pushed_at(core: &mut FluidCore, i: &FluidInput, x: f32) -> f32 {
    let f = core.feed(i);
    let c = ((x + f.rx) / f.h + 0.5).round() as usize;
    f.push_u[f.rows / 2 * f.cols + c]
}

#[test]
fn a_wall_that_moves_in_pushes_the_chips_liquid_once() {
    // The review of 2026-12-22: a wall's push stayed in the processor's own flow, which the
    // graphics chip never takes, and was counted there as the liquid running for good.
    let mut core = FluidCore::new();
    let mut i = FluidInput {
        domain: Some(frame(8.0)),
        r: 20.0,
        dt: 1.0 / 60.0,
        move_slosh: 1.0,
        ..FluidInput::default()
    };
    for _ in 0..10 {
        core.feed(&i);
    }
    // The right wall comes in 0.2 radii each 60th of a second: 12 radii a second.
    i.domain = Some(frame(7.8));
    i.shift_x = -0.2;
    core.feed(&i);
    i.domain = Some(frame(7.6));
    let push = pushed_at(&mut core, &i, 7.3);
    assert!((-24.0..-6.0).contains(&push), "{push}");
    i.shift_x = 0.0;
    assert_eq!(pushed_at(&mut core, &i, 7.3), 0.0, "and once");
}

#[test]
fn sloshing_eases_off_as_the_chips_liquid_runs() {
    // The review of 2026-12-22: the most sloshing may have the liquid run (SLOSH_RUN) was held
    // against the processor's own flow, always none beside the graphics chip's.
    let push = |flow: f32| {
        let mut core = FluidCore::new();
        let mut i = FluidInput {
            domain: Some(frame(8.0)),
            r: 20.0,
            dt: 1.0 / 60.0,
            move_slosh: 1.0,
            ..FluidInput::default()
        };
        i.look.motion.slosh = 1.0;
        i.move_swirls = 0.0;
        core.feed(&i);
        i.tick_n = 1;
        i.tick_ax[0] = 80.0 * i.r;
        core.flows([flow, 0.0]);
        pushed_at(&mut core, &i, 0.0)
    };
    let still = push(0.0);
    let half = push(-0.5 * FluidCore::SLOSH_RUN);
    assert!(still < 0.0, "it lags the box: {still}");
    assert!((half / still - 0.5).abs() < 0.01, "{half} of {still}");
    assert_eq!(push(-FluidCore::SLOSH_RUN), 0.0);
    assert_eq!(push(FluidCore::SLOSH_RUN), still, "running with the box");
}
