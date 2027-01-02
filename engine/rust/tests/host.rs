//! The host part: the liquid in a shape on a fixed clock, and what the look's shader takes.

use engine::host::settings::{self, S, SETTINGS};
use engine::host::{Host, Shape, Shown};

fn pill() -> Shape {
    Shape {
        cx: 400.0,
        cy: 300.0,
        hx: 340.0,
        hy: 28.0,
        rc: 28.0,
    }
}

#[test]
fn settings_are_set_by_name() {
    let mut h = Host::default();
    assert!(h.set("nu", 12.0));
    assert_eq!(h.get(S::NU), 12.0);
    assert!(!h.set("no such setting", 1.0));
    assert_eq!(h.vals.len(), SETTINGS.len());
}

#[test]
fn performance_holds_the_cell_and_feature_sizes() {
    let names = |group: &str| -> Vec<&str> {
        SETTINGS
            .iter()
            .filter(|s| s.group == group)
            .map(|s| s.label)
            .collect()
    };
    // Olex 2026-12-24: both on the Performance tab, and Detail is called what it is:
    // Cell size, each level's own.
    assert!(names("Grid").is_empty());
    assert_eq!(
        names("Performance")[..2],
        ["Power", "Bigger cells when slow"]
    );
    assert!(names("Performance").contains(&"Balanced: cell size"));
}

#[test]
fn every_liquid_has_the_same_settings_and_the_old_ones_are_gone() {
    let names = |group: &str| -> Vec<&str> {
        SETTINGS
            .iter()
            // (What a setting follows in the music stands by it: no liquid shows that.)
            .filter(|s| s.group == group && engine::host::settings::liquid_uses(s.name))
            .map(|s| s.label)
            .collect()
    };
    // Olex 2026-12-14: buckets of liquids, each dyed 0 (clear water) to 100 (full ink), each with
    // its own properties, its Random colours tick too, up to eight.
    let bucket = names("Bucket 1");
    assert!(bucket.contains(&"Random colours"));
    for k in 2..=8 {
        assert_eq!(names(&format!("Bucket {k}")), bucket);
    }
    // Olex 2026-12-14: "base liquid should not be different from any other buckets liquid", "it
    // should be just very nice effect of dyed liquid mixing": every liquid only looks different
    // (no weight or thickness of its own); the base isn't poured from a bucket.
    let mut base = bucket;
    base.retain(|l| *l != "Random colours");
    assert_eq!(names("Base liquid"), base);
    // Olex 2026-12-14: "lets take them out and focus on mixing just liquids": no oily liquids,
    // reagents or reaction.
    assert!(names("Reaction").is_empty());
    // The processor's old settings are gone, by name and by label.
    for old in [
        "cell",
        "most_cells",
        "ripple",
        "density",
        "viscosity",
        "temperature",
        "eddies",
        "slip",
        "compress",
        "rate",
    ] {
        assert!(SETTINGS.iter().all(|s| s.name != old), "{old}");
        assert!(!Host::default().set(old, 1.0), "{old}");
    }
    // Every setting shows wherever the liquid runs: none says where it does anything.
    assert!(!engine::host::settings::json().contains("\"on\""));
    let vals: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
    for (i, s) in SETTINGS.iter().enumerate() {
        // (A liquid hears no music.)
        let follows = s.name.ends_with("_follows") || s.name.ends_with("_by");
        if matches!(s.group, "Performance" | "Liquid") && !follows {
            assert!(engine::host::settings::shown(i, &vals), "{}", s.name);
        }
    }
}

#[test]
fn one_model_every_setting_works_for_a_liquid_and_a_gas_alike() {
    // Olex 2026-12-18: "nothing that controls simulation should be app specific", every effect
    // in the engine, each app uses it or not. A liquid takes Rise, Grip, Spin and Wave speed as a
    // gas does; only what needs a solid inside it (Cling), a colour apart from the fluid
    // (Colour mixing) or a time of its own (Flow speed), jets, what follows the music, the light behind that solid and the freeze while it is paused are a gas's alone, and a liquid's page leaves those out.
    let vals: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
    for (i, s) in SETTINGS.iter().enumerate() {
        let gas_only = [
            "cling",
            "colour_mix",
            "cover_colour",
            "cover_deeper",
            "flow_speed",
            "pause_glow",
        ]
        .contains(&s.name)
            || s.name.starts_with("jet_")
            || s.name.starts_with("note_")
            || s.name.starts_with("device_")
            || ["lows_to", "highs_from", "quietest"].contains(&s.name)
            || s.name.ends_with("_follows")
            || s.name.ends_with("_by")
            || s.name.starts_with("rim_")
            || s.name.starts_with("gas_")
            || s.name.starts_with("freeze");
        assert_eq!(
            !engine::host::settings::liquid_uses(s.name),
            gas_only,
            "{}",
            s.name
        );
        if gas_only {
            assert!(!engine::host::settings::shown(i, &vals), "{}", s.name);
        }
    }
    for name in ["wave", "rise", "rise_x", "rise_y", "grip", "spin", "flow"] {
        assert!(engine::host::settings::liquid_uses(name), "{name}");
    }
    // The liquid's layer takes them, as a gas's effects do.
    let mut h = Host::default();
    for (n, v) in [
        ("rise", 40.0),
        ("rise_x", 1.0),
        ("grip", 3.0),
        ("spin", 90.0),
        ("wave", 50.0),
    ] {
        assert!(h.set(n, v), "{n}");
    }
    let l = h.layer();
    assert_eq!(
        (l.rise, l.rise_way, l.grip, l.spin, l.wave),
        (40.0, [1.0, 0.0], 3.0, 90.0, 50.0)
    );
    // At the slider's last stop incompressible, and at what was saved when it ran to 5000.
    for v in [500.0, 5000.0] {
        h.set("wave", v);
        assert_eq!(h.layer().wave(), 0.0, "{v}");
    }
    // Not compressible: the same at any Wave speed, and Wave speed isn't shown.
    let wave = S::WAVE as usize;
    h.set("wave", 50.0);
    assert!(engine::host::settings::shown(wave, &h.vals));
    h.set("compressible", 0.0);
    assert_eq!(h.layer().wave(), 0.0);
    assert!(!engine::host::settings::shown(wave, &h.vals));
    h.set("compressible", 1.0);
    assert_eq!(h.layer().wave(), 50.0);
    let json = engine::host::settings::json();
    assert_eq!(json.matches("\"last\":\"Incompressible\"").count(), 1);
}

/// One step's input as the engine takes it, the liquid on the processor or the graphics chip.
fn fed(chip: bool, set: &[(&str, f32)], b: &Shape) -> engine::fluid::FluidInput {
    let mut h = Host::default();
    h.gpu = chip;
    for (name, v) in set {
        assert!(h.set(name, *v), "{name}");
    }
    let len = if chip { 1.0 / 60.0 } else { h.step_len() };
    h.step(len, b, None);
    if chip {
        h.take_fed().pop().unwrap()
    } else {
        h.input().clone()
    }
}

