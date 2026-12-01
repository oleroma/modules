//! The open recipe sim (`blocks::sim`): recipes read from JSON, and each block does what it says.
//! Behaviour in words: `engine/spec/blocks/RECIPES.md`.

use engine::blocks::sim::{Block, Shape, Sim};

const SMOKE: &str = r#"{
  "dims": 2,
  "shape": {"kind": "box", "hx": 1.0, "hy": 1.5, "round": 0.2},
  "cells": 48,
  "fields": ["heat"],
  "blocks": [
    {"block": "buoyancy", "field": "heat", "lift": 6},
    {"block": "swirl", "strength": 3, "share": 0.5},
    {"block": "grip", "rate": 6},
    {"block": "squeeze", "sweeps": 30},
    {"block": "carry"},
    {"block": "squeeze", "sweeps": 30},
    {"block": "calm", "rate": 0.3},
    {"block": "carry_field", "field": "heat"},
    {"block": "spread", "field": "heat", "rate": 0.002},
    {"block": "fade", "field": "heat", "rate": 0.2}
  ]
}"#;

/// Where a field's amount sits, on average (radii from the middle), and how much there is.
fn centre(sim: &Sim, f: usize) -> (f32, f32, f32) {
    let g = &sim.grid;
    let (mut sx, mut sy, mut sum) = (0f32, 0f32, 0f32);
    for j in 1..=g.ny {
        for i in 1..=g.nx {
            let k = j * g.w + i;
            if g.solid[k] {
                continue;
            }
            let a = sim.fields[f].data[k];
            sx += a * g.at(i);
            sy += a * g.at_y(j);
            sum += a;
        }
    }
    (sx / sum, sy / sum, sum)
}

#[test]
fn reads_a_recipe() {
    let sim = Sim::from_json(SMOKE).unwrap();
    assert_eq!(sim.dims, 2);
    assert_eq!(
        sim.shape,
        Shape::Box {
            hx: 1.0,
            hy: 1.5,
            round: 0.2
        }
    );
    assert_eq!(sim.fields.len(), 1);
    assert_eq!(sim.blocks.len(), 10);
    assert_eq!(
        sim.blocks[0],
        Block::Buoyancy {
            field: 0,
            lift: 6.0,
            ambient: 0.0
        }
    );
    // The grid's edge is all wall, and the shape's corners are walls too.
    let g = &sim.grid;
    for i in 0..g.w {
        assert!(g.solid[i] && g.solid[(g.wy - 1) * g.w + i]);
    }
    assert!(g.solid[g.w + 1], "a rounded corner is a wall");
    assert!(!g.solid[(g.wy / 2) * g.w + g.w / 2], "the middle is open");
}

