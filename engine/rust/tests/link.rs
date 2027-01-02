//! The engine run as a separate file ([`engine::link`]), here in-process through the same table an
//! engine file exports: it must give exactly what the engine gives called directly, start again
//! from calm after a swap with everything it was told to keep, and fall back to the built-in
//! engine when the file can't do a call.

use engine::governor::{Mode, Step};
use engine::host::{argb, profile, Host, Part, Shape, Shown};
use engine::link::liquid::{Liquid, Shot};
use engine::link::maps::{Maps, Picture, Pictures};
use engine::link::motion::{Pace, Pose, Stride, Trail, RIM_LOBES};
use engine::link::sound::{Mixer, Pick, Sounds};
use engine::link::tools::{self, Values};
use engine::link::{self, Api, Link};
use engine::pack;
use engine::work::Count;
use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard, PoisonError};

const APP: &str = "oryx-win";
const SIZE: (f32, f32) = (300.0, 40.0);
const DT: f32 = 1.0 / 60.0;

/// The installed engine is the whole run's: one test at a time, each starting on the built-in one.
fn alone() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    link::install(None, "");
    turn
}

fn install_file() {
    let l = unsafe { Link::new(link::api(), "test") }.expect("the table is accepted");
    assert!(l.name.starts_with(link::VERSION));
    link::install(Some(l), "");
    assert!(link::status().starts_with("engine file"));
}

/// A rounded frame round its middle.
fn outline() -> Vec<(f32, f32)> {
    let (hx, hy, round) = (SIZE.0 / 2.0, SIZE.1 / 2.0, 18.0);
    let corners = [
        (1.0, 1.0, 0.0),
        (-1.0, 1.0, 90.0),
        (-1.0, -1.0, 180.0),
        (1.0, -1.0, 270.0f32),
    ];
    corners
        .iter()
        .flat_map(|&(sx, sy, from)| {
            (0..=6).map(move |k| {
                let a = (from + 15.0 * k as f32).to_radians();
                (
                    sx * (hx - round) + round * a.cos(),
                    sy * (hy - round) + round * a.sin(),
                )
            })
        })
        .collect()
}

/// Some text: a block 80 px wide at the left.
fn cover() -> Vec<u8> {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    let lies = |k: usize| (40..120).contains(&(k % w)) && (12..28).contains(&(k / w));
    (0..w * h).map(|k| if lies(k) { 255 } else { 0 }).collect()
}

const PART: Part = Part {
    x0: 40.0,
    y0: 10.0,
    x1: 60.0,
    y1: 30.0,
    circle: true,
};

/// The liquid run directly, as the engine's own host.
struct Direct {
    host: Host,
    shape: Shape,
}

impl Direct {
    fn new() -> Direct {
        let mut host = Host::default();
        host.set_vals(&profile::values(APP).unwrap());
        host.set_power(Mode::Performance, 60);
        host.set_outline(Some(&outline()));
        host.set_text(SIZE.0 as u32, SIZE.1 as u32, &cover());
        host.set_text_parts(&[PART]);
        let (hx, hy) = (SIZE.0 / 2.0, SIZE.1 / 2.0);
        Direct {
            host,
            shape: Shape {
                cx: hx,
                cy: hy,
                hx,
                hy,
                rc: 0.0,
            },
        }
    }

    fn frame(&mut self, k: usize) {
        let h = &mut self.host;
        match k {
            2 => h.moved(30.0, -10.0),
            4 => h.shifted(3.0, 0.0),
            6 => h.typed((-20.0, 2.0), true),
            8 => {
                h.pour(&self.shape, (60.0, 0.0), argb([0.1, 0.5, 0.9], 1.0));
                h.switched(true);
            }
            12 => h.burst(),
            _ => h.stir(0.2),
        }
        for _ in 0..h.due(DT) {
            h.step(h.step_len(), &self.shape, None);
        }
    }

    fn look(&self) -> Vec<f32> {
        let names = engine::look::wgsl_uniforms();
        let (x, y) = (self.shape.cx, self.shape.cy);
        let at = Shown {
            x,
            y,
            pointer: self.host.stream(&self.shape, (x, y)),
        };
        let mut out = Vec::new();
        self.host.uniforms(&names, &self.shape, &at, &mut out);
        out.truncate(4 * names.len());
        out
    }
}

