//! A gas that freezes while its solid is paused (`host::freeze`), on this computer's graphics device.
#![cfg(feature = "gpu-test")]

use engine::host::gas::{GasPlace, Gases};
use std::sync::OnceLock;

/// The solid where the app says (x), and while it pours, stripes of gas all over that drift down, or one
/// still blob beside the solid (z).
const STRIPES: &str = r"
struct App { solid: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let solid = 1.0 - smoothstep(38.0, 40.0, distance(p, vec2<f32>(u_app.solid.x, 200.0)));
    let blob = 1.0 - smoothstep(10.0, 14.0, distance(p, vec2<f32>(255.0, 200.0)));
    let gas = mix(0.5 + 0.5 * sin(p.x * 0.2), blob, u_app.solid.z);
    let down = 400.0 * (1.0 - u_app.solid.z);
    return vec4<f32>(4.0 * gas * u_app.solid.y, 0.0, down * u_app.solid.y, solid);
}
";
const SIDE: f32 = 400.0;
const CELLS: usize = 200;
const KEY: &str = "stripes";

fn wait<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut f = std::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = f.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

fn device() -> &'static (wgpu::Device, wgpu::Queue) {
    static DEVICE: OnceLock<(wgpu::Device, wgpu::Queue)> = OnceLock::new();
    DEVICE.get_or_init(|| {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            wait(instance.request_adapter(&Default::default())).expect("a graphics device");
        wait(adapter.request_device(&Default::default())).expect("a device")
    })
}

fn half(bits: u16) -> f32 {
    let (sign, exp, man) = (
        bits >> 15,
        i32::from(bits >> 10 & 31),
        f32::from(bits & 1023),
    );
    let v = match exp {
        0 => man * 2f32.powi(-24),
        _ => (1.0 + man / 1024.0) * 2f32.powi(exp - 15),
    };
    if sign == 1 {
        -v
    } else {
        v
    }
}

/// The gas, its solid at `x`.
struct Air {
    gases: Gases,
    x: f32,
    frame: u32,
    blob: f32,
}

impl Air {
    /// Stirred and full of stripes, with `set` besides Freeze on pause.
    fn new(set: &[(&str, f32)]) -> Air {
        Air::full_of(0.0, set)
    }

    /// The same, but with one blob (1) for the stripes (0).
    fn full_of(blob: f32, set: &[(&str, f32)]) -> Air {
        let mut air = Air {
            gases: Gases::new(&device().0),
            x: 200.0,
            frame: 0,
            blob,
        };
        let own = [("freeze", 1.0), ("freeze_time", 0.2), ("freeze_thaw", 0.2)];
        for (name, v) in own.iter().chain(set) {
            assert!(air.gases.set(KEY, name, *v), "{name}");
        }
        air.run(15, 0.0, 1.0);
        air
    }

    /// `frames` more, the solid moving `by` design units in each.
    fn run(&mut self, frames: u32, by: f32, pour: f32) {
        let (device, queue) = device();
        for _ in 0..frames {
            self.x += by;
            self.frame += 1;
            let uniforms = [self.x, pour, self.blob, 0.0];
            let place = GasPlace {
                uniforms: uniforms.iter().flat_map(|v| v.to_le_bytes()).collect(),
                rect: [0.0, 0.0, SIDE, SIDE],
                ring: None,
                cells: CELLS as u32,
                body: Some([self.x, SIDE / 2.0, 40.0]),
                mm: 0.16,
                colour: false,
            };
            let t = f64::from(self.frame) / 60.0;
            self.gases
                .step(device, queue, KEY, STRIPES, &place, t)
                .expect("stepped");
        }
    }

    /// Each cell's gas and flow.
    fn cells(&self) -> Vec<[f32; 3]> {
        gas_of(&self.gases)
    }
}

/// Each cell's gas and flow.
fn gas_of(gases: &Gases) -> Vec<[f32; 3]> {
    let all = texels(gases.read(KEY).expect("stepped"));
    all.iter().map(|c| [c[0], c[1], c[2]]).collect()
}