#[test]
fn refuses_what_it_cannot_run() {
    assert!(Sim::from_json("{").is_err());
    assert!(Sim::from_json(r#"{"dims": 3}"#).is_err());
    assert!(Sim::from_json(r#"{"blocks": [{"block": "teleport"}]}"#).is_err());
    assert!(Sim::from_json(r#"{"blocks": [{"block": "fade", "field": "heat"}]}"#).is_err());
}

#[test]
fn heat_rises_and_stays_put_in_the_shape() {
    let mut sim = Sim::from_json(SMOKE).unwrap();
    let heat = sim.field("heat").unwrap();
    sim.dab(heat, 0.0, 1.0, 0.25, 1.0);
    let (x0, y0, _) = centre(&sim, heat);
    for _ in 0..90 {
        sim.step(1.0 / 60.0);
    }
    let (x1, y1, _) = centre(&sim, heat);
    assert!(y1 < y0 - 0.2, "heat rose: {y0} -> {y1}");
    assert!(
        (x1 - x0).abs() < 0.2,
        "and mostly straight up: {x0} -> {x1}"
    );
    let g = &sim.grid;
    for k in 0..g.w * g.wy {
        assert!(sim.liquid.u[k].is_finite() && sim.liquid.v[k].is_finite());
        if g.solid[k] {
            assert_eq!(sim.liquid.u[k], 0.0, "no flow in walls");
        }
    }
}

#[test]
fn carry_and_spread_keep_the_amount_fade_takes_it() {
    let text = SMOKE.replace(
        r#"{"block": "fade", "field": "heat", "rate": 0.2}"#,
        r#"{"block": "calm", "rate": 0.3}"#,
    );
    let mut sim = Sim::from_json(&text).unwrap();
    sim.dab(0, 0.0, 0.0, 0.3, 1.0);
    sim.twirl(0.0, 0.0, 0.5, 2.0);
    let (_, _, a0) = centre(&sim, 0);
    for _ in 0..60 {
        sim.step(1.0 / 60.0);
    }
    let (_, _, a1) = centre(&sim, 0);
    // Carry samples (it isn't exactly conservative), but stirring never makes or loses much.
    assert!((a1 / a0 - 1.0).abs() < 0.1, "amount kept: {a0} -> {a1}");

    let mut fading = Sim::from_json(SMOKE).unwrap();
    fading.dab(0, 0.0, 0.0, 0.3, 1.0);
    let (_, _, b0) = centre(&fading, 0);
    for _ in 0..60 {
        fading.step(1.0 / 60.0);
    }
    let (_, _, b1) = centre(&fading, 0);
    let want = (-0.2f32).exp();
    assert!(
        (b1 / b0 - want).abs() < 0.08,
        "fade took 1 - e^-0.2: {}",
        b1 / b0
    );
}

#[test]
fn a_poke_moves_the_liquid_and_calm_stills_it() {
    let text = SMOKE.replace(r#""rate": 0.3"#, r#""rate": 1.0"#);
    let mut sim = Sim::from_json(&text).unwrap();
    sim.poke(0.0, 0.0, 0.3, 1.0, 0.0);
    sim.step(1.0 / 60.0);
    let moving = sim.top_speed();
    assert!(moving > 0.0);
    for _ in 0..600 {
        sim.step(1.0 / 60.0);
    }
    assert!(
        sim.top_speed() < moving * 0.2,
        "calmed: {moving} -> {}",
        sim.top_speed()
    );
}

#[test]
fn every_block_in_the_table_reads_with_its_defaults() {
    use engine::blocks::sim::BLOCKS;
    for b in BLOCKS {
        let field = if b.takes_field {
            r#", "field": "heat""#
        } else {
            ""
        };
        let text = format!(
            r#"{{"fields": ["heat"], "blocks": [{{"block": "{}"{field}}}]}}"#,
            b.name
        );
        let sim = Sim::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", b.name));
        assert_eq!(sim.blocks.len(), 1);
        for st in b.settings {
            assert!(
                st.min <= st.default && st.default <= st.max,
                "{}.{}",
                b.name,
                st.name
            );
        }
    }
}

#[test]
fn settings_stay_in_their_range() {
    let sim = Sim::from_json(
        r#"{"blocks": [{"block": "calm", "rate": -5}, {"block": "squeeze", "sweeps": 9999}]}"#,
    )
    .unwrap();
    assert_eq!(sim.blocks[0], Block::Calm { rate: 0.0 });
    assert_eq!(
        sim.blocks[1],
        Block::Squeeze {
            sweeps: 200,
            give: 0.0
        }
    );
}

#[test]
fn the_table_is_the_spec() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/blocks/blocks.json");
    let want = engine::blocks::sim::blocks_json();
    if std::env::var("WRITE_SPEC").is_ok() {
        std::fs::write(&path, &want).unwrap();
    }
    let have =
        std::fs::read_to_string(&path).expect("spec/blocks/blocks.json (WRITE_SPEC=1 writes it)");
    assert_eq!(
        have.trim_end(),
        want.trim_end(),
        "the blocks table changed: update spec/blocks/blocks.json"
    );
}

#[test]
fn a_wire_moves_a_setting_by_a_reading() {
    use engine::blocks::sim::Reading;
    // Fast flow calms harder: speed (full at 2 radii/s) adds up to 50 % of calm's range (0..50 /s).
    let text = r#"{
      "blocks": [{"block": "carry"}, {"block": "calm", "rate": 0.5}],
      "wires": [{"reading": "speed", "block": 1, "setting": "rate", "amount": 50, "full": 2}]
    }"#;
    let mut sim = Sim::from_json(text).unwrap();
    assert_eq!(sim.wires.len(), 1);
    assert_eq!(sim.wires[0].reading, Reading::Speed);
    // Still: the wire reads 0 and calm stays as the recipe set it.
    sim.step(1.0 / 60.0);
    assert_eq!(sim.blocks[1], Block::Calm { rate: 0.5 });
    // Moving: calm rises with the speed, never past its range, and the recipe's own value stays.
    sim.poke(0.0, 0.0, 0.3, 20.0, 0.0);
    sim.step(1.0 / 60.0);
    sim.step(1.0 / 60.0);
    let speed = sim.read(Reading::Speed);
    let Block::Calm { rate } = sim.blocks[1] else {
        panic!()
    };
    assert!(speed > 0.0 && rate > 0.5, "speed {speed}, rate {rate}");
    assert!(rate <= 50.0, "kept in calm's range: {rate}");
    assert_eq!(sim.base[1], Block::Calm { rate: 0.5 });
}

#[test]
fn a_wire_reads_its_range() {
    use engine::bank::Drive;
    let d = Drive {
        d: 0,
        amt: 100,
        from: 20,
        to: 60,
    };
    assert_eq!(d.range(0.1), 0.0);
    assert!((d.range(0.4) - 0.5).abs() < 1e-6);
    assert_eq!(d.range(0.9), 1.0);
}

#[test]
fn a_wire_must_point_at_something_real() {
    let bad = [
        r#"{"blocks": [{"block": "calm"}], "wires": [{"reading": "speed", "block": 3, "setting": "rate"}]}"#,
        r#"{"blocks": [{"block": "calm"}], "wires": [{"reading": "speed", "block": 0, "setting": "lift"}]}"#,
        r#"{"blocks": [{"block": "calm"}], "wires": [{"reading": "loudness", "block": 0, "setting": "rate"}]}"#,
        r#"{"blocks": [{"block": "calm"}], "wires": [{"reading": "top:heat", "block": 0, "setting": "rate"}]}"#,
    ];
    for b in bad {
        assert!(Sim::from_json(b).is_err(), "{b}");
    }
}