fn linked() -> Liquid {
    let mut l = Liquid::default();
    l.set(&Values::of(APP));
    l.set_power(Mode::Performance, 60);
    l.set_shape(SIZE, &outline());
    l.set_text(SIZE.0 as u32, SIZE.1 as u32, &cover(), 1.0, &[PART]);
    l
}

fn frame(l: &mut Liquid, k: usize) {
    match k {
        2 => l.moved((30.0, -10.0)),
        4 => l.shifted((3.0, 0.0)),
        6 => l.typed((-20.0, 2.0), true),
        8 => {
            l.pour((60.0, 0.0), [0.1, 0.5, 0.9]);
            l.switched(true);
        }
        12 => l.burst(),
        _ => l.stir(0.2),
    }
    l.advance(Some(DT));
}

fn pictures(m: &Maps) -> &[Picture] {
    match &m.pictures {
        Pictures::Bytes(all) => all,
        #[cfg(all(feature = "share", windows))]
        Pictures::Shared(_) => panic!("not bytes"),
    }
}

/// `shot` is just what `d` gives, its maps too.
fn same(shot: &Shot, d: &mut Direct, k: usize) {
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&shot.look), bits(&d.look()), "the look at frame {k}");
    let (o, st) = (d.host.out(), d.host.slosh());
    let s = &shot.seen;
    assert_eq!([s.top, s.core_x, s.flat], [o.top, o.core_x, o.push[5]]);
    assert_eq!([s.energy, s.curl, s.shear], [st.energy, o.curl, o.shear]);
    assert_eq!(s.ripple, d.host.ripple(&d.shape));
    let u = &shot.maps.as_ref().expect("maps").uniform;
    assert_eq!(u[2..4], [o.cells_x as f32, o.cells_y as f32]);
    d.host.make_maps();
    let maps = pictures(shot.maps.as_ref().unwrap());
    for (n, (a, b)) in maps.iter().zip(&d.host.maps[..4]).enumerate() {
        assert_eq!((a.w, a.h), (b.w, b.h), "map {n}'s size at frame {k}");
        assert!(a.rgba == b.rgba, "map {n} at frame {k}");
    }
    let zone = shot.zone.as_ref().expect("the text's zone");
    let theirs: Vec<u8> = d.host.maps[4].rgba.chunks(4).map(|p| p[3]).collect();
    assert!(zone.cover == theirs, "the text's zone at frame {k}");
}

#[test]
fn the_liquid_through_a_file_is_the_engines_own() {
    let _turn = alone();
    install_file();
    let (mut d, mut l) = (Direct::new(), linked());
    for k in 0..30 {
        d.frame(k);
        frame(&mut l, k);
        same(l.shot(), &mut d, k);
    }
    assert!(link::in_file() && l.shot().error.is_none());
    assert!(l.shot().grid.starts_with("grid "), "{}", l.shot().grid);
}

#[test]
fn a_swap_starts_the_liquid_from_calm_with_all_it_was_told() {
    let _turn = alone();
    let mut l = linked();
    for k in 0..20 {
        frame(&mut l, k);
    }
    // Saying why the built-in engine stays isn't a swap.
    let before = link::current().0;
    link::install(None, "still");
    assert!(link::current().0 == before && !l.stale());
    let (was, zone) = (l.shot().generation, l.shot().zone.clone());
    install_file();
    assert!(l.stale());
    let mut d = Direct::new();
    for k in 20..30 {
        d.frame(k);
        frame(&mut l, k);
        same(l.shot(), &mut d, k);
    }
    assert!(l.shot().generation != was && !l.stale());
    assert_eq!(l.shot().zone, zone, "the same text on it");
}

#[test]
fn a_restart_starts_the_engine_in_use_from_calm_with_all_it_was_told() {
    let _turn = alone();
    for file in [false, true] {
        if file {
            install_file();
        }
        let (mut l, name) = (linked(), link::current().1.name);
        for k in 0..20 {
            frame(&mut l, k);
        }
        // Twice: a restart follows a restart too.
        for _ in 0..2 {
            link::restart();
            assert!(l.stale());
            let mut d = Direct::new();
            for k in 0..10 {
                d.frame(k);
                frame(&mut l, k);
                same(l.shot(), &mut d, k);
            }
            assert_eq!(l.shot().steps, d.host.steps);
        }
        assert_eq!(link::in_file(), file);
        assert_eq!(link::current().1.name, name, "the engine it was");
    }
}