#[test]
fn the_processor_and_the_graphics_chip_read_the_same_settings() {
    let b = pill();
    let sets: [&[(&str, f32)]; 5] = [
        &[],
        &[("nu", 0.12), ("flow", 1.0)],
        &[("wave", 29.71), ("depth", 3.0)],
        &[("detail", 0.9)],
        &[("finger_width", 15.4), ("pour_width", 4.0)],
    ];
    for set in sets {
        let mut hosts = [Host::default(), Host::default()];
        hosts[1].gpu = true;
        for h in &mut hosts {
            for (name, v) in set {
                assert!(h.set(name, *v));
            }
        }
        // The same layer, ripple and grid asked for.
        assert_eq!(hosts[0].layer(), hosts[1].layer(), "{set:?}");
        assert_eq!(hosts[0].ripple(&b), hosts[1].ripple(&b), "{set:?}");
        assert_eq!(hosts[0].dot_cells(&b), hosts[1].dot_cells(&b), "{set:?}");
        assert_eq!(hosts[0].cell(&b), hosts[1].cell(&b), "{set:?}");
        // And the same look rules (Calm, the keeper, the finger's grip) and ripple go in.
        let (cpu, chip) = (fed(false, set, &b), fed(true, set, &b));
        assert_eq!(cpu.r, chip.r, "{set:?}");
        assert_eq!(cpu.cells, chip.cells, "{set:?}");
        assert_eq!(cpu.look.motion, chip.look.motion, "{set:?}");
    }
}

#[test]
fn cell_size_alone_sets_the_grid_and_each_width_is_so_many_cells() {
    // Olex 2026-12-24: the "engine should not change one parameter silently depending on other".
    // And Feature size, which set several effects at once: "then those settings must be separate".
    let b = square(130.0);
    let made = fed(true, &[], &b);
    let widths = |i: &engine::fluid::FluidInput| {
        [i.finger_width, i.pour_width, i.swirl_width].map(|w| w * i.r)
    };
    for cell in [0.8, 1.82, 3.0] {
        for (k, name) in ["finger_width", "pour_width", "snap_swirl"]
            .iter()
            .enumerate()
        {
            for cells in [3.0, 40.0] {
                let i = fed(true, &[("detail", cell), (name, cells)], &b);
                assert_eq!((i.r, i.cell), (made.r, cell / made.r), "{name}");
                let mut want = [7.7, 7.7, 3.85];
                want[k] = cells;
                for (got, want) in widths(&i).iter().zip(want) {
                    assert!((got - want * cell).abs() < 1e-3, "{name} {cells} of {cell}");
                }
                // Nothing but the width: how hard it pushes, the look, the layer.
                assert_eq!(i.look.motion, made.look.motion, "{name}");
                assert_eq!(i.look.size, made.look.size, "{name}");
                assert_eq!(i.push_unit, made.push_unit, "{name}");
            }
        }
    }
    // As made, 14 px, 14 px and 7 px.
    for (got, want) in widths(&made).iter().zip([14.0, 14.0, 7.0]) {
        assert!((got - want).abs() < 0.02, "{got} {want}");
    }
}

#[test]
fn a_small_shapes_unit_is_half_of_it() {
    let small = Shape {
        hy: 10.0,
        ..square(130.0)
    };
    let h = Host::default();
    assert_eq!((h.ripple(&small), h.cell(&small)), (10.0, 1.82));
}

#[test]
fn the_processor_takes_its_numbers_from_the_six_settings() {
    use engine::material::MM_PER_DIP;
    let b = pill();
    let at = fed(false, &[], &b);
    // A ripple is 14 px, Cell size the cell: 7.7 of 1.82 px, 40 across a dot.
    assert!((at.r - 14.0).abs() < 0.02);
    assert_eq!(at.cells, 40);
    let mm = at.r * MM_PER_DIP;
    // The glass's drag is 3 ν / d², a second; the viscosity in ripples² a second; the shear
    // at the glass 3 / depth, a ripple⁻¹.
    assert!((at.look.drag - 3.0 * 0.012 / (1.5 * 1.5)).abs() < 1e-6);
    assert!((at.look.viscosity - 0.012 / (mm * mm)).abs() < 1e-6);
    assert!((at.look.shear - 3.0 * mm / 1.5).abs() < 1e-5);
    assert_eq!(at.look.flow_index, 2.0);
    // Its waves: a share of Wave speed's, 6.64 mm a second (a 1.5 mm layer's at 0.003 g; the
    // processor's squeeze holds it up too).
    let wave = 6.64 / mm;
    assert!(
        (at.look.wave - 0.68 * wave).abs() < 1e-3,
        "{}",
        at.look.wave
    );
    assert_eq!(at.look.compress, 1.0);
    // Twice the Wave speed: twice as fast; the depth and a finger's width leave them be.
    for (set, times) in [
        (("wave", 13.28), 2.0),
        (("depth", 15.0), 1.0),
        (("finger_width", 15.4), 1.0),
    ] {
        let more = fed(false, &[set], &b);
        let was = at.look.wave * times;
        assert!((more.look.wave - was).abs() < 1e-3 * was, "{set:?}");
    }
    // Ten times the viscosity: ten times the drag and the evening out.
    let thick = fed(false, &[("nu", 0.12)], &b);
    assert!((thick.look.drag - 10.0 * at.look.drag).abs() < 1e-6);
    assert!((thick.look.viscosity - 10.0 * at.look.viscosity).abs() < 1e-6);
    // Half the Cell size: finer cells, the same ripple.
    let fine = fed(false, &[("detail", 0.91)], &b);
    assert!((fine.r - at.r).abs() < 1e-3);
    assert_eq!(fine.cells, 80);
}

#[test]
fn it_steps_on_its_clock_and_gives_maps_and_uniforms() {
    let mut h = Host::default();
    let b = pill();
    let step = h.step_len();
    assert!(!h.advance(0.5 * step, &b));
    assert!(h.advance(0.5 * step, &b));
    for _ in 0..30 {
        h.advance(1.0 / 60.0, &b);
    }
    assert!(h.steps >= 60);
    let o = h.out();
    assert!(o.cells_x > 0 && o.cells_y > 0);
    let m = &h.maps[0];
    assert_eq!((m.w, m.h), (o.cells_x as u32 + 2, o.cells_y as u32 + 2));
    assert_eq!(m.rgba.len(), (m.w * m.h * 4) as usize);
    let names = engine::look::wgsl_uniforms();
    let mut u = Vec::new();
    let at = Shown {
        x: 400.0,
        y: 300.0,
        pointer: None,
    };
    h.uniforms(&names, &b, &at, &mut u);
    assert_eq!(u.len(), 4 * names.len() + 4 * 8);
    assert!(u.iter().all(|x| x.is_finite()));
}

