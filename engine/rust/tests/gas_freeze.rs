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
fn the_solid_shoves_frozen_gas_near_it_along_and_leaves_the_rest() {
    let mut a = Air::new(&[]);
    a.gases.pause(KEY, true);
    a.run(20, 0.0, 0.0);
    let before = a.cells();
    a.run(10, 8.0, 0.0);
    let shoved = a.cells();
    // (The solid has gone from 200 to 280; its reach is 19 units.)
    let far = |x: f32, y: f32| x < 60.0 || !(60.0..340.0).contains(&y);
    let close = |x: f32, y: f32| (x - 280.0).hypot(y - 200.0) < 60.0 && x > 280.0;
    let (still, moved) = (
        change(&before, &shoved, far),
        change(&before, &shoved, close),
    );
    assert!(still < 0.1 * moved, "far off {still}, beside it {moved}");
    let front = |x: f32, y: f32| (y - 200.0).abs() < 8.0 && (322.0..340.0).contains(&x);
    let [had, has] = [&before, &shoved].map(|c| mean(c, front, |c| c[0]));
    assert!(has > 1.2 * had, "it gathers in front of it: {had} {has}");
    // It stays the way it was pushed.
    a.run(60, 0.0, 0.0);
    let left = a.cells();
    let crept = change(&shoved, &left, ALL);
    assert!(crept < 0.1 * change(&before, &shoved, ALL), "{crept}");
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

/// (The gas next to a moving solid was lost step by step, and a fast one swallowed all in its way.)
#[test]
fn what_is_in_the_solids_way_is_pushed_on_however_fast_it_goes() {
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

#[test]
fn the_solid_slides_through_and_drags_nothing_along_its_sides() {
    let mut a = Air::new(&[]);
    a.gases.pause(KEY, true);
    a.run(20, 0.0, 0.0);
    a.run(5, 8.0, 0.0);
    let x = a.x;
    let now = a.cells();
    let side = |px: f32, py: f32| (px - x).abs() < 4.0 && (244.0..250.0).contains(&py);
    let front = |px: f32, py: f32| (py - 200.0).abs() < 4.0 && (x + 44.0..x + 50.0).contains(&px);
    let behind = |px: f32, py: f32| (py - 200.0).abs() < 4.0 && (x - 50.0..x - 44.0).contains(&px);
    let [side, front, behind] = [&side as &dyn Fn(f32, f32) -> bool, &front, &behind]
        .map(|near| mean(&now, near, |c| c[1].abs()));
    assert!(
        side < 0.3 * front && behind < 0.3 * front,
        "front {front}, side {side}, behind {behind}"
    );
}

/// (Shoving packed the air too: it burst as the gas thawed and blew everything off the screen.)
#[test]
fn what_was_shoved_to_and_fro_thaws_without_a_burst() {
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