#[test]
fn a_file_whose_calls_fail_is_left_for_the_built_in_engine() {
    let _turn = alone();
    static BROKEN: Api = Api {
        api: pack::API,
        make: fake_make,
        free: fake_free,
        call: fake_call,
    };
    let broken = || link::install(Some(unsafe { Link::new(&BROKEN, "broken") }.unwrap()), "");
    broken();
    let mut l = linked();
    let mut d = Direct::new();
    d.frame(0);
    frame(&mut l, 0);
    same(l.shot(), &mut d, 0);
    assert!(!link::in_file());
    let why = link::status();
    assert!(why.contains("failed: no luck"), "{why}");
    link::restart();
    assert!(!link::in_file() && !link::status().contains("failed"));
    broken();
    assert!(
        tools::look().wgsl.contains("struct Goo"),
        "the built-in look"
    );
    broken();
    assert!(
        !Values::of(APP).settings().is_empty(),
        "the built-in settings"
    );
    // Another format isn't taken at all.
    static OTHER: Api = Api {
        api: pack::API + 1,
        make: fake_make,
        free: fake_free,
        call: fake_call,
    };
    assert!(unsafe { Link::new(&OTHER, "") }.is_err());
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
    let info = unsafe { std::slice::from_raw_parts(verb, verb_len) } == b"info";
    let msg: &'static [u8] = if info { b"" } else { b"no luck" };
    unsafe {
        *out = msg.as_ptr();
        *out_len = msg.len();
    }
    i32::from(!info)
}

#[test]
fn the_settings_are_the_engines_with_the_apps_defaults() {
    let _turn = alone();
    install_file();
    let mut v = Values::of(APP);
    let own = profile::values(APP).unwrap();
    let all = engine::host::settings::SETTINGS;
    assert_eq!(v.settings().len(), all.len());
    for ((s, d), x) in v.settings().iter().zip(all).zip(own) {
        assert_eq!((s.name.as_str(), s.label.as_str()), (d.name, d.label));
        assert_eq!(
            (s.default, s.min, s.max, v.get(d.name)),
            (x, d.min, d.max, Some(x))
        );
    }
    assert!(v.set("shallow", 9.0));
    assert_eq!(v.get("shallow"), Some(1.0), "held to its range");
    assert!(!v.set("no_such_setting", 1.0));
    let shown = v.shown();
    assert_eq!(shown.len(), all.len());
    assert!(shown.contains(&true));
    // Values that go by the engine before's list still read, and set the new one's by name.
    link::install(None, "");
    let mut l = Liquid::default();
    l.set(&v);
    l.set_shape(SIZE, &outline());
    l.advance(Some(DT));
    assert!(l.shot().steps > 0);
}

#[test]
fn the_settings_say_what_they_come_to() {
    let _alone = alone();
    install_file();
    let mut v = Values::of(APP);
    v.set("power", 2.0);
    v.set("finger_width", 10.0);
    v.set("snap_swirl", 5.0);
    v.set("detail", 2.0);
    let notes = |v: &Values, w: f32| v.notes(Mode::Normal, (w, 100.0));
    let said = |name: &str, note: &str| (name.to_string(), note.to_string());
    let widths = [
        said("pour_width", "15.4 px"),
        said("snap_swirl", "10.0 px"),
        said("finger_width", "20.0 px"),
    ];
    assert_eq!(notes(&v, 700.0), widths);
    // Too few cells for the box: the cells are bigger, and it says so.
    v.set("balanced_most_cells", 20_000.0);
    v.set("detail", 0.5);
    let all = notes(&v, 700.0);
    assert!(
        all.iter()
            .any(|n| n.0 == "detail" && n.1.contains("most cells")),
        "{all:?}"
    );
}

#[test]
fn the_look_through_a_file_has_its_maps() {
    let _turn = alone();
    install_file();
    let look = tools::look();
    assert_eq!(look.wgsl, engine::look::WGSL);
    assert_eq!(look.uniforms, engine::look::wgsl_uniforms());
    let bound = look.maps.matches("texture_2d<f32>;").count();
    assert_eq!(look.empty.len(), bound, "one empty texel a map");
    let whole = look.splice("before\n// @look\nafter\n");
    assert!(whole.contains("struct Goo") && whole.contains("fn gridAt"));
}

