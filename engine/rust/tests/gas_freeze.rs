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
        let (device, queue) = device();
        let texture = self.gases.read(KEY).expect("stepped");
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
            .flat_map(|r| r[..CELLS * 8].chunks(8))
            .map(|c| [0, 2, 4].map(|k| half(u16::from_le_bytes([c[k], c[k + 1]]))))
            .collect()
    }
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
    let jets = [("jet_count", 24.0), ("jet_power", 80.0), ("jet_gas", 200.0)];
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