#[test]
fn on_the_graphics_chip_it_steps_once_a_frame_and_a_long_frame_in_parts() {
    let mut host = Host::default();
    host.gpu = true;
    // A frame of a 60 or 120 a second screen: one step as long as the frame.
    for frame in [1.0 / 60.0, 1.0 / 120.0] {
        assert_eq!(host.due(frame), 1);
        assert!((host.step_len() - frame).abs() < 1e-6);
    }
    // A slow screen's frame: equal parts of at most 1/50 s (one long step ran away).
    assert_eq!(host.due(1.0 / 30.0), 2);
    assert!((host.step_len() - 1.0 / 60.0).abs() < 1e-6);
    assert_eq!(host.due(1.0 / 20.0), 3);
    assert!((host.step_len() - 1.0 / 60.0).abs() < 1e-6);
    // A stall counts as 1/20 s.
    assert_eq!(host.due(2.0), 3);
    assert!((host.step_len() - 1.0 / 60.0).abs() < 1e-6);
}

#[test]
fn a_switch_moves_the_liquid_and_counts_at_once() {
    let mut h = Host::default();
    let b = pill();
    h.advance(0.1, &b);
    h.switched(true);
    h.switched(false);
    assert_eq!(h.switches(), 2);
    let k0 = h.out().kinetic;
    for _ in 0..10 {
        h.advance(1.0 / 60.0, &b);
    }
    assert!(h.out().kinetic > k0);
}

#[test]
fn each_app_has_a_profile_saved_as_goo_lab_writes_it() {
    use engine::host::profile;
    for app in profile::APPS {
        let vals = profile::values(app).expect(app);
        assert_eq!(vals.len(), SETTINGS.len());
        let text = std::fs::read_to_string(format!(
            "{}/src/host/profiles/{app}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
        // A Windows checkout may turn line ends into CRLF.
        .replace("\r\n", "\n");
        assert_eq!(profile::write(app, &vals), text, "{app}");
    }
}

#[test]
fn oryx_reads_its_own_settings_from_its_profile() {
    use engine::host::profile;
    let vals = profile::values("oryx-win").unwrap();
    // Oryx's liquid as it is today: its Viscosity step and Compressibility read from
    // Viscosity and Gravity, what is no setting any more stays as Oryx has it.
    for (key, v) in [
        ("gooDensity", 137.0),
        ("gooViscosity", -35.0),
        ("gooFlowIndex", 200.0),
        ("gooCompress", 100.0),
        ("gooTemperature", 100.0),
        ("gooSlip", 100.0),
        ("gooLiquidEddies", 200.0),
        ("gooRate", 120.0),
    ] {
        assert_eq!(profile::app_value("oryx-win", key, &vals), Some(v), "{key}");
    }
    // Its liquid is the list's defaults.
    for name in [
        "finger_width",
        "pour_width",
        "snap_swirl",
        "detail",
        "nu",
        "flow",
        "depth",
        "wave",
    ] {
        let i = SETTINGS.iter().position(|s| s.name == name).unwrap();
        assert_eq!(vals[i], SETTINGS[i].default, "{name}");
    }
    assert_eq!(
        profile::app_value("oryx-win", "gooShallowSoftness", &vals),
        Some(30.0)
    );
    assert_eq!(
        profile::app_value("oryx-win", "gooLiquidCells", &vals),
        None
    );
    assert_eq!(profile::app_value("oryx-win", "gooOvershoot", &vals), None);
    let (i, v) = profile::from_app("oryx-win", "gooShallowSoftness", 30.0).unwrap();
    assert_eq!((SETTINGS[i].name, v), ("shallow_soft", 0.3));
    assert_eq!(profile::from_app("oryx-win", "gooDensity", 137.0), None);
}

#[test]
fn an_apps_viscosity_step_and_compressibility_read_to_the_new_settings_and_back() {
    use engine::host::profile;
    let at = |name: &str| SETTINGS.iter().position(|s| s.name == name).unwrap();
    for (app, step_key, compress_key) in [
        ("oryx-win", "gooViscosity", "gooCompress"),
        ("swipely", "goo_viscosity_step", "goo_compress_pct"),
    ] {
        let mut vals: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        // A thicker step is a thicker liquid, and reads back as the same step (from the
        // thinnest a layer's drag still tells apart).
        let mut last = 0.0;
        for step in [-35, -20, 0, 20, 37, 60, 100] {
            let (i, nu) = profile::from_app(app, step_key, step as f32).unwrap();
            assert_eq!(i, at("nu"));
            assert!(nu > last, "{app} {step}: {nu}");
            last = nu;
            vals[i] = nu;
            let back = profile::app_value(app, step_key, &vals);
            assert_eq!(back, Some(step as f32), "{app}");
        }
        // Compressibility 1 is the default Wave speed; less is faster waves (as twice and three
        // times the old Gravity).
        for (pct, wave) in [
            (100.0, 6.64),
            (50.0, 6.64 * 2f32.sqrt()),
            (0.0, 6.64 * 3f32.sqrt()),
        ] {
            let (i, g) = profile::from_app(app, compress_key, pct).unwrap();
            assert_eq!(i, at("wave"));
            assert!((g - wave).abs() < 1e-4, "{app} {pct}: {g}");
            vals[i] = g;
            assert_eq!(profile::app_value(app, compress_key, &vals), Some(pct));
        }
    }
    // Oryx's own step is the default viscosity.
    let (_, nu) = profile::from_app("oryx-win", "gooViscosity", -35.0).unwrap();
    assert_eq!(nu, 0.012);
}

#[test]
fn a_profile_from_an_older_engine_still_reads() {
    // Its old liquid settings are passed over; the new ones take the list's defaults.
    use engine::host::profile;
    let old = r#"{"app": "oryx-win", "settings": {"cell": 1.82, "most_cells": 16000,
        "ripple": 7.7, "density": 1.37, "viscosity": -35, "temperature": 100, "eddies": 2,
        "slip": 1, "compress": 1, "rate": 120, "flow": 1.5, "sparkles": 0.5}}"#;
    let vals = profile::read(old).unwrap();
    let v = |name: &str| vals[SETTINGS.iter().position(|s| s.name == name).unwrap()];
    assert_eq!((v("flow"), v("sparkles")), (1.5, 0.5));
    assert_eq!((v("nu"), v("wave"), v("finger_width")), (0.012, 6.64, 7.7));
}

