//! The graphics chip's liquid read back as the processor's ([`FluidCore::read_chip`]).

use engine::fluid::{ChipBack, FluidCore, FluidInput, FluidLook, FluidOutput};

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

#[test]
fn a_moving_part_of_the_shape_drags_the_chips_liquid_along() {
    // Swipely 2026-12-15: on the processor the gel's moving parts (its tail, its wobble) drag the
    // liquid with them; the chip got no push from them, and the goo hardly swirled.
    let push = |moving: bool| {
        let mut core = FluidCore::new();
        let mut i = FluidInput {
            cx: 100.0,
            cy: 100.0,
            r: 30.0,
            cells: 24,
            dt: 1.0 / 60.0,
            ..FluidInput::default()
        };
        let mut total = 0f32;
        for k in 0..4 {
            // A tail from the middle out to the right, its end sweeping down as it goes.
            let end = if moving {
                100.0 + 8.0 * k as f32
            } else {
                100.0
            };
            i.parts[..6].copy_from_slice(&[100.0, 100.0, 14.0, 150.0, end, 12.0]);
            i.part_n = 1;
            let f = core.feed(&i);
            total = f.push_v.iter().map(|v| v.abs()).sum();
        }
        total
    };
    let (still, swept) = (push(false), push(true));
    assert!(still < 1e-6, "a still tail pushes nothing: {still}");
    assert!(swept > 1.0, "a sweeping tail drags the liquid: {swept}");
}
