//! The host part: the liquid in a shape on a fixed clock, and what the look's shader takes.

use engine::host::settings::{S, SETTINGS};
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
    assert!(h.set("viscosity", 12.0));
    assert_eq!(h.get(S::VISCOSITY), 12.0);
    assert!(!h.set("no such setting", 1.0));
    assert_eq!(h.vals.len(), SETTINGS.len());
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
    assert_eq!(
        profile::app_value("oryx-win", "gooDensity", &vals),
        Some(137.0)
    );
    assert_eq!(
        profile::app_value("oryx-win", "gooShallowRise", &vals),
        Some(150.0)
    );
    assert_eq!(
        profile::app_value("oryx-win", "gooLiquidCells", &vals),
        None
    );
    assert_eq!(profile::app_value("oryx-win", "gooOvershoot", &vals), None);
    let (i, v) = profile::from_app("oryx-win", "gooShallowRise", 150.0).unwrap();
    assert_eq!((SETTINGS[i].name, v), ("shallow_rise", 0.15));
}

#[test]
fn swipelys_profile_is_swipelys_defaults_today() {
    // Prefs.kt's defaults (LiquidPhysics, FanLook, Lamp): the profile changes nothing until
    // Goo lab saves a new one.
    use engine::host::profile;
    let vals = profile::values("swipely").unwrap();
    assert_eq!(
        profile::app_json("swipely", &vals),
        concat!(
            "{\"goo_density_pct\":100,\"goo_viscosity_step\":37,\"goo_flow_index\":140,",
            "\"goo_temperature_c\":20,\"goo_eddies_pct\":100,\"goo_slosh_pct\":0,",
            "\"goo_compress_pct\":0,\"goo_gel_pct\":0,\"goo_cloudiness_pct\":0,",
            "\"goo_clear_where_thin_pct\":0,\"goo_flow_clear_pct\":0,\"goo_reflect_pct\":10,",
            "\"goo_surface_pct\":50,\"goo_surface_size_pct\":100,\"goo_skin_tight_pct\":0,",
            "\"goo_skin_glow_pct\":0,\"skin_glow_thickness_pm\":80,\"skin_clarity_pct\":70,",
            "\"selector_inner_bloom_pct\":0,\"goo_liquid_glow_pct\":0,\"goo_sparkle_pct\":0,",
            "\"goo_sparkle_size_pct\":100,\"goo_sparkle_twinkle_pct\":60,\"goo_ink_pour_pct\":50,",
            "\"goo_ink_diffusion_pct\":30,\"goo_ink_saturation_pct\":100,\"lamp\":1,",
            "\"lamp_brightness_pct\":100,\"lamp_direction_deg\":323,\"lamp_height_deg\":41,",
            "\"lamp_ambient_pct\":100}"
        )
    );
}