/// The gel body `vals` make, moved as the trail behind the table moves it.
fn trail_poses(l: &mut Trail) -> Vec<Pose> {
    (0..60)
        .map(|k| {
            l.step(&Stride {
                to: if k < 5 { 0 } else { 2 },
                now: 1000 + 16 * k,
                speed: f32::NAN,
                lobes: RIM_LOBES,
                pushed: k > 0,
                along: 0.5,
                flat: 0.2,
                per_item: 5.0,
                dt: 0.016,
            });
            l.pose
        })
        .collect()
}

#[test]
fn the_trail_through_a_file_moves_as_the_built_in_one() {
    let _turn = alone();
    let mut vals = Values::of(APP);
    vals.set("gel_softness", 60.0);
    let run = || {
        let mut t = Trail::default();
        t.set(&vals);
        trail_poses(&mut t)
    };
    let own = run();
    install_file();
    assert_eq!(run(), own);
    let last = own[own.len() - 1];
    assert!(
        own.iter().any(|p| p.pinch != 0.0) && last.head > 1.5,
        "it went: {last:?}"
    );
}

#[test]
fn the_trail_goes_to_any_item_from_any_clock() {
    let _turn = alone();
    let run = |first: i64, began: i64| {
        let mut t = Trail::default();
        t.set(&Values::of(APP));
        let poses = (0..40).map(|k| {
            t.step(&Stride {
                to: if k < 5 { first } else { first - 2 },
                now: began + 16 * k,
                speed: f32::NAN,
                lobes: RIM_LOBES,
                ..Stride::default()
            });
            (t.pose.head_by, t.pose.tail_by, t.pose.pinch, t.pose.moving)
        });
        let poses: Vec<_> = poses.collect();
        (poses, t.pose)
    };
    let (own, _) = run(1000, 1);
    assert!(own.iter().any(|p| p.0.abs() > 0.5), "it goes: {own:?}");
    // Down to items below 0, on a clock that starts at 0.
    let (others, last) = run(1, 0);
    assert_eq!(others, own);
    assert_eq!(last.head, -1.0 + last.head_by);
}

#[test]
fn the_rim_wobbles_as_the_tab_lands_and_as_the_liquid_pushes_it() {
    let _turn = alone();
    let run = |rim: Option<[f32; 5]>, wobble: f32| {
        let mut vals = Values::of(APP);
        vals.set("gel_softness", 60.0);
        vals.set("gel_rim", wobble);
        let mut t = Trail::default();
        t.set(&vals);
        let poses = (0..30).map(|k| {
            if let Some(rim) = &rim {
                t.push_rim(rim);
            }
            t.step(&Stride {
                to: i64::from(k >= 5),
                now: 16 * k,
                speed: f32::NAN,
                lobes: RIM_LOBES,
                pushed: k > 5,
                per_item: 5.0,
                dt: 0.016,
                ..Stride::default()
            });
            t.pose
        });
        poses.collect::<Vec<_>>()
    };
    let bent = |p: &Pose| (p.rim_at(0.0) / p.rim_at(1.0) - 1.0).abs();
    let own = run(None, 100.0);
    assert_eq!(own[0].rim_at(0.7), 1.0, "round at rest");
    assert!(own.iter().any(|p| bent(p) > 0.01));
    assert!(run(None, 0.0).iter().all(|p| bent(p) < 1e-6));
    let pushed = run(Some([0.0, 1.0, 0.0, 0.0, 0.0]), 100.0);
    assert!(pushed.iter().zip(&own).any(|(a, b)| a.rim3y != b.rim3y));
}

