//! The graphics chip's liquid read back as the processor's ([`FluidCore::read_chip`]).

use engine::fluid::{ChipBack, Domain, FluidCore, FluidInput, FluidLook, FluidOutput};

#[test]
fn sparkles_ride_the_chips_flow_without_its_squeeze() {
    // Swipely 2026-12-15: on the chip's flow the sparkles gathered in strings and a ring round
    // the dot's edge, carried by where the layer heaps and thins, not by how it runs. A flow that
    // only spreads out (all squeeze, no running) leaves them spread as they were.
    let mut core = FluidCore::new();
    let i = FluidInput {
        cx: 100.0,
        cy: 100.0,
        r: 30.0,
        cells: 24,
        dt: 1.0 / 60.0,
        sparkles: 1.0,
        look: FluidLook {
            brightness: 1.0,
            ..FluidLook::default()
        },
        ..FluidInput::default()
    };
    let mut o = FluidOutput::default();
    let mean_r = |core: &FluidCore| {
        let n = core.sparkle_count();
        let (mut sum, mut k) = (0.0, 0);
        for s in 0..n {
            let (x, y) = (core.sparkle_x(s), core.sparkle_y(s));
            if x.is_finite() {
                sum += (x * x + y * y).sqrt();
                k += 1;
            }
        }
        sum / k.max(1) as f32
    };
    let mut first = None;
    for _ in 0..90 {
        let (cols, rows, h, rx, ry) = {
            let f = core.feed(&i);
            (f.cols, f.rows, f.h, f.rx, f.ry)
        };
        // Outward from the middle, a radius a second at the dot's edge.
        let mut flow = vec![0f32; 4 * cols * rows];
        for j in 0..rows {
            for c in 0..cols {
                let x = (c as f32 - 0.5) * h - rx;
                let y = (j as f32 - 0.5) * h - ry;
                let k = 4 * (j * cols + c);
                flow[k..k + 3].copy_from_slice(&[1.0, x, y]);
            }
        }
        let maps = vec![128u8; 4 * cols * rows];
        let back = ChipBack {
            cols,
            rows,
            flow: &flow,
            liquid: &maps,
            ink: &maps,
            height: &maps,
        };
        core.read_chip(&i, &back, &mut o);
        first.get_or_insert(mean_r(&core));
    }
    let (was, now) = (first.unwrap(), mean_r(&core));
    assert!(core.sparkle_count() > 20);
    assert!(
        (now - was).abs() < 0.1,
        "spread as they were: mean distance from the middle {was} radii, then {now}"
    );
}

#[test]
fn outside_the_liquid_the_ink_map_shows_the_nearest_liquids_dye() {
    // Swipely 2026-12-15: the chip leaves its ink map empty outside the liquid, the processor
    // fills it with the nearest liquid's dye. Swipely's look reads the dye between cells, so the
    // empty cells paled the goo's rim.
    let mut core = FluidCore::new();
    let i = FluidInput {
        cx: 100.0,
        cy: 100.0,
        r: 30.0,
        cells: 24,
        dt: 1.0 / 60.0,
        look: FluidLook {
            ink: 1.0,
            ..FluidLook::default()
        },
        ..FluidInput::default()
    };
    let mut o = FluidOutput::default();
    for _ in 0..3 {
        let (cols, rows, solid) = {
            let f = core.feed(&i);
            (f.cols, f.rows, f.solid.to_vec())
        };
        let n = cols * rows;
        // Water at rest (as deep as it settles) and still.
        let flow: Vec<f32> = (0..4 * n)
            .map(|k| if k % 4 == 0 { 1.0 } else { 0.0 })
            .collect();
        let maps = vec![128u8; 4 * n];
        // Inside the liquid one dye, premultiplied (colour 0x3366cc at 60 %); outside nothing.
        let mut ink = vec![0u8; 4 * n];
        for c in 0..n {
            if !solid[c] {
                ink[4 * c..4 * c + 4].copy_from_slice(&[31, 61, 122, 153]);
            }
        }
        let back = ChipBack {
            cols,
            rows,
            flow: &flow,
            liquid: &maps,
            ink: &ink,
            height: &maps,
        };
        o.ink.resize(n, 0);
        o.liquid.resize(n, 0);
        o.height.resize(n, 0);
        core.read_chip(&i, &back, &mut o);
        let walls = solid.iter().filter(|s| **s).count();
        assert!(walls > 0, "the dot's grid has room round it");
        for (c, (ink, wall)) in o.ink.iter().zip(&solid).enumerate() {
            let a = (*ink as u32) >> 24;
            assert!(a > 140, "cell {c} (wall {wall}) has dye {ink:08x}");
        }
    }
}

#[test]
fn the_dye_shows_darker_where_the_water_heaps_and_paler_where_it_thins() {
    // Swipely 2026-12-15: the processor carries the dye's amount, so its goo is darker where the
    // liquid heaps and paler where it thins, and its swirls show; the chip's dye share alone left
    // the goo one even colour.
    let mut core = FluidCore::new();
    let i = FluidInput {
        cx: 100.0,
        cy: 100.0,
        r: 30.0,
        cells: 24,
        dt: 1.0 / 60.0,
        look: FluidLook {
            ink: 1.0,
            ..FluidLook::default()
        },
        ..FluidInput::default()
    };
    let mut o = FluidOutput::default();
    let (cols, rows) = {
        let f = core.feed(&i);
        (f.cols, f.rows)
    };
    let n = cols * rows;
    // Deep on the left half, thin on the right; one dye everywhere.
    let mut flow = vec![0f32; 4 * n];
    for j in 0..rows {
        for c in 0..cols {
            flow[4 * (j * cols + c)] = if c < cols / 2 { 1.6 } else { 0.4 };
        }
    }
    let maps = vec![128u8; 4 * n];
    let mut ink = vec![0u8; 4 * n];
    for c in 0..n {
        ink[4 * c..4 * c + 4].copy_from_slice(&[61, 31, 61, 122]);
    }
    let back = ChipBack {
        cols,
        rows,
        flow: &flow,
        liquid: &maps,
        ink: &ink,
        height: &maps,
    };
    o.ink.resize(n, 0);
    o.liquid.resize(n, 0);
    o.height.resize(n, 0);
    core.read_chip(&i, &back, &mut o);
    let mid = rows / 2 * cols;
    let alpha = |c: usize| (o.ink[mid + c] as u32) >> 24;
    let (deep, thin) = (alpha(cols / 2 - 3), alpha(cols / 2 + 3));
    assert!(
        deep > 122 + 10 && thin < 122 - 10,
        "deep {deep}, thin {thin}, at rest 122"
    );
    let rgb = |c: usize| o.ink[mid + c] as u32 & 0xFF_FFFF;
    assert_eq!(rgb(cols / 2 - 3), rgb(cols / 2 + 3), "its colour the same");
}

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
