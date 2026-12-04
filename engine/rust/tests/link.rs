//! The engine run as a separate file ([`engine::link`]), here in-process through the same table an
//! engine file exports: it must give exactly what the built-in engine gives, follow a swap from
//! calm, and fall back to the built-in engine when the file can't do a call.
//! One test, since the installed engine is shared by the whole run.

use engine::blocks::push::shallows::{Floor, Marks, Placed};
use engine::blocks::shape::Shape;
use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use engine::link::{self, Api, Fluid, Link, LinkedPushes, LinkedSlosh};
use engine::material::LiquidPhysics;
use engine::pack;
use engine::pushes::{Feel, Finger, Pushes};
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

/// What the built-in liquid and slosh give each of 90 frames: the output, the sparkles' places,
/// the slosh's energy and the motion.
type Frames = Vec<(FluidOutput, Vec<f32>, f32, engine::fluid::SurfaceMotion)>;

fn built_in(lp: &LiquidPhysics) -> Frames {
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

    want
}

/// The same frames through the link, as an app with an engine file runs it: bit for bit.
fn through_the_link(lp: &LiquidPhysics, want: &Frames) -> (Fluid, FluidInput, FluidOutput) {
    let l = unsafe { Link::new(link::api(), "test") }.expect("the table is accepted");
    assert!(l.name.starts_with(link::VERSION.trim()));
    link::install(Some(l), "");
    assert!(link::status().starts_with("engine file"));
    let mut fluid = Fluid::new();
    let mut ls = LinkedSlosh::new(11);
    let (mut i, mut o) = (input(), FluidOutput::default());
    for (s, (wo, wf, we, wm)) in want.iter().enumerate() {
        frame(&mut i, s);
        let m = fluid.motion(lp, 0.4, 0.0);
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

    (fluid, i, o)
}

/// The pushes through the file give what the built-in ones give.
fn pushes_through_the_link(lp: &LiquidPhysics) {
    let feel = Feel::default();
    let script = |k: usize, p: &mut dyn FnMut(u8)| match k {
        2 => p(0),
        10 => p(1),
        20 => p(2),
        30 => p(3),
        _ => {}
    };
    let finger = |k: usize| {
        (40..50).contains(&k).then_some(Finger {
            x: 5.0,
            y: -3.0,
            vx: 200.0,
            vy: 0.0,
        })
    };
    let grid = Grid {
        on: true,
        flow_x: 0.2,
        ..Grid::default()
    };
    let mut pushes = Pushes::default();
    let mut slosh = Slosh::new(11);
    let mut want = Vec::new();
    for k in 0..60 {
        script(k, &mut |e| match e {
            0 => pushes.moved(30.0, -10.0),
            1 => pushes.switched(true, 1.0),
            2 => pushes.typed((12.0, 0.0), true, 120.0),
            _ => pushes.burst(),
        });
        let mut i = FluidInput {
            cx: 100.0,
            cy: 50.0,
            ..FluidInput::default()
        };
        let mut m = lp.motion(0.4, 0.0);
        pushes.step(
            1.0 / 120.0,
            &feel,
            None,
            finger(k),
            &mut m,
            &mut slosh,
            &grid,
            &mut i,
        );
        want.push((i, m.drift, slosh.energy, slosh.offset_x));
    }
    let mut lpush = LinkedPushes::new(11);
    for (k, (wi, wd, we, wo)) in want.iter().enumerate() {
        script(k, &mut |e| match e {
            0 => lpush.moved(30.0, -10.0),
            1 => lpush.switched(true, 1.0),
            2 => lpush.typed((12.0, 0.0), true, 120.0),
            _ => lpush.burst(),
        });
        let mut i = FluidInput {
            cx: 100.0,
            cy: 50.0,
            ..FluidInput::default()
        };
        let mut m = lp.motion(0.4, 0.0);
        lpush.step(1.0 / 120.0, &feel, None, finger(k), &mut m, &grid, &mut i);
        let bits = |a: f32, b: f32| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan());
        assert!(
            bits(i.body_vx, wi.body_vx)
                && bits(i.finger_x, wi.finger_x)
                && bits(i.finger_vy, wi.finger_vy)
                && i.tick_n == wi.tick_n
                && bits(i.tick_ax[0], wi.tick_ax[0])
                && bits(i.drift_x, wi.drift_x)
                && bits(i.move_swirls, wi.move_swirls)
                && bits(i.swirl_burst, wi.swirl_burst),
            "pushes differ at {k}"
        );
        assert!(bits(m.drift, *wd) && bits(lpush.energy, *we) && bits(lpush.offset_x, *wo));
    }
    assert_eq!(lpush.switches(), pushes.switches);
    assert_eq!(lpush.lag(), pushes.lag());
}

#[test]
fn a_linked_engine_matches_the_built_in_one() {
    let lp = LiquidPhysics::default();
    let want = built_in(&lp);
    let (mut fluid, mut i, mut o) = through_the_link(&lp, &want);
    pushes_through_the_link(&lp);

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

#[test]
fn a_profile_comes_from_the_engine_in_use() {
    let built_in = engine::host::profile::values("oryx-win").unwrap();
    assert_eq!(engine::link::profile("oryx-win").unwrap(), built_in);
    assert!(engine::link::profile("nothing").is_none());
}