/// A wide body's long side stays one smooth curve as its rim wobbles, its middle too, and a round
/// one bends as [`Pose::rim_at`] says, whichever way round its points go.
#[test]
fn a_wobbling_rim_has_no_crease_on_a_wide_tab() {
    let pose = Pose {
        rim3x: 0.03,
        rim3y: 0.05,
        rim4x: 0.04,
        rim4y: -0.02,
        size: 1.0,
        ..Pose::default()
    };
    let round: Vec<f32> = (0..360).map(|k| (k as f32 + 0.5).to_radians()).collect();
    for way in [1.0, -1.0] {
        let mut ring: Vec<_> = round
            .iter()
            .map(|a| ((a * way).cos(), (a * way).sin()))
            .collect();
        pose.bend(&mut ring);
        for (a, p) in round.iter().zip(&ring) {
            let (is, want) = (p.0.hypot(p.1), pose.rim_at(a * way));
            assert!((is - want).abs() < 1e-3, "{a}: {is}, {want}");
        }
    }
    // The top edge of a tab 400 by 40, a point each px, and how sharply it turns at most.
    let (hx, hy) = (200.0f32, 20.0f32);
    let side = |n: f32| (0..(2.0 * n) as i32).map(move |k| k as f32 - n);
    let mut tab: Vec<_> = side(hx).map(|x| (x, -hy)).collect();
    tab.extend(side(hy).map(|y| (hx, y)));
    tab.extend(side(hx).map(|x| (-x, hy)));
    tab.extend(side(hy).map(|y| (-hx, -y)));
    let sharpest = |p: &[(f32, f32)]| {
        let turns = p[20..380].windows(3).map(|w| {
            let way = |a: (f32, f32), b: (f32, f32)| (b.1 - a.1).atan2(b.0 - a.0);
            (way(w[1], w[2]) - way(w[0], w[1])).abs()
        });
        turns.fold(0.0, f32::max)
    };
    let mut by_angle = tab.clone();
    for p in &mut by_angle {
        let by = pose.rim_at(p.1.atan2(p.0));
        *p = (p.0 * by, p.1 * by);
    }
    pose.bend(&mut tab);
    let (now, was) = (sharpest(&tab), sharpest(&by_angle));
    assert!(now < 0.002 && now < was / 10.0, "{now} rad a px, {was}");
    // Nothing to go round.
    pose.bend(&mut []);
    pose.bend(&mut [(1.0, 1.0); 3]);
}

#[test]
fn a_liquid_has_maps_to_draw_before_its_first_step_is_due() {
    let _turn = alone();
    let mut l = linked();
    assert_eq!(l.advance(None), 1);
    assert!(l.shot().maps.is_some());
    assert_eq!(l.advance(None), 0, "only the first");
}

#[test]
fn a_liquid_told_its_frames_slows_them_and_then_coarsens() {
    let _turn = alone();
    let mut vals = Values::of(APP);
    vals.set("brake", 1.0);
    let mut l = linked();
    l.set(&vals);
    l.advance(Some(DT));
    let (first, grid) = (l.shot().plan, l.shot().grid.clone());
    assert!(
        first.fps > 30 && first.draw_fps == 30,
        "it drifts: {first:?}"
    );
    for _ in 0..900 {
        l.frame(60.0, 66.0);
        l.advance(None);
    }
    let slow = l.shot().plan;
    assert!(slow.fps < first.fps && slow.rung > first.rung, "{slow:?}");
    l.advance(Some(DT));
    assert_ne!(l.shot().grid, grid, "bigger cells");
    let slow = l.shot().plan;
    assert!(
        slow.detail > first.detail && slow.cells < first.cells,
        "the plan says so too: {slow:?}"
    );
    assert!(!l.shot().level.is_empty());
    l.moved((60.0, 0.0));
    l.moved((60.0, 0.0));
    let quick = (0..30).any(|_| {
        l.advance(Some(DT));
        l.shot().plan.draw_fps == l.shot().plan.fps
    });
    assert!(quick, "drawn at the full rate while it moves");
}

#[test]
fn pours_with_no_colour_are_each_another() {
    let _turn = alone();
    let mut h = Host::default();
    let shape = Direct::new().shape;
    let inks: Vec<i32> = (0..3)
        .map(|_| {
            h.pour_new(&shape, (10.0, 0.0));
            h.ink()
        })
        .collect();
    assert!(inks[0] != inks[1] && inks[1] != inks[2] && inks[0] != inks[2]);
    // And through the table it pours.
    let dyed = |pour: bool| {
        let mut l = linked();
        for k in 0..20 {
            if pour && k == 2 {
                l.pour_new((60.0, 0.0));
            }
            l.advance(Some(DT));
        }
        pictures(l.shot().maps.as_ref().unwrap())[1].rgba.clone()
    };
    assert!(dyed(true) != dyed(false));
}

