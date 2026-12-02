//! The engine run as a separate file ([`engine::link`]), here in-process through the same table an
//! engine file exports: it must give exactly what the built-in engine gives, follow a swap from
//! calm, and fall back to the built-in engine when the file can't do a call.
//! One test, since the installed engine is shared by the whole run.

use engine::blocks::push::shallows::{Floor, Marks, Placed};
use engine::blocks::shape::Shape;
use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use engine::link::{self, Api, Fluid, Link, LinkedSlosh};
use engine::material::LiquidPhysics;
use engine::pack;
use engine::slosh::{Grid, Slosh};
use std::ffi::c_void;
use std::sync::Arc;

fn rounded(hx: f32, hy: f32, round: f32) -> Vec<(f32, f32)> {
    let mut p = Vec::new();
    for (cx, cy, a0) in [
        (hx - round, hy - round, 0.0f32),
        (-hx + round, hy - round, 90.0),
        (-hx + round, -hy + round, 180.0),
        (hx - round, -hy + round, 270.0),
    ] {
        for k in 0..=8 {
            let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
            p.push((cx + round * a.cos(), cy + round * a.sin()));
        }
    }
    p
}

fn input() -> FluidInput {
    let mut i = FluidInput {
        domain: Some(Arc::new(Domain::polygon(&rounded(6.0, 1.0, 0.9), 0.05))),
        r: 20.0,
        dt: 1.0 / 60.0,
        fresh: true,
        want_push: true,
        sparkles: 1.0,
        ..FluidInput::default()
    };
    i.look.ink = 0.9;
    i.look.compress = 1.0;
    i.look.surface_from_liquid = 1.0;
    i.look.motion.slosh = 1.0;
    i.base_color = 0xFF3050A0u32 as i32;
    i.ink_color = 0xFFFF6AF7u32 as i32;
    i
}

/// Frame `s` of a shaken, typed-at, shallowed scene; the shapes change once along the way.
fn frame(i: &mut FluidInput, s: usize) {
    i.tick_n = 0;
    if s % 40 < 6 {
        i.tick_ax[0] = if s % 40 < 3 { 9000.0 } else { -9000.0 };
        i.tick_n = 1;
    }
    i.finger_x = if s % 25 == 3 { 40.0 } else { f32::NAN };
    i.finger_y = if s % 25 == 3 { 0.0 } else { f32::NAN };
    i.finger_vx = 300.0;
    i.shallow = 0.6;
    if s == 30 {
        i.floor = Some(Arc::new(Floor {
            x0: -2.0,
            y0: -0.5,
            step: 0.1,
            cols: 10,
            rows: 5,
            cover: vec![0.5; 50],
        }));
        i.marks = Some(Arc::new(Marks {
            shapes: vec![
                Placed {
                    x: 1.0,
                    y: 0.0,
                    shape: Shape::Circle { r: 0.4 },
                },
                Placed {
                    x: -1.0,
                    y: 0.2,
                    shape: Shape::Box {
                        hx: 0.5,
                        hy: 0.2,
                        round: 0.1,
                    },
                },
            ],
            blend: 0.1,
        }));
    }
    if s == 60 {
        i.domain = Some(Arc::new(Domain::polygon(&rounded(5.0, 1.2, 0.8), 0.05)));
        i.marks = None;
    }
}

/// The same output; the event lists only as far as they're filled (the rest is left from before).
fn same(a: &FluidOutput, b: &FluidOutput, s: usize) {
    let tidy = |o: &FluidOutput| {
        let mut o = o.clone();
        o.glint_ev[2 * o.glint_n..].fill(0.0);
        o.wall_ev[2 * o.wall_n..].fill(0.0);
        pack::pack(&o)
    };
    assert!(
        tidy(a).bytes() == tidy(b).bytes(),
        "outputs differ at step {s}"
    );
}