/// A grid read back.
fn texels(texture: &wgpu::Texture) -> Vec<[f32; 4]> {
    let (device, queue) = device();
    let row = (texture.width() * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let back = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &back,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    back.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the gas back"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("done");
    let bytes = back.slice(..).get_mapped_range().expect("mapped");
    bytes
        .chunks(row as usize)
        .flat_map(|r| r[..texture.width() as usize * 8].chunks(8))
        .map(|c| [0, 2, 4, 6].map(|k| half(u16::from_le_bytes([c[k], c[k + 1]]))))
        .collect()
}

/// The mean of `f` over the cells whose middles `near` (their place, design units) holds for.
fn mean(cells: &[[f32; 3]], near: impl Fn(f32, f32) -> bool, f: impl Fn([f32; 3]) -> f32) -> f32 {
    let size = SIDE / CELLS as f32;
    let at = |i: usize| {
        (
            ((i % CELLS) as f32 + 0.5) * size,
            ((i / CELLS) as f32 + 0.5) * size,
        )
    };
    let held = (0..cells.len()).filter(|&i| near(at(i).0, at(i).1));
    let (sum, n) = held.fold((0.0, 0), |(s, n), i| (s + f(cells[i]), n + 1));
    sum / n as f32
}

/// How much the gas differs between `a` and `b` where `near` holds.
fn change(a: &[[f32; 3]], b: &[[f32; 3]], near: impl Fn(f32, f32) -> bool) -> f32 {
    let both: Vec<[f32; 3]> = a
        .iter()
        .zip(b)
        .map(|(a, b)| [(a[0] - b[0]).abs(), 0.0, 0.0])
        .collect();
    mean(&both, near, |c| c[0])
}

const ALL: fn(f32, f32) -> bool = |_, _| true;
fn speed(c: [f32; 3]) -> f32 {
    c[1].hypot(c[2])
}

#[test]
fn a_paused_gas_freezes_as_it_is_and_drifts_on_with_the_switch_off() {
    let later = |on: f32| {
        let mut a = Air::new(&[("freeze", on)]);
        a.gases.pause(KEY, true);
        a.run(20, 0.0, 0.0);
        let then = a.cells();
        a.run(60, 0.0, 0.0);
        let now = a.cells();
        (
            change(&then, &now, ALL),
            mean(&now, ALL, speed),
            mean(&then, ALL, |c| c[0]),
        )
    };
    let (moved, speed, gas) = later(1.0);
    assert!(gas > 0.1, "there is gas: {gas}");
    assert!(
        moved < 0.002 * gas && speed < 1.0,
        "{moved} of {gas}, {speed}"
    );
    let (moved, speed, _) = later(0.0);
    assert!(
        moved > 0.1 * gas && speed > 5.0,
        "{moved} of {gas}, {speed}"
    );
}

#[test]
fn honey_closes_behind_the_solid_and_goes_back_the_way_it_came() {
    for by in [2.0, 8.0, 20.0] {
        let mut a = Air::new(&[]);
        a.gases.pause(KEY, true);
        a.run(20, 0.0, 0.0);
        let before = a.cells();
        let n = (80.0 / by) as u32;
        a.run(n, by, 0.0);
        let there = a.cells();
        // (The solid has gone from 200 to 280.)
        let left = |x: f32, y: f32| (x - 200.0).hypot(y - 200.0) < 36.0 && x < 230.0;
        let gas = |c: &[[f32; 3]], near: &dyn Fn(f32, f32) -> bool| mean(c, near, |c| c[0]);
        let (behind, all) = (gas(&there, &left), gas(&before, &ALL));
        assert!(
            behind > 0.5 * all,
            "{by} a frame: {behind} where it was, {all} all over"
        );
        let far = |x: f32, y: f32| x < 60.0 || !(60.0..340.0).contains(&y);
        let close = |x: f32, y: f32| (x - 280.0).hypot(y - 200.0) < 60.0 && x > 280.0;
        let (still, moved) = (change(&before, &there, far), change(&before, &there, close));
        assert!(
            still < 0.35 * moved,
            "{by} a frame: far off {still}, beside it {moved}"
        );
        // So thick a flow has no swing of its own: taken back, the swirls are as they were.
        a.run(n, -by, 0.0);
        let back = change(&before, &a.cells(), close);
        assert!(back < 0.4 * moved, "{by} a frame: {back} of {moved}");
        // Let go, it stays as it is.
        let then = a.cells();
        a.run(60, 0.0, 0.0);
        let crept = change(&then, &a.cells(), ALL);
        assert!(crept < 0.01 * all, "{crept} of {all}");
    }
}

#[test]
fn frozen_gas_left_alone_takes_no_steps_and_thaws_into_a_gas() {
    let mut a = Air::new(&[]);
    a.gases.pause(KEY, true);
    a.run(40, 0.0, 0.0);
    let steps = a.gases.status();
    a.run(30, 0.0, 0.0);
    assert_eq!(a.gases.status(), steps, "at rest");
    a.gases.pause(KEY, false);
    a.run(30, 0.0, 1.0);
    assert_ne!(a.gases.status(), steps);
    let now = a.cells();
    assert!(mean(&now, ALL, speed) > 5.0, "it flows again");
    assert!(now.iter().flatten().all(|v| v.is_finite()));
}

/// Olex 2027-01-01: "It still lags even when paused". A swipe that moved the solid took two steps and more a
/// frame since a sealed gas is stepped in parts.
#[test]
fn a_frozen_gas_takes_one_step_a_frame_however_fast_its_solid_goes() {
    let mut a = Air::new(&[("wave", 1e9)]);
    a.gases.pause(KEY, true);
    a.run(20, 0.0, 0.0);
    // "Gas stripes: 200×200 cells, 12 steps of ..."
    let steps = |a: &Air| -> usize {
        let status = a.gases.status();
        let before = status.split(" steps of").next().expect("steps");
        let last = before.rsplit(' ').next().expect("a number");
        last.parse().expect("a number")
    };
    let before = steps(&a);
    for k in 0..8 {
        a.run(1, if k % 2 == 0 { 60.0 } else { -60.0 }, 0.0);
    }
    assert_eq!(steps(&a) - before, 8);
}

/// (The gas next to a moving solid was lost step by step, and a fast one swallowed all in its way.)
#[test]
fn what_is_in_the_solids_way_goes_round_it_however_fast_it_goes() {
    for by in [2.0, 8.0, 16.0] {
        let mut a = Air::full_of(1.0, &[]);
        a.gases.pause(KEY, true);
        a.run(20, 0.0, 0.0);
        let gas = |a: &Air| mean(&a.cells(), ALL, |c| c[0]);
        let had = gas(&a);
        a.run((80.0 / by) as u32, by, 0.0);
        let has = gas(&a);
        assert!(
            (0.6..1.3).contains(&(has / had)),
            "{by} a frame: {had} {has}"
        );
    }
}

/// (A solid that packed the air let it burst as the gas thawed: it blew everything off the screen.)
#[test]
fn what_was_stirred_to_and_fro_thaws_without_a_burst() {
    let vinyl = [("compressible", 1.0), ("wave", 500.0), ("freeze_thaw", 0.8)];
    let mut a = Air::new(&vinyl);
    a.gases.pause(KEY, true);
    a.run(20, 0.0, 0.0);
    for k in 0..6 {
        a.run(10, if k % 2 == 0 { 8.0 } else { -8.0 }, 0.0);
    }
    let gas = |a: &Air| mean(&a.cells(), ALL, |c| c[0]);
    let had = gas(&a);
    a.gases.pause(KEY, false);
    for k in 0..6 {
        a.run(10, if k % 2 == 0 { 8.0 } else { -8.0 }, 0.0);
    }
    let has = gas(&a);
    assert!(has > 0.7 * had, "{had} {has}");
}

/// (They died down as the gas thickened: a paused record went on blowing for a second.)
#[test]
fn the_jets_stop_as_soon_as_the_solid_is_paused() {
    // (Jets are as strong round any solid, and this one is under a quarter of a record: 80 for its size. At
    // 80, the flow they leave behind is so hard that the amount of gas isn't kept to 2 % as it freezes.)
    let jets = [("jet_count", 24.0), ("jet_power", 17.0), ("jet_gas", 200.0)];
    let mut a = Air::full_of(1.0, &jets);
    a.gases.set(KEY, "freeze_time", 1.5);
    let gas = |a: &Air| mean(&a.cells(), ALL, |c| c[0]);
    let first = gas(&a);
    a.run(20, 0.0, 0.0);
    let blown = gas(&a);
    a.gases.pause(KEY, true);
    a.run(20, 0.0, 0.0);
    let paused = gas(&a);
    a.gases.pause(KEY, false);
    a.run(60, 0.0, 0.0);
    let on = gas(&a);
    assert!(blown > 2.0 * first, "they blow: {first} {blown}");
    assert!(
        paused < 1.02 * blown,
        "paused, they don't: {blown} {paused}"
    );
    assert!(on > 1.5 * paused, "and again: {paused} {on}");
}

/// (Olex: "if it's very cold honey, only close surroundings would really move, and if its hot honey almost
/// whole bucket would swoosh a little"; "paused viscosity is actually what controls that effect". Above 10,000
/// it changed nothing.)
#[test]
fn the_thicker_the_frozen_gas_the_less_of_it_a_solid_stirs() {
    let stirred = |nu: f32, by: f32| {
        let mut a = Air::full_of(1.0, &[("freeze_nu", nu)]);
        a.gases.pause(KEY, true);
        a.run(20, 0.0, 0.0);
        let gas = |a: &Air| mean(&a.cells(), ALL, |c| c[0]);
        let had = gas(&a);
        a.run((48.0 / by) as u32, by, 0.0);
        // The flow 80 design units off the solid's edge, a share of the solid's.
        let far = |a: &Air| {
            let ring = |x: f32, y: f32| ((x - a.x).hypot(y - 200.0) - 120.0).abs() < 4.0;
            mean(&a.cells(), ring, speed) / (60.0 * by)
        };
        let (going, kept) = (far(&a), gas(&a) / had);
        assert!(
            (0.6..1.3).contains(&kept),
            "{nu}, {by} a frame: {kept} of the gas"
        );
        a.run(6, 0.0, 0.0);
        (going, far(&a))
    };
    for by in [4.0, 16.0] {
        let [hot, cold, coldest] = [10.0, 1e5, 1e8].map(|nu| stirred(nu, by));
        let all = format!("{by} a frame: {hot:?} {cold:?} {coldest:?}");
        assert!(cold.0 > 1.3 * coldest.0, "{all}");
        assert!(hot.1 > 0.01 && cold.1 < 0.01 && coldest.1 < 0.01, "{all}");
    }
}

/// (At rest the gas's time stood still, and the jets' place round the rim was divided by it: not a number
/// ever after, so no jet blew again. Olex 2027-01-01: "Gas just disappeared and does not show even after app
/// force restart".)
#[test]
fn the_jets_blow_again_after_a_long_pause() {
    let mut a = Air::full_of(
        1.0,
        &[("jet_count", 24.0), ("jet_power", 80.0), ("jet_gas", 200.0)],
    );
    a.gases.pause(KEY, true);
    a.run(120, 0.0, 0.0);
    a.gases.pause(KEY, false);
    a.run(30, 0.0, 0.0);
    let gas = |a: &Air| mean(&a.cells(), ALL, |c| c[0]);
    let before = gas(&a);
    a.run(60, 0.0, 0.0);
    let after = gas(&a);
    assert!(after > 1.2 * before, "{before} {after}");
}

/// A solid on its own, without an app's source, in air that may hold jets.
struct Record {
    gases: Gases,
    x: f32,
    frame: u32,
    paused: bool,
    cells: u32,
    radius: f32,
}

/// Cells across where only the steps count.
const COARSE: u32 = 50;
const SOURCE_OF_ITS_OWN: &str = "";

impl Record {
    fn new(set: &[(&str, f32)]) -> Record {
        let mut r = Record {
            gases: Gases::new(&device().0),
            x: 200.0,
            frame: 0,
            paused: false,
            cells: CELLS as u32,
            radius: 60.0,
        };
        let own = [("jet_count", 12.0), ("jet_power", 80.0), ("jet_life", 20.0)];
        for (name, v) in own.iter().chain(set) {
            assert!(r.gases.set(KEY, name, *v), "{name}");
        }
        r
    }

    fn place(&self) -> GasPlace {
        GasPlace {
            uniforms: Vec::new(),
            rect: [0.0, 0.0, SIDE, SIDE],
            ring: None,
            cells: self.cells,
            body: Some([self.x, SIDE / 2.0, self.radius]),
            mm: 0.16,
            colour: false,
        }
    }

    fn run(&mut self, frames: u32) {
        let (device, queue) = device();
        for _ in 0..frames {
            self.frame += 1;
            self.gases.pause(KEY, self.paused);
            let t = f64::from(self.frame) / 60.0;
            self.gases
                .step(device, queue, KEY, SOURCE_OF_ITS_OWN, &self.place(), t)
                .expect("stepped");
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("done");
        }
    }

    fn wakes(&self) -> bool {
        self.gases.needs(KEY, SOURCE_OF_ITS_OWN, &self.place()).step
    }

    /// Runs on until it needs no more steps: after how many frames.
    fn rests_after(&mut self, most: u32) -> u32 {
        (0..most)
            .find(|_| {
                self.run(1);
                !self.wakes()
            })
            .unwrap_or_else(|| panic!("still awake after {most} frames"))
    }

    fn cells(&self) -> Vec<[f32; 3]> {
        gas_of(&self.gases)
    }

    fn steps(&self) -> usize {
        let status = self.gases.status();
        let before = status.split(" steps of").next().expect("steps");
        let last = before.rsplit(' ').next().expect("a number");
        last.parse().expect("a number")
    }
}

#[test]
fn a_gas_says_when_it_needs_a_step_frozen_or_faded() {
    for (freeze, least) in [(1.0, 30), (0.0, 60)] {
        let mut r = Record::new(&[
            ("freeze", freeze),
            ("freeze_time", 0.2),
            ("ink_fade", 0.2),
            ("note_lows", 100.0),
        ]);
        r.cells = COARSE;
        assert!(r.wakes(), "before its first step");
        r.run(40);
        assert!(r.wakes(), "jets blow");
        assert!(r.gases.needs(KEY, SOURCE_OF_ITS_OWN, &r.place()).music);
        r.paused = true;
        r.run(1);
        assert!(!r.gases.needs(KEY, SOURCE_OF_ITS_OWN, &r.place()).music);
        let after = r.rests_after(240);
        assert!(
            after > least,
            "freeze {freeze}: at rest after {after} frames"
        );
        // Anything that touches it wakes it, and it comes to rest again.
        r.x += 1.0;
        assert!(r.wakes(), "its solid moved");
        r.rests_after(240);
        r.gases.set(KEY, "swirl", 1.0);
        assert!(r.wakes(), "a setting changed");
        r.rests_after(240);
        r.gases.set(KEY, "swirl", 1.0);
        r.gases.pause(KEY, true);
        assert!(!r.wakes(), "told the same again");
        r.paused = false;
        r.gases.pause(KEY, false);
        assert!(r.wakes(), "it goes on");
        r.run(60);
        assert!(r.wakes(), "its jets blow again");
    }
}

#[test]
fn a_gas_keeps_its_levels_steps_a_second() {
    for (rate, wanted) in [(60.0, 60), (30.0, 30), (24.0, 24), (120.0, 60)] {
        let mut r = Record::new(&[("jet_count", 0.0)]);
        r.cells = COARSE;
        r.gases.rate(KEY, rate, 60.0);
        r.run(60);
        assert!(r.steps().abs_diff(wanted) <= 1, "{rate}: {}", r.steps());
    }
}

/// How coloured the gas is right of and left of the solid: red and blue there, by the share coloured.
fn sides(r: &Record) -> Option<[[f32; 2]; 2]> {
    let cells = texels(r.gases.colour(KEY)?);
    let side = |right: bool| {
        let near = (0..cells.len()).filter(|i| {
            let (x, y) = (
                (i % CELLS) as f32 * 2.0 - 200.0,
                (i / CELLS) as f32 * 2.0 - 200.0,
            );
            y.abs() < 25.0 && (62.0..85.0).contains(&x.abs()) && (x > 0.0) == right
        });
        near.fold([0.0; 2], |s, i| {
            let c = cells[i];
            [s[0] + c[0] * c[3], s[1] + c[2] * c[3]]
        })
    };
    Some([side(true), side(false)])
}

#[test]
fn jets_take_the_colours_of_the_picture_on_the_solid_as_it_turns() {
    let (device, queue) = device();
    // Red on its right half, blue on its left.
    let rgba: Vec<u8> = (0..64u32)
        .flat_map(|i| {
            if i % 8 > 3 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        })
        .collect();
    let blown = |turned: f32, cover: f32| {
        let mut r = Record::new(&[("cover_colour", cover)]);
        r.gases.picture(device, queue, KEY, Some(([8, 8], &rgba)));
        r.gases.turn(KEY, turned);
        r.run(30);
        sides(&r)
    };
    let [right, left] = blown(0.0, 100.0).expect("coloured");
    assert!(
        right[0] > 10.0 * right[1] && left[1] > 10.0 * left[0],
        "{right:?} {left:?}"
    );
    let [right, left] = blown(std::f32::consts::PI, 100.0).expect("coloured");
    assert!(
        right[1] > 10.0 * right[0] && left[0] > 10.0 * left[1],
        "turned: {right:?} {left:?}"
    );
    assert!(blown(0.0, 0.0).is_none(), "off, it carries no colour");
}

#[test]
fn a_solid_without_a_source_holds_no_gas() {
    let mut r = Record::new(&[]);
    r.run(40);
    let cells = r.cells();
    let out = |x: f32, y: f32| (x - 200.0).hypot(y - 200.0);
    let inside = mean(&cells, |x, y| out(x, y) < 50.0, |c| c[0]);
    let round = mean(&cells, |x, y| (62.0..90.0).contains(&out(x, y)), |c| c[0]);
    assert!(
        round > 0.02 && inside < 0.01 * round,
        "{inside} in it, {round} round it"
    );
}

/// Olex's record is twice as big on the phone's first page, and its jets were too.
#[test]
fn a_jet_is_as_strong_and_as_deep_on_the_screen_however_big_its_solid_is() {
    let blown = |radius: f32| {
        // (All the way round alike: one jet's width would grow with the rim.)
        let mut r = Record::new(&[
            ("jet_count", 8.0),
            ("jet_width", 90.0),
            ("jet_sway", 0.0),
            ("jet_rise", 1.0),
            ("wave", 500.0),
        ]);
        r.radius = radius;
        r.run(6);
        let cells = r.cells();
        let out = |x: f32, y: f32| (x - 200.0).hypot(y - 200.0) - radius;
        let near = |x: f32, y: f32| (2.0..24.0).contains(&out(x, y));
        let around = |f: fn([f32; 3]) -> f32| mean(&cells, near, f);
        (around(|c| c[0]), around(speed))
    };
    let ((gas, fast), (big_gas, big_fast)) = (blown(50.0), blown(110.0));
    assert!((0.8..1.25).contains(&(big_gas / gas)), "{gas} {big_gas}");
    assert!(
        (0.8..1.25).contains(&(big_fast / fast)),
        "{fast} {big_fast}"
    );
}

#[test]
fn the_light_falls_to_its_share_with_the_pause_and_comes_back() {
    // All the light there is as it pauses, once it has, and after it has gone on.
    let paused = |set: &[(&str, f32)]| {
        let light = |r: &Record| {
            let lit = r.gases.light(KEY).map(texels).unwrap_or_default();
            lit.iter().map(|c| c[0] + c[1] + c[2]).sum::<f32>()
        };
        let own = [("freeze_time", 0.3), ("glow_speed", 0.0)];
        let mut r = Record::new(&[&own[..], set].concat());
        r.cells = COARSE;
        r.run(30);
        r.paused = true;
        r.run(1);
        let before = light(&r);
        r.run(24);
        let now = light(&r);
        r.paused = false;
        r.run(60);
        [before, now, light(&r)]
    };
    for freeze in [("freeze", 1.0), ("freeze", 0.0)] {
        let lamp = [freeze, ("rim_light", 20.0), ("glow_liquid", 0.0)];
        let glow = [freeze, ("rim_light", 0.0), ("glow_liquid", 1.0)];
        for light in [lamp, glow] {
            let [_, left, back] = paused(&light);
            let [_, all, same] = paused(&[&light[..], &[("pause_glow", 100.0)]].concat());
            // (0.73 on the screen is half the light, and as much as 0.73 of it where it is faint.)
            let share = left / all;
            assert!((0.45..0.74).contains(&share), "{light:?}: {left} of {all}");
            assert!((back / same - 1.0).abs() < 0.02, "back: {back} {same}");
            let [lit, out, _] = paused(&[&light[..], &[("pause_glow", 0.0)]].concat());
            assert!(lit > 0.0 && out == 0.0, "all gone: {lit} {out}");
        }
    }
}