#[test]
fn an_engine_whose_look_the_app_cant_use_is_left_for_the_built_in_one() {
    let _turn = alone();
    install_file();
    let mut l = linked();
    l.advance(Some(DT));
    let (old, was) = (l.shot().generation, link::current().0);
    link::refuse(was.wrapping_sub(1), "late");
    assert!(link::in_file(), "another engine's look");
    link::refuse(old, "no such function");
    assert!(!link::in_file() && link::status().contains("no such function"));
}

#[test]
fn saved_settings_of_an_older_engine_come_through_a_file() {
    let _turn = alone();
    install_file();
    let saved = [("gravity", 0.2), ("depth", 2.0), ("newer", 1.0)];
    let saved = saved.map(|(n, v)| (n.to_string(), v));
    let r = tools::restore(APP, &saved);
    assert_eq!(r.vals.get("depth"), Some(2.0));
    assert_eq!(
        r.became,
        [("wave".to_string(), r.vals.get("wave").unwrap())]
    );
    assert_eq!(r.gone, ["gravity"]);
    assert!(link::in_file());
}

#[test]
fn the_governor_steps_down_when_frames_run_late() {
    let _turn = alone();
    install_file();
    let mut p = Pace::default();
    p.set(&Values::of(APP), Mode::Performance, 120);
    let first = p.plan();
    assert!(first.fps > 0 && first.cells > 0 && !p.level.is_empty());
    let steps: Vec<Step> = (0..600).map(|_| p.frame(30.0, 33.0)).collect();
    assert!(steps.contains(&Step::Down));
    assert!(p.plan().rung > first.rung);
    link::restart();
    p.frame(1.0, 8.0);
    assert_eq!(p.plan().rung, first.rung, "nothing learnt after a restart");
    assert_eq!(p.plan().fps, first.fps);
    // The lobes go by the level, as the liquid's own plan has them.
    for (mode, lobes) in [
        (Mode::Battery, 2),
        (Mode::Normal, 3),
        (Mode::Performance, 4),
    ] {
        p.set(&Values::of(APP), mode, 120);
        assert_eq!(p.plan().lobes, lobes, "{mode:?}");
    }
}

const SETUP: &str = r#"{"on":true,"volume":100,"voices":16}"#;

#[test]
fn an_apps_own_click_is_the_engines() {
    let _turn = alone();
    install_file();
    let pick = Pick {
        index: 0,
        count: 5,
        kick: 1.0,
        x: 0.5,
        ..Pick::default()
    };
    let mut s = Sounds::of("oryx-win");
    s.set(&Values::of(APP));
    assert!(s.pick(&pick).is_some());
    assert!(link::in_file(), "{}", link::status());
}

#[test]
fn a_colour_of_several_settings_is_one() {
    let _turn = alone();
    install_file();
    let mut v = Values::of(APP);
    let own = (v.clone(), v.colour("liquid").unwrap());
    let of = |v: &Values, n: &str| v.settings().iter().find(|s| s.name == n).unwrap().clone();
    assert_eq!(of(&v, "film_hue").colour.as_deref(), Some("film"));
    assert_eq!(of(&v, "depth").colour, None);
    assert!(v.set_colour("liquid", 0x80FF_0000));
    assert_eq!(
        (v.get("liquid_hue"), v.colour("liquid")),
        (Some(0.0), Some(0x80FF_0000))
    );
    assert!(
        v.set_colour("liquid", own.1) && v == own.0,
        "the app's own again"
    );
    assert!(v.colour("none").is_none() && !v.set_colour("none", 0));
    let depth = of(&v, "depth");
    let s = depth.slider();
    assert_eq!((s.value(s.stops()), s.stop(depth.min)), (depth.max, 0));
}

#[test]
fn the_frames_told_are_on_record() {
    let _turn = alone();
    install_file();
    let mut l = linked();
    let run = |l: &mut Liquid| {
        for _ in 0..130 {
            l.frame(2.0, 16.0);
            l.advance(None);
        }
    };
    run(&mut l);
    assert!(l.take_record().is_none(), "not asked for");
    assert!(l.shot().readout.contains("fps"), "{}", l.shot().readout);
    assert!(l.shot().governor.starts_with("Gov"));
    assert!(l.shot().countdown.starts_with("Record ✓"));
    l.records(true);
    run(&mut l);
    let csv = l.take_record().expect("a run over 2 s");
    assert!(csv.starts_with("t_ms,") && csv.lines().count() > 120);
    assert!(l.take_record().is_none() && l.shot().summary.contains("Whole frame"));
    l.paused();
    l.advance(None);
    assert_eq!(l.shot().countdown, "Record –");
}