#[test]
fn a_saved_feature_size_is_the_widths_it_set() {
    // Until engine 0.54 one setting, px ("feature") before 0.53 and then cells ("feature_cells").
    use engine::host::profile;
    use engine::host::settings::FeatureSize;
    let widths = |set: &str| {
        let vals = profile::read(&format!("{{\"settings\": {{{set}}}}}")).unwrap();
        [S::FINGER_WIDTH, S::POUR_WIDTH, S::SNAP_SWIRL].map(|s| vals[s as usize])
    };
    assert_eq!(widths(r#""feature": 14"#), [7.7, 7.7, 3.85]);
    assert_eq!(
        widths(r#""feature": 14, "detail": 0.91"#),
        [15.4, 15.4, 3.85]
    );
    assert_eq!(
        widths(r#""feature": 4"#),
        [3.0, 3.0, 3.85],
        "3 cells at least"
    );
    assert_eq!(
        widths(r#""feature": 4, "feature_cells": 9"#),
        [9.0, 9.0, 3.85]
    );
    let own = r#""feature_cells": 9, "pour_width": 20"#;
    assert_eq!(widths(own), [9.0, 20.0, 3.85], "one saved since stands");
    // In a shape the sparkles were so many times their Size too; a dot's never were.
    let sparkles = |shape: bool| {
        let mut vals: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        FeatureSize::Cells(15.4).carry(|_| None, 1.82, shape, &mut vals);
        vals[S::SPARKLE_SIZE as usize]
    };
    assert_eq!((sparkles(false), sparkles(true)), (1.21, 2.42));
}

#[test]
fn swipelys_profile_is_swipelys_defaults_today() {
    // Prefs.kt's old defaults (FanLook, Lamp) for its look; its liquid moves as the graphics
    // chip's does well on its dot (2026-12-16: Swipely takes the engine's settings whole, this
    // profile its defaults): Oryx's viscosity and flow (step -42, index 200), Compressibility 0.
    use engine::host::profile;
    let vals = profile::values("swipely").unwrap();
    assert_eq!(
        profile::app_json("swipely", &vals),
        concat!(
            "{\"goo_density_pct\":100,\"goo_viscosity_step\":-42,\"goo_flow_index\":200,",
            "\"goo_temperature_c\":20,\"goo_eddies_pct\":100,\"goo_slosh_pct\":0,",
            "\"goo_compress_pct\":0,\"goo_gel_pct\":0,\"goo_cloudiness_pct\":0,",
            "\"goo_clear_where_thin_pct\":0,\"goo_flow_clear_pct\":0,\"goo_reflect_pct\":10,",
            "\"goo_surface_pct\":50,\"goo_surface_size_pct\":100,\"goo_skin_tight_pct\":0,",
            "\"goo_skin_glow_pct\":0,\"skin_glow_thickness_pm\":80,\"skin_clarity_pct\":70,",
            "\"selector_inner_bloom_pct\":0,\"goo_liquid_glow_pct\":0,\"goo_sparkle_pct\":0,",
            "\"goo_sparkle_size_pct\":100,\"goo_sparkle_twinkle_pct\":60,\"goo_ink_pour_pct\":50,",
            "\"goo_slosh_direction_pct\":80,\"goo_ink_diffusion_pct\":30,\"lamp\":1,",
            "\"lamp_brightness_pct\":100,\"lamp_direction_deg\":323,\"lamp_height_deg\":41,",
            "\"lamp_ambient_pct\":100}"
        )
    );
}

#[test]
fn each_bucket_takes_random_colours_by_its_own_tick() {
    // Olex 2026-12-14: "each bucket then should have its own random colours tick".
    let mut h = Host::default();
    assert!(!h.random_colours(1) && !h.random_colours(2), "off as made");
    assert!(h.set("b2_random", 1.0));
    assert!(!h.random_colours(1), "bucket 1 keeps its own Hue");
    assert!(h.random_colours(2));
    let hue = S::B2_HUE as usize;
    assert!(
        !settings::shown(hue, &h.vals),
        "bucket 2's Hue does nothing while random"
    );
    assert!(settings::shown(S::B1_HUE as usize, &h.vals));
    assert!(h.remove_bucket(1));
    assert!(h.random_colours(1), "its tick moves down with it");
}

#[test]
fn a_bucket_taken_away_moves_those_after_it_down_and_one_added_is_as_made() {
    // Olex 2026-12-14: buckets can be added and taken away.
    let mut h = Host::default();
    assert_eq!(h.buckets(), 4);
    h.set("b3_hue", 12.0);
    h.set("b4_hue", 34.0);
    h.set("ink_bucket", 4.0);
    assert!(h.remove_bucket(2));
    assert_eq!(h.buckets(), 3);
    assert_eq!(h.get(S::B2_HUE), 12.0, "bucket 3 moved down to 2");
    assert_eq!(h.get(S::B3_HUE), 34.0, "bucket 4 moved down to 3");
    assert_eq!(
        h.get(S::INK_BUCKET),
        3.0,
        "pouring keeps to the bucket it was"
    );
    assert_eq!(h.add_bucket(), Some(4));
    assert_eq!(h.get(S::B4_HUE), SETTINGS[S::B4_HUE as usize].default);
    for _ in 0..4 {
        h.add_bucket();
    }
    assert_eq!(h.buckets(), 8);
    assert_eq!(h.add_bucket(), None, "eight at most");
    while h.remove_bucket(1) {}
    assert_eq!(h.buckets(), 1, "one is always left");
}

#[test]
fn settings_saved_with_a_bucket_taken_away_turn_its_liquid_back_into_base_liquid() {
    // An app's settings page saves every setting at once (swipely, 2026-12-15): a bucket its
    // Remove took away must leave the water as Goo lab's Remove does, any other change not.
    let step = |h: &mut Host| {
        h.gpu = true;
        h.step(1.0 / 60.0, &pill(), None);
        h.take_fed().pop().unwrap().removed
    };
    let mut h = Host::default();
    let mut page = Host::default();
    page.vals = h.vals.clone();
    assert!(page.remove_bucket(2));
    h.set_vals(&page.vals);
    assert_eq!(h.buckets(), 3);
    assert_eq!(step(&mut h), [2], "bucket 2's liquid turns back into base");
    let mut other = h.vals.clone();
    other[S::NU as usize] = 3.0;
    other[S::BUCKETS as usize] = 2.0;
    h.set_vals(&other);
    assert_eq!(
        step(&mut h),
        [],
        "fewer buckets by Buckets alone isn't a Remove"
    );
    assert_eq!(h.get(S::NU), 3.0);
}

#[test]
fn the_settings_list_says_each_ones_default_and_whether_its_goo_labs_own() {
    let mut defaults: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
    defaults[S::NU as usize] = 7.5;
    let json = settings::json_with(&defaults);
    assert!(json.contains("\"name\":\"nu\",\"label\":\"Viscosity\",\"default\":7.5,"));
    assert!(json.contains("\"name\":\"zoom\"") && json.contains("\"lab\":true"));
    assert_eq!(settings::json().matches("\"lab\":").count(), SETTINGS.len());
}

/// An "o" 24 px round with a stroke 4 px wide, at (`cx`, `cy`) in a `w` × `h` cover.
fn ring_letter(w: u32, h: u32, (cx, cy): (f32, f32)) -> Vec<u8> {
    (0..w * h)
        .map(|k| {
            let (x, y) = ((k % w) as f32 + 0.5 - cx, (k / w) as f32 + 0.5 - cy);
            let d = (x.hypot(y) - 10.0).abs() - 2.0;
            ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect()
}

#[test]
fn the_texts_zone_follows_its_letters_at_every_pixel_and_closes_their_holes_when_grown() {
    // Olex 2026-12-16: "our mask can follow our letters precisely if we want", "grow it and then
    // shrink merged". The text map's alpha is the zone: with no margin and no Grow it is the
    // letter itself (the "o"'s hole open); grown and shrunk 10 px the hole (8 px round) is closed, the outside
    // where the letter ends; a margin reaches that far past it.
    let (w, h) = (80u32, 40u32);
    let cover = ring_letter(w, h, (40.0, 20.0));
    let zone_at = |set: &[(&str, f32)], x: usize, y: usize| {
        let mut host = Host::default();
        host.dpr = 1.0;
        for (k, v) in set {
            assert!(host.set(k, *v), "{k}");
        }
        host.set_text(w, h, &cover);
        host.maps[4].rgba[(y * w as usize + x) * 4 + 3]
    };
    let tight = [
        ("shallow_margin", 0.0),
        ("shallow_soft", 0.0),
        ("shallow_merge", 0.0),
    ];
    assert_eq!(zone_at(&tight, 40, 20), 0, "the hole is open");
    assert_eq!(zone_at(&tight, 50, 20), 255, "on the stroke");
    assert_eq!(zone_at(&tight, 54, 20), 0, "past the letter");
    let closed = [
        ("shallow_margin", 0.0),
        ("shallow_soft", 0.0),
        ("shallow_merge", 10.0),
    ];
    assert_eq!(zone_at(&closed, 40, 20), 255, "the hole closed");
    assert_eq!(
        zone_at(&closed, 54, 20),
        0,
        "still ends where the letter does"
    );
    let margin = [
        ("shallow_margin", 4.0),
        ("shallow_soft", 0.0),
        ("shallow_merge", 10.0),
    ];
    assert_eq!(zone_at(&margin, 54, 20), 255, "the margin reaches past it");
    assert_eq!(zone_at(&margin, 58, 20), 0, "and no further");
}

#[test]
fn a_change_to_grow_remakes_the_zone_without_new_text() {
    let (w, h) = (80u32, 40u32);
    let mut host = Host::default();
    host.dpr = 1.0;
    host.set("shallow_margin", 0.0);
    host.set("shallow_soft", 0.0);
    host.set("shallow_merge", 0.0);
    host.set_text(w, h, &ring_letter(w, h, (40.0, 20.0)));
    let hole = |host: &Host| host.maps[4].rgba[(20 * w as usize + 40) * 4 + 3];
    assert_eq!(hole(&host), 0);
    host.set("shallow_merge", 10.0);
    host.zone();
    assert_eq!(hole(&host), 255, "made again for the new Grow");
}

#[test]
fn edge_softness_eases_the_texts_dip_off_over_the_letters_radius_as_swipelys_icons() {
    // Olex 2026-12-17: "theres hard transition between shalow and deep, edge softness does not
    // work", "it must work like swipely". At Margin 1 px the soft edge had a third of a pixel to
    // ease over. As an icon's dip in Swipely (`sdf::eased`, Depth slope of its radius), the
    // text's eases off over Depth slope of the letters' radius (half their line's height),
    // whatever the margin.
    let (w, h) = (80u32, 40u32);
    let cover = ring_letter(w, h, (40.0, 20.0));
    let row = |soft: f32| -> Vec<u8> {
        let mut host = Host::default();
        host.dpr = 1.0;
        for (k, v) in [
            ("shallow_margin", 1.0),
            ("shallow_soft", soft),
            ("shallow_merge", 0.0),
        ] {
            assert!(host.set(k, v), "{k}");
        }
        host.set_text(w, h, &cover);
        (52..72)
            .map(|x| host.maps[4].rgba[(20 * w as usize + x) * 4 + 3])
            .collect()
    };
    let (hard, soft) = (row(0.0), row(1.0));
    eprintln!("hard {hard:?}\nsoft {soft:?}");
    let eased = |r: &[u8]| r.iter().filter(|&&z| z > 10 && z < 245).count();
    assert!(eased(&hard) <= 1, "with no softness a clean edge: {hard:?}");
    assert!(
        eased(&soft) >= 8,
        "Depth slope 1 eases over the letters' radius: {soft:?}"
    );
    assert!(
        soft.windows(2).all(|p| p[1] <= p[0]),
        "only easing off outward: {soft:?}"
    );
}

#[test]
fn a_part_and_the_text_round_it_make_one_zone_with_no_box_edges() {
    // Olex 2026-12-17 (Oryx build 287): "subtle lines" between the tab and the input, "they must
    // be one shape". A part's own margin and soft edge were taken inside a box round it, so the
    // zone stepped at that box's straight edges. Now each has its own distance and they melt
    // into one: nowhere along a row does the zone jump more than its soft edge's steepest slope.
    let (w, h) = (200u32, 60u32);
    // A line of text (a bar 120 × 12 px) and, right of it, a label part (a bar 40 × 10 px).
    let cover: Vec<u8> = (0..w * h)
        .map(|k| {
            let (x, y) = ((k % w) as f32 + 0.5, (k / w) as f32 + 0.5);
            let text = (10.0..130.0).contains(&x) && (24.0..36.0).contains(&y);
            let label = (145.0..185.0).contains(&x) && (25.0..35.0).contains(&y);
            if text || label {
                255
            } else {
                0
            }
        })
        .collect();
    let mut host = Host::default();
    host.dpr = 1.0;
    host.set("shallow_margin", 6.0);
    host.set("shallow_soft", 0.5);
    host.set("shallow_merge", 0.0);
    host.set_text(w, h, &cover);
    host.set_text_parts(&[engine::host::Part {
        x0: 139.0,
        y0: 15.0,
        x1: 191.0,
        y1: 45.0,
        circle: false,
    }]);
    let z = |x: u32, y: u32| f32::from(host.maps[4].rgba[((y * w + x) * 4 + 3) as usize]);
    // The steepest the soft edges slope: the label's (half its 10 px height, 0.5 of it).
    let steepest = 255.0 / (0.5 * engine::sdf::SOFT_R * 5.0) * 1.6 + 2.0;
    for y in 0..h {
        for x in 1..w {
            let jump = (z(x, y) - z(x - 1, y)).abs();
            assert!(jump <= steepest, "a step of {jump} at ({x}, {y})");
        }
    }
    for x in 0..w {
        for y in 1..h {
            let jump = (z(x, y) - z(x, y - 1)).abs();
            assert!(jump <= steepest, "a step of {jump} at ({x}, {y})");
        }
    }
}

/// The host keeps the frame rate up itself (`Host::set_power`, `Host::frame_time`): slow frames
/// step it down to the floor, and only there does the brake make the grid coarser, the liquid's
/// ripple kept. Both apps hand in only the system's power mode and their frames' times.
#[test]
fn the_host_paces_its_frames_and_brakes_its_grid_only_at_the_floor() {
    use engine::host::{Host, Mode, Shape};
    let shape = Shape {
        cx: 0.0,
        cy: 0.0,
        hx: 340.0,
        hy: 28.0,
        rc: 28.0,
    };
    let mut host = Host::default();
    host.set_power(Mode::Performance, 120);
    assert_eq!(
        host.fps(),
        120,
        "performance aims at 120 on a 120 Hz screen"
    );
    let cells = host.dot_cells(&shape);
    let ripple = host.ripple(&shape);
    let mut seen = vec![host.fps()];
    for _ in 0..4000 {
        // Every frame takes 60 ms: too slow for any rate.
        host.frame_time(60.0, 60.0);
        if *seen.last().unwrap() != host.fps() {
            seen.push(host.fps());
        }
        if host.braked() {
            break;
        }
    }
    assert!(seen.windows(2).all(|w| w[1] < w[0]), "only down: {seen:?}");
    assert_eq!(
        *seen.last().unwrap(),
        engine::governor::FLOOR_FPS,
        "down to the floor first: {seen:?}"
    );
    assert!(host.braked(), "then the brake");
    assert!(
        host.dot_cells(&shape) < cells,
        "a coarser grid: {} -> {}",
        cells,
        host.dot_cells(&shape)
    );
    assert_eq!(host.ripple(&shape), ripple, "the liquid itself unchanged");
}

#[test]
fn battery_saver_aims_at_30_and_a_held_pace_never_moves() {
    use engine::host::{Host, Mode};
    let mut host = Host::default();
    host.set_power(Mode::Battery, 120);
    assert_eq!(host.fps(), 30);
    host.hold_pace(true);
    for _ in 0..500 {
        host.frame_time(200.0, 200.0);
    }
    assert_eq!(host.fps(), 30, "held");
    assert!(!host.braked());
}

#[test]
fn the_gel_body_is_the_gel_body_group_with_an_apps_own_values_over_it() {
    // #25 Single entry point: Swipely's dot and Oryx's tab are one gel body, one Body group.
    use engine::physics::{GooPhysics, Settings};
    let mut h = Host::default();
    let s = h.gel_settings(&Settings::default());
    // As Olex has it in Swipely (Oryx's Tab knobs as they were).
    assert_eq!(
        (s.elasticity, s.softness, s.stiffness, s.damping, s.density),
        (Some(38), Some(32), Some(400), Some(151), Some(137))
    );
    assert_eq!(
        (
            s.throw_pct,
            s.carry_pct,
            s.build_pct,
            s.rim_pct,
            s.liquid_rim_pct,
            s.tension_pct
        ),
        (
            Some(100),
            Some(100),
            Some(400),
            Some(100),
            Some(40),
            Some(72)
        )
    );
    assert_eq!(s.skin_pct, Some(50), "Skin › Tightness");
    let p = h.physics(&Settings::default()).expect("it swings");
    assert_eq!(p, GooPhysics::of(&s).unwrap());
    // The same from the values alone, as the Android bridge makes it (no Host per call).
    assert_eq!(
        engine::host::gel::physics(&h.vals, &Settings::default()),
        Some(p)
    );
    // An item's own Elasticity stands over the group's; still at 0 with Softness 0.
    let over = Settings {
        elasticity: Some(0),
        softness: Some(0),
        ..Settings::default()
    };
    assert!(h.physics(&over).is_none());
    h.vals[S::GEL_STIFFNESS as usize] = 100.0;
    assert!(
        h.physics(&Settings::default()).unwrap().hz < p.hz,
        "less stiff rings slower"
    );
}

#[test]
fn the_performance_level_sets_the_frame_rate_the_detail_and_the_sparkles() {
    // Olex 2026-12-18: one Performance group in every app, its levels his to tune.
    use engine::host::perf::Level;
    use engine::host::{Host, Mode};
    let shape = Shape {
        cx: 0.0,
        cy: 0.0,
        hx: 120.0,
        hy: 60.0,
        rc: 30.0,
    };
    let mut host = Host::default();
    host.set_power(Mode::Normal, 120);
    assert_eq!(host.level(), Level::Balanced);
    assert_eq!(host.fps(), 120, "up to the screen's rate");
    let fine = host.cell(&shape);
    host.set_power(Mode::Battery, 120);
    assert_eq!((host.level(), host.fps()), (Level::Saver, 30));
    assert!(
        host.cell(&shape) > fine,
        "coarser at the battery saver's detail"
    );
    // Power picks a level whatever the system says, and a level's own settings take at once.
    assert!(host.set("power", 3.0) && host.set("smooth_fps", 90.0));
    host.frame_time(1.0, 8.0);
    assert_eq!((host.level(), host.fps()), (Level::Smooth, 90));
    assert!(host.cell(&shape) < fine);
    // Its liquid steps: frames faster than them are stepped together.
    host.gpu = true;
    host.set("smooth_steps", 60.0);
    assert_eq!(host.due(1.0 / 120.0), 0);
    assert_eq!(host.due(1.0 / 120.0), 1);
    // Ultra may take more cells and carry more sparkles than Smooth; Light carries none.
    let smooth = host.most_cells();
    assert!(host.set("power", 5.0) && host.set("ultra_sparkles", 3.0));
    assert_eq!(host.level(), Level::Ultra);
    assert!(host.most_cells() > smooth);
    assert_eq!(host.budget().sparkles, 3.0);
    host.set("power", 4.0);
    assert_eq!((host.level(), host.budget().sparkles), (Level::Light, 0.0));
}

#[test]
fn the_shallows_come_in_over_rise_time_once_the_liquid_starts_then_follow_at_once() {
    // Olex 2026-12-18: "on initial swipe liquid sloshes all around our dot and then our depth
    // around icon or text gets applied gradually squeezing out the liquid". Shallows › Rise
    // time: from the liquid's start the water over the text goes from its full depth to Depth
    // over it; once in, a change of the text is there at once (Olex 2026-12-16).
    let (w, h) = (80u32, 40u32);
    let dt = 1.0 / 60.0;
    let fed = |host: &mut Host| {
        host.step(dt, &pill(), None);
        host.take_fed().pop().unwrap().shallow
    };
    let mut host = Host::default();
    host.gpu = true;
    host.dpr = 1.0;
    host.set("shallow", 0.2);
    host.set("shallow_rise", 0.5);
    host.set_text(w, h, &ring_letter(w, h, (40.0, 20.0)));
    let first = fed(&mut host);
    assert!(
        first > 0.95,
        "just started: almost its full depth ({first})"
    );
    let mut at_rise = first;
    for _ in 1..30 {
        at_rise = fed(&mut host);
    }
    // After Rise time (30 steps, 0.5 s): about two thirds of the way down to Depth.
    let gone = (1.0 - at_rise) / (1.0 - 0.2);
    assert!((gone - 0.632).abs() < 0.02, "{gone}");
    for _ in 0..300 {
        fed(&mut host);
    }
    assert_eq!(fed(&mut host), 0.2, "in: as deep as Depth");
    assert_eq!(host.shallow_now(), 0.2);
    host.set_text(w, h, &ring_letter(w, h, (30.0, 20.0)));
    assert_eq!(fed(&mut host), 0.2, "new text: in at once");
    host.reset();
    host.gpu = true;
    assert!(fed(&mut host) > 0.95, "a liquid anew: they come in again");

    // Rise time 0: there at once.
    let mut now = Host::default();
    now.gpu = true;
    now.dpr = 1.0;
    now.set("shallow", 0.2);
    now.set_text(w, h, &ring_letter(w, h, (40.0, 20.0)));
    assert_eq!(fed(&mut now), 0.2);
}

#[test]
fn the_texts_shallows_grow_out_from_its_letters_over_rise_time() {
    // Olex 2026-12-18: "shallow area actually grows and not spawns all together ... It starts
    // from shrinked icon and then grown to its full size with margin" (Oryx's text as
    // Swipely's icons).
    let (w, h) = (80u32, 40u32);
    let mut host = Host::default();
    host.gpu = true;
    host.dpr = 1.0;
    host.set("shallow_margin", 4.0);
    host.set("shallow_soft", 0.0);
    host.set("shallow_merge", 0.0);
    host.set("shallow_rise", 0.5);
    host.set_text(w, h, &ring_letter(w, h, (40.0, 20.0)));
    let zone_at = |host: &Host, x: usize| host.maps[4].rgba[(20 * w as usize + x) * 4 + 3];
    host.step(1.0 / 60.0, &pill(), None);
    host.step(1.0 / 60.0, &pill(), None);
    // The ring's stroke lies 8..12 px from its middle (x 28..32); Margin reaches to 24.
    assert_eq!(zone_at(&host, 30), 0, "just started: nothing yet");
    for _ in 0..30 {
        host.step(1.0 / 60.0, &pill(), None);
    }
    assert_eq!(zone_at(&host, 30), 255, "the stroke first");
    assert_eq!(zone_at(&host, 24), 0, "not yet out to its margin");
    for _ in 0..300 {
        host.step(1.0 / 60.0, &pill(), None);
    }
    assert_eq!(zone_at(&host, 25), 255, "grown out to its margin");
}

#[test]
fn snap_kick_throws_a_body_that_snaps_by_itself_as_hard_as_it_asks() {
    // Olex 2026-12-18: "we don't hide any settings or keep some hidden parameters". Swipely's
    // dot snaps by itself (its kicks come as the body's ticks); Moving › Snap kick scales them
    // as it scales Oryx's tab switch.
    let thrown = |shake: f32| {
        let mut h = Host::default();
        h.set("shake", shake);
        let mut i = engine::fluid::FluidInput::default();
        let ticks = [(120.0f32, -40.0f32)];
        let body = engine::pushes::Body {
            vx: 0.0,
            vy: 0.0,
            ticks: &ticks,
        };
        h.push(1.0 / 60.0, 14.0, Some(body), None, &mut i);
        (i.tick_n, i.tick_ax[0], i.tick_ay[0])
    };
    assert_eq!(thrown(1.0), (1, 120.0, -40.0), "1: as made");
    assert_eq!(thrown(2.0), (1, 240.0, -80.0));
    assert_eq!(thrown(0.0).0, 0, "0: none");
}

#[test]
fn the_rings_ring_under_the_pours_stream_where_no_finger_presses() {
    // Olex 2026-12-18: parity, no hidden settings. Oryx has no pointer on its liquid, so
    // Surface › Rings under the stream did nothing there; its pour's stream stands in for it.
    let mut host = Host::default();
    host.set("surface", 1.0);
    host.set("surface_strength", 0.5);
    let b = pill();
    assert_eq!(host.stream(&b, (b.cx, b.cy)), None, "nothing pours yet");
    host.pour(&b, (40.0, -10.0), 0xFF_FF_00_00u32 as i32);
    // Measured in the picture, from where the shape is shown (review 2026-12-22, 26: it was
    // measured from the shape's middle, so the rings rang at the picture's corner).
    let shown = (400.0, 300.0);
    let s = host.stream(&b, shown).expect("a stream");
    assert!(
        (s.0 - 440.0).abs() < 1e-3 && (s.1 - 290.0).abs() < 1e-3,
        "{s:?}"
    );
    host.dpr = 2.0;
    let mut ring = |on: f32| {
        host.set("surface_finger", on);
        let at = Shown {
            x: shown.0,
            y: shown.1,
            pointer: host.stream(&b, shown),
        };
        let mut v = Vec::new();
        host.uniforms(&["surfF"], &b, &at, &mut v);
        (v[0], v[1])
    };
    let (x, y) = ring(1.0);
    assert!(
        (x - 880.0).abs() < 1e-2 && (y - 580.0).abs() < 1e-2,
        "rings where it pours: {x} {y}"
    );
    assert!(ring(0.0).0 < -1e4, "off: no rings");
}

#[test]
fn finger_grip_is_how_hard_the_finger_drives_the_liquid() {
    // #28 Parity: the finger's grip was a rule here and Swipely's own slider did nothing on the
    // chip; Moving › Finger grip is it now, in every app with a finger on its goo.
    let b = pill();
    let drive = |g: f32| fed(true, &[("finger_grip", g)], &b).look.motion.drive;
    let (none, made, twice) = (drive(0.0), drive(0.8), drive(1.6));
    assert_eq!(none, 0.0);
    assert!(made > 0.0);
    assert!(
        (twice - 2.0 * made).abs() < 1e-5 * made.max(1.0),
        "{made} {twice}"
    );
}

#[test]
fn a_finger_beside_the_goo_pushes_nothing() {
    // Olex 2026-12-25: in Swipely the "finger never is on top of the goo", yet it pushed the
    // liquid at the edge nearest to it, at 0.4 of its strength.
    let dot = Shape {
        cx: 100.0,
        cy: 100.0,
        hx: 30.0,
        hy: 30.0,
        rc: 30.0,
    };
    let stirred = |x: Option<f32>| {
        let mut h = Host::default();
        let finger = x.map(|x| {
            let f = engine::pushes::Finger {
                x,
                y: 0.0,
                vx: 0.0,
                vy: -600.0,
            };
            (f, (0.0, 0.0))
        });
        for _ in 0..12 {
            h.step(1.0 / 60.0, &dot, finger);
        }
        let o = h.out();
        (o.liquid.clone(), o.kinetic, h.slosh().flow_y)
    };
    let alone = stirred(None);
    assert!(stirred(Some(45.0)) == alone, "beside the dot");
    assert!(stirred(Some(31.0)) == alone, "just off its edge");
    assert!(stirred(Some(20.0)).1 > alone.1, "on it, it stirs");
}

#[test]
fn a_shape_holds_what_is_inside_its_round_corners() {
    let b = Shape {
        cx: 500.0,
        cy: 0.0,
        hx: 50.0,
        hy: 20.0,
        rc: 10.0,
    };
    assert!(b.holds(0.0, 0.0) && b.holds(-49.0, 5.0) && b.holds(46.0, 16.0));
    assert!(!b.holds(51.0, 0.0) && !b.holds(0.0, -21.0));
    assert!(!b.holds(49.0, 19.0), "cut off by the round corner");
    assert!(!b.holds(f32::NAN, f32::NAN), "a lifted finger");
}

/// `secs` seconds of frames `frame(k)` s long on the graphics chip: the liquid's time, s, and
/// how many frames it stepped on.
fn played(host: &mut Host, secs: f32, frame: impl Fn(usize) -> f32) -> (f32, usize) {
    let (mut t, mut moved, mut on, mut k) = (0.0, 0.0, 0, 0);
    while t < secs {
        let dt = frame(k);
        let n = host.due(dt);
        assert!(
            n == 0 || host.step_len() <= 1.0 / 50.0 + 1e-5,
            "steps too long"
        );
        moved += n as f32 * host.step_len();
        on += usize::from(n > 0);
        t += dt;
        k += 1;
    }
    (moved, on)
}

#[test]
fn few_liquid_steps_move_the_liquid_at_full_speed() {
    // Review 2026-12-22, 23: under 20 liquid steps a second the time past 1/20 s was thrown
    // away: at 10, the slider's least, the liquid ran at half speed.
    for steps in [10.0, 15.0, 20.0, 30.0, 45.0] {
        for hz in [60, 144] {
            let mut host = Host::default();
            host.gpu = true;
            host.set("balanced_steps", steps);
            host.set_power(engine::host::Mode::Normal, hz);
            let (moved, on) = played(&mut host, 10.0, |_| 1.0 / hz as f32);
            assert!((moved - 10.0).abs() < 0.15, "{steps} at {hz}: {moved} s");
            assert!(
                (on as f32 - 10.0 * steps).abs() <= 2.0,
                "{steps} a second at {hz}: {on} in 10 s"
            );
        }
    }
}

#[test]
fn a_frame_a_little_early_still_steps_the_liquid() {
    // Review 2026-12-22, 36: Battery saver picked by hand draws 30 frames and steps 30 times a
    // second; a frame a hair early took no step and the next lost time.
    let early = |k: usize| (1.0 / 30.0) + if k.is_multiple_of(2) { -0.001 } else { 0.001 };
    // A 165 Hz screen shows its frames every 5 redraws, 33 a second.
    let redraws = |_: usize| 5.0 / 165.0;
    let frames: [(&dyn Fn(usize) -> f32, f32); 2] = [(&early, 1.0 / 30.0), (&redraws, 5.0 / 165.0)];
    for (frame, len) in frames {
        let mut host = Host::default();
        host.gpu = true;
        host.set("power", 1.0);
        host.set_power(engine::host::Mode::Normal, 165);
        assert_eq!(host.fps(), 30);
        let (moved, on) = played(&mut host, 10.0, frame);
        assert!((on as f32 - 10.0 / len).abs() <= 2.0, "every frame: {on}");
        assert!((moved - 10.0).abs() < 0.05, "no time lost: {moved} s");
    }
    // Fewer steps than frames: the frames' jitter moves no step to another frame.
    let mut host = Host::default();
    host.gpu = true;
    host.set("balanced_steps", 30.0);
    let jitter = |k: usize| (1.0 / 60.0) + if k.is_multiple_of(3) { -0.001 } else { 0.0005 };
    let due: Vec<usize> = (0..600).map(|k| host.due(jitter(k)).min(1)).collect();
    assert!(due.chunks(2).all(|c| c == [0, 1]), "every other frame");
}

#[test]
fn a_reset_keeps_the_screens_rate_and_the_power_mode() {
    // Review 2026-12-22, 33: Goo lab's Reset liquid capped it at 60 frames a second on a faster
    // screen, the engine having forgotten the screen's rate.
    use engine::host::perf::Level;
    let mut host = Host::default();
    host.set_power(engine::host::Mode::Normal, 144);
    assert_eq!(host.fps(), 144);
    host.reset();
    host.frame_time(1.0, 7.0);
    assert_eq!(host.fps(), 144);
    host.set_power(engine::host::Mode::Battery, 144);
    host.reset();
    assert_eq!((host.level(), host.fps()), (Level::Saver, 30));
}

#[test]
fn a_restart_keeps_the_settings_and_forgets_what_the_governor_learnt() {
    use engine::host::Mode;
    let mut host = Host::default();
    host.gpu = true;
    assert!(host.set("shallow", 0.2));
    host.set_power(Mode::Performance, 120);
    let fps = host.fps();
    for _ in 0..600 {
        host.frame_time(30.0, 33.0);
        host.step(host.step_len(), &pill(), None);
    }
    assert!(host.fps() < fps, "late frames step it down");
    host.restart();
    assert_eq!(host.fps(), fps, "as it was made, on the same screen");
    assert_eq!(host.get(S::SHALLOW), 0.2);
    assert_eq!(host.steps, 0);
}

/// A square goo `half` px each way.
fn square(half: f32) -> Shape {
    Shape {
        cx: 0.0,
        cy: 0.0,
        hx: half,
        hy: half,
        rc: 30.0,
    }
}

#[test]
fn most_cells_is_a_setting_and_the_cell_in_use_is_said_beside_cell_size() {
    // Olex 2026-12-24, "Yes, all of them": a hidden limit made the cells of a big shape bigger.
    let b = square(130.0);
    let mut h = Host::default();
    h.gpu = true;
    assert_eq!((h.cell_in_use(&b), h.note(S::DETAIL, &b)), (1.82, None));
    assert!(h.set("balanced_most_cells", 20000.0));
    assert_eq!(h.most_cells(), 20000);
    let cell = h.cell_in_use(&b);
    assert!(cell > 1.82);
    let note = h.note(S::DETAIL, &b).unwrap();
    assert!(note.contains("most cells"), "{note}");
    assert_eq!(
        h.note(S::ULTRA_DETAIL, &b),
        None,
        "not the level it runs at"
    );
    // The grid is really fitted so.
    let mut p = Host::default();
    assert!(p.set("balanced_most_cells", 20000.0));
    p.step(p.step_len(), &b, None);
    assert!(p.out().cells_x * p.out().cells_y <= 20000);
    let real = p.ripple(&b) * 2.0 * p.out().reach_x / p.out().cells_x as f32;
    assert!((real - cell).abs() < 0.02, "{real} {cell}");
}

#[test]
fn the_cells_stay_as_set_on_a_slow_device_when_its_switch_is_off() {
    let b = square(130.0);
    let slow = |on: f32| {
        let mut h = Host::default();
        h.set("brake", on);
        h.set_power(engine::governor::Mode::Performance, 120);
        for _ in 0..4000 {
            h.frame_time(60.0, 60.0);
        }
        h
    };
    let mut h = slow(1.0);
    assert!(h.braked() && h.cell(&b) > h.budget().detail);
    assert!(h.note(h.level().cell_size(), &b).unwrap().contains("slow"));
    // Switched off, it comes back at once.
    h.set("brake", 0.0);
    h.frame_time(60.0, 60.0);
    assert!(!h.braked() && h.cell(&b) == h.budget().detail);
    let h = slow(0.0);
    assert!(!h.braked() && h.cell(&b) == h.budget().detail);
    assert_eq!(h.fps(), 24);
}

#[test]
fn how_many_sparkles_a_level_carries_is_said() {
    let b = square(130.0);
    let mut h = Host::default();
    assert_eq!(h.note(S::SPARKLE_COUNT, &b), None, "all of them");
    h.set("sparkle_count", 1000.0);
    h.set("balanced_sparkles", 0.4);
    assert_eq!(h.note(S::SPARKLE_COUNT, &b).unwrap(), "400 at this level");
}
