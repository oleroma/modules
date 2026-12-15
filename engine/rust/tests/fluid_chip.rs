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
        let flow = vec![0f32; 4 * n];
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