/// Told where its box is, the liquid does as when the app told it what moved and what was resized.
#[test]
fn a_box_moves_the_liquid_as_far_as_its_sides_went_alike() {
    let _turn = alone();
    link::install(None, "");
    let ((w, h), at) = ((240.0, 56.0), (100.0, 40.0));
    let play = |tell: &dyn Fn(&mut Liquid)| {
        let mut l = linked();
        l.placed(at, (w, h));
        l.advance(Some(DT));
        tell(&mut l);
        (0..20).for_each(|_| _ = l.advance(Some(DT)));
        l.shot().seen
    };
    let still = play(&|_| ());
    // Moved by 30 while 4 px wider: the walls went 30 and 34.
    let told = play(&|l| {
        l.moved((30.0, 0.0));
        l.shifted((2.0, 0.0));
    });
    assert_ne!(told, still);
    assert_eq!(play(&|l| l.placed((130.0, 40.0), (w + 4.0, h))), told);
    // Grown evenly each way it isn't moved, nor put far off at once, nor told the same again.
    let grown = play(&|l| l.placed((90.0, 40.0), (w + 20.0, h)));
    assert_eq!(grown, still);
    assert_eq!(play(&|l| l.placed((3000.0, 40.0), (w, h))), still);
    assert_eq!(play(&|l| l.placed(at, (w, h))), still);
}

#[test]
fn a_pick_sounds_through_a_file_and_across_a_swap() {
    let _turn = alone();
    install_file();
    let mut s = Sounds::new(SETUP);
    s.set(&Values::of(APP));
    let mut m = Mixer::new(192);
    let mut heard = |s: &mut Sounds, at: i64| {
        let pick = Pick {
            index: 1,
            count: 5,
            kick: 1.0,
            x: 0.5,
            now_ms: at,
            at_ns: 0,
        };
        let mail = s.pick(&pick).expect("mail");
        assert_eq!(mail.notes.len(), 1, "one note");
        m.take(&mail);
        (0..100).fold(0.0f32, |loud, _| {
            m.render();
            m.out.iter().fold(loud, |l, x| l.max(x.abs()))
        })
    };
    let before = tools::work();
    assert!(heard(&mut s, 1000) > 0.01);
    let w = tools::work().since(&before);
    assert!(
        w.get(Count::SoundFrames) >= 100 * 192,
        "the sound mixed is counted"
    );
    assert!(w.get(Count::SoundNs) > 0 && w.cpu_s() > 0.0);
    link::install(None, "test swap");
    assert!(heard(&mut s, 3000) > 0.01, "after a swap, set up as before");
}

#[test]
fn a_restart_silences_the_sound_and_the_next_pick_is_heard() {
    let _turn = alone();
    let mut s = Sounds::new(SETUP);
    let mut m = Mixer::new(192);
    let pick = |now_ms: i64| Pick {
        index: 1,
        count: 5,
        kick: 1.0,
        x: 0.5,
        now_ms,
        at_ns: 0,
    };
    let loud = |m: &mut Mixer| {
        m.render();
        m.out.iter().fold(0.0f32, |l, x| l.max(x.abs()))
    };
    m.take(&s.pick(&pick(1000)).expect("mail"));
    assert!((0..5).any(|_| loud(&mut m) > 0.01), "it sounds");
    link::restart();
    m.take(&s.mail().expect("the settings again"));
    assert_eq!(loud(&mut m), 0.0, "a mixer made anew");
    m.take(&s.pick(&pick(3000)).expect("mail"));
    assert!((0..100).any(|_| loud(&mut m) > 0.01));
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
fn a_files_settings_list_and_levels_are_the_engines_own() {
    let _turn = alone();
    install_file();
    assert_eq!(tools::settings_json(), engine::host::settings::json());
    // Follow system in battery saver, its frame rate set; the rest as made.
    let set = [("power", 0.0), ("saver_fps", 40.0)];
    let b = tools::budget(&set, Mode::Battery);
    assert_eq!(b.fps, 40);
    assert!(b.steps > 0 && b.detail > 0.0);
    assert!(link::in_file(), "{}", link::status());
}