#[test]
fn a_linked_engine_matches_the_built_in_one() {
    let lp = LiquidPhysics::default();
    // Built in, plain.
    let mut core = FluidCore::new();
    let mut slosh = Slosh::new(11);
    let (mut i, mut o) = (input(), FluidOutput::default());
    let mut want = Vec::new();
    for s in 0..90 {
        frame(&mut i, s);
        let m = lp.motion(0.4, 0.0);
        slosh.step(
            &m,
            0.1,
            0.0,
            0.0,
            0.0,
            (s / 30) as i64,
            16.7,
            true,
            Some(&Grid {
                on: true,
                ..Grid::default()
            }),
            0.0,
            0.0,
        );
        i.drift_x = slosh.drift_x;
        core.step(&i, &mut o);
        i.fresh = false;
        let flakes: Vec<f32> = (0..core.sparkle_count())
            .map(|k| core.sparkle_x(k))
            .collect();
        want.push((o.clone(), flakes, slosh.energy, m));
    }

    // Through the link, as an app with an engine file runs it.
    let l = unsafe { Link::new(link::api(), "test") }.expect("the table is accepted");
    assert!(l.name.starts_with(link::VERSION.trim()));
    link::install(Some(l), "");
    assert!(link::status().starts_with("engine file"));
    let mut fluid = Fluid::new();
    let mut ls = LinkedSlosh::new(11);
    let (mut i, mut o) = (input(), FluidOutput::default());
    for (s, (wo, wf, we, wm)) in want.iter().enumerate() {
        frame(&mut i, s);
        let m = fluid.motion(&lp, 0.4, 0.0);
        assert_eq!(m, *wm);
        ls.step(
            &m,
            0.1,
            0.0,
            0.0,
            0.0,
            (s / 30) as i64,
            16.7,
            true,
            Some(&Grid {
                on: true,
                ..Grid::default()
            }),
            0.0,
            0.0,
        );
        i.drift_x = ls.drift_x;
        fluid.step(&i, &mut o);
        i.fresh = false;
        assert!(fluid.in_file());
        same(&o, wo, s);
        let flakes: Vec<f32> = (0..fluid.sparkle_count())
            .map(|k| fluid.sparkle_x(k))
            .collect();
        assert_eq!(flakes.len(), wf.len());
        assert!(
            flakes
                .iter()
                .zip(wf)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "sparkles differ at {s}"
        );
        assert_eq!(ls.energy, *we);
    }

    // Saying why the built-in engine stays isn't a swap.
    let (g, _) = link::current();
    link::install(None, "first");
    link::install(None, "still");
    assert_eq!(link::current().0, g + 1, "only leaving the file is a swap");
    link::install(Some(unsafe { Link::new(link::api(), "test") }.unwrap()), "");
    fluid.step(&i, &mut o);
    assert!(fluid.in_file());

    // A swap (here back to the built-in engine): the liquid starts again from calm, as a fresh one.
    link::install(None, "test swap");
    assert!(link::status().contains("test swap"));
    let mut core = FluidCore::new();
    let mut o2 = FluidOutput::default();
    let mut j = FluidInput {
        fresh: true,
        ..i.clone()
    };
    frame(&mut i, 0);
    frame(&mut j, 0);
    let mut o1 = FluidOutput::default();
    fluid.step(&i, &mut o1);
    core.step(&j, &mut o2);
    assert!(!fluid.in_file());
    same(&o1, &o2, 0);

    // A file whose calls fail: back to the built-in engine, and the liquid keeps going.
    static BROKEN: Api = Api {
        api: pack::API,
        make: fake_make,
        free: fake_free,
        call: fake_call,
    };
    link::install(Some(unsafe { Link::new(&BROKEN, "broken") }.unwrap()), "");
    let mut f2 = Fluid::new();
    let mut o3 = FluidOutput::default();
    f2.step(&input(), &mut o3);
    assert!(!f2.in_file());
    assert!(
        link::status().contains("failed: no luck"),
        "{}",
        link::status()
    );
    assert!(o3.cells_x > 0, "the built-in engine took the step");
    assert!(link::look_hlsl().contains("// @"), "the built-in look");
}

unsafe extern "C" fn fake_make(_: *const u8, _: usize) -> *mut c_void {
    std::ptr::NonNull::<u8>::dangling().as_ptr() as *mut c_void
}
unsafe extern "C" fn fake_free(_: *mut c_void) {}
unsafe extern "C" fn fake_call(
    _: *mut c_void,
    verb: *const u8,
    verb_len: usize,
    _: *const u8,
    _: usize,
    out: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    let verb = unsafe { std::slice::from_raw_parts(verb, verb_len) };
    let msg: &'static [u8] = if verb == b"info" { b"" } else { b"no luck" };
    unsafe {
        *out = msg.as_ptr();
        *out_len = msg.len();
    }
    if verb == b"info" {
        0
    } else {
        1
    }
}

#[test]
fn the_version_is_engine_version() {
    // Only in modules: an app's copy of the crate has no engine/VERSION next to it.
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../VERSION");
    if let Ok(v) = std::fs::read_to_string(file) {
        assert_eq!(
            link::VERSION,
            v.trim(),
            "set link::VERSION to engine/VERSION"
        );
    }
}
