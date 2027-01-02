//! A gas's light (`gpu::light`, `host::lights`), on this computer's graphics device.
#![cfg(feature = "gpu-test")]

use engine::host::gas::{GasPlace, Gases};
use std::sync::OnceLock;

/// The solid in the middle of the air, a thick cloud held right of it.
const CLOUD: &str = r"
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let solid = 1.0 - smoothstep(38.0, 40.0, distance(p, vec2<f32>(200.0, 200.0)));
    let cloud = 1.0 - smoothstep(16.0, 20.0, distance(p, vec2<f32>(280.0, 200.0)));
    return vec4<f32>(20.0 * cloud, 0.0, 0.0, solid);
}
";
/// The same solid in gas as thick everywhere.
const EVEN: &str = r"
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let solid = 1.0 - smoothstep(38.0, 40.0, distance(p, vec2<f32>(200.0, 200.0)));
    return vec4<f32>(20.0, 0.0, 0.0, solid);
}
";
/// The same solid, and all through the air a trace of red gas.
const TRACE: &str = r"
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let solid = 1.0 - smoothstep(38.0, 40.0, distance(p, vec2<f32>(200.0, 200.0)));
    return vec4<f32>(0.001, 0.0, 0.0, solid);
}
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}
";
/// The solid alone.
const AIR: &str = r"
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - smoothstep(38.0, 40.0, distance(p, vec2<f32>(200.0, 200.0))));
}
";
const SIDE: f32 = 400.0;
const KEY: &str = "cloud";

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

/// What the gas sends to the eye, rgb a cell.
struct Shown {
    size: [u32; 2],
    rgb: Vec<[f32; 3]>,
}

impl Shown {
    /// The light of the cell at (x, y), design units.
    fn cell(&self, x: f32, y: f32) -> f32 {
        let [w, h] = self.size;
        let (cx, cy) = ((x / SIDE * w as f32) as u32, (y / SIDE * h as f32) as u32);
        self.rgb[(cy * w + cx) as usize].iter().sum::<f32>() / 3.0
    }

    /// The mean light round (x, y), design units.
    fn at(&self, x: f32, y: f32) -> f32 {
        let [w, h] = self.size.map(|n| n as f32);
        let near = |i: usize| {
            let (cx, cy) = (i as u32 % self.size[0], i as u32 / self.size[0]);
            let (px, py) = ((cx as f32 + 0.5) / w * SIDE, (cy as f32 + 0.5) / h * SIDE);
            (px - x).hypot(py - y) < 6.0
        };
        let lit: Vec<f32> = (0..self.rgb.len())
            .filter(|&i| near(i))
            .map(|i| self.rgb[i].iter().sum::<f32>() / 3.0)
            .collect();
        lit.iter().sum::<f32>() / lit.len() as f32
    }
}

/// The light after a third of a second, on `cells` cells across, a white lamp shining evenly all round
/// but for `set`, and no glow.
fn shown(cells: u32, set: &[(&str, f32)]) -> Option<Shown> {
    lit(CLOUD, cells, set)
}

fn lit(source: &str, cells: u32, set: &[(&str, f32)]) -> Option<Shown> {
    let (device, queue) = device();
    let mut gases = Gases::new(device);
    let even = [
        ("rim_light", 200.0),
        ("rim_vivid", 0.0),
        ("rim_reach", 300.0),
        ("rim_through", 5.0),
        ("rim_dust", 5.0),
        ("rim_scatter", 0.0),
        ("rim_relief", 0.0),
        ("glow_liquid", 0.0),
    ];
    for (name, v) in even.iter().chain(set) {
        assert!(gases.set(KEY, name, *v), "{name}");
    }
    let place = GasPlace {
        uniforms: vec![0; 16],
        rect: [0.0, 0.0, SIDE, SIDE],
        ring: None,
        cells,
        body: Some([SIDE / 2.0, SIDE / 2.0, 40.0]),
        mm: 0.16,
        colour: source.contains("gas_colour"),
    };
    for frame in 0..20 {
        let t = f64::from(frame) / 60.0;
        gases
            .step(device, queue, KEY, source, &place, t)
            .expect("stepped");
    }
    gases.light(KEY).map(read)
}

/// What picture `texture` holds.
fn read(texture: &wgpu::Texture) -> Shown {
    let (device, queue) = device();
    let size = [texture.width(), texture.height()];
    let row = (size[0] * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let back = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * size[1]),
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
        .map_async(wgpu::MapMode::Read, |r| r.expect("the light back"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("done");
    let bytes = back.slice(..).get_mapped_range().expect("mapped");
    let rgb = bytes
        .chunks(row as usize)
        .flat_map(|r| r[..size[0] as usize * 8].chunks(8))
        .map(|c| [0, 2, 4].map(|k| half(u16::from_le_bytes([c[k], c[k + 1]]))))
        .collect();
    Shown { size, rgb }
}

#[test]
fn a_gas_has_no_light_until_its_lamp_or_its_glow_is_on() {
    let dark = [("rim_light", 0.0)];
    assert!(shown(100, &dark).is_none());
    assert!(shown(100, &[]).is_some());
    let glow = shown(100, &[dark[0], ("glow_liquid", 0.5)]).expect("glows");
    assert!(glow.at(280.0, 200.0) > 0.15 && glow.at(120.0, 200.0) < 0.01);
}

#[test]
fn gas_as_thick_all_round_shows_no_line_at_the_solids_edge() {
    let set = [
        ("rim_relief", 20.0),
        ("rim_through", 300.0),
        ("glow_liquid", 0.3),
    ];
    for cells in [100, 200, 300] {
        let s = lit(EVEN, cells, &set).expect("lit");
        let cell = SIDE / cells as f32;
        // Down the middle, from a cell under the edge outward (the solid's radius is 40).
        let along: Vec<f32> = (-1..10)
            .map(|k| s.cell(200.0, 240.0 + (k as f32 + 0.5) * cell))
            .collect();
        let steps = along.windows(2).map(|w| (w[1] / w[0] - 1.0).abs());
        let most = steps.fold(0.0, f32::max);
        assert!(most < 0.06, "{cells} cells: {along:?}");
    }
}

#[test]
fn the_picture_goes_on_under_the_solids_edge() {
    for cells in [100, 300] {
        let s = shown(cells, &[("glow_liquid", 0.5)]).expect("lit");
        let cell = SIDE / cells as f32;
        for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
            let at = |r: f32| s.cell(200.0 + r * x, 200.0 + r * y);
            let (under, out) = (at(40.0 - cell), at(40.0 + 0.5 * cell));
            assert!((under / out - 1.0).abs() < 0.1, "{cells}: {under} {out}");
        }
    }
}

#[test]
fn a_trace_of_coloured_gas_leaves_the_dust_its_colour() {
    let s = lit(TRACE, 200, &[]).expect("lit");
    let [r, g, b] = s.rgb[(100 * 200 + 40) as usize];
    assert!(r > 0.01 && g > 0.9 * r && b > 0.9 * r, "white: {r} {g} {b}");
}

#[test]
fn the_lamp_shows_at_the_edge_as_wide_as_asked_without_gas() {
    // (0.16 mm a design unit: 2 mm is 12.5 of them.)
    let light = |mm| {
        let set = [("rim_dust", 0.0), ("rim_edge", mm)];
        let s = lit(AIR, 200, &set).expect("lit");
        [41.0, 53.0, 90.0].map(|r| s.cell(200.0, 200.0 + r))
    };
    assert_eq!(light(0.0), [0.0; 3]);
    let [edge, half, far] = light(2.0);
    assert!(
        edge > 0.6 && half < 0.6 * edge && far < 0.02,
        "{edge} {half} {far}"
    );
}

#[test]
fn fast_gas_glows_brighter_by_speed_and_thick_gas_by_depth() {
    const WIND: &str = r"
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let cloud = 1.0 - smoothstep(16.0, 20.0, distance(p, vec2<f32>(280.0, 200.0)));
    return vec4<f32>(4.0 * cloud, 60000.0 * cloud, 0.0, 0.0);
}
";
    let glow = |set: &[(&str, f32)]| {
        let own = [
            ("rim_light", 0.0),
            ("glow_liquid", 0.2),
            ("glow_depth", 0.0),
        ];
        lit(WIND, 200, &[&own, set].concat())
            .expect("glows")
            .at(290.0, 200.0)
    };
    let (even, fast, deep) = (
        glow(&[]),
        glow(&[("glow_speed", 2.0)]),
        glow(&[("glow_depth", 1.0)]),
    );
    assert!(fast > 1.3 * even, "by speed: {even} {fast}");
    assert!((deep / even - 1.0).abs() > 0.05, "by depth: {even} {deep}");
}

#[test]
fn a_cloud_is_lit_on_the_lamps_side_and_throws_a_shadow() {
    let s = shown(200, &[]).expect("lit");
    let (cloud, dust) = (s.at(268.0, 200.0), s.at(132.0, 200.0));
    assert!(cloud > 3.0 * dust, "thick gas shows more: {cloud} {dust}");
    let (behind, clear) = (s.at(340.0, 200.0), s.at(60.0, 200.0));
    assert!(clear > 0.01, "the beams show in the dust: {clear}");
    assert!(behind < 0.3 * clear, "its shadow: {behind} {clear}");
}

#[test]
fn reach_keeps_the_light_near_the_edge() {
    // (0.16 mm a design unit: 4 mm is 25 of them.)
    let light = |mm| {
        let s = shown(200, &[("rim_reach", mm)]).expect("lit");
        [s.at(200.0, 250.0), s.at(200.0, 380.0)]
    };
    let ([close, far], [close_all, far_all]) = (light(4.0), light(300.0));
    assert!(close > 0.7 * close_all, "at the edge: {close} {close_all}");
    assert!(far < 0.1 * far_all, "far from it: {far} {far_all}");
    let [_, between] = light(30.0);
    assert!(between > 2.0 * far && between < far_all);
}

#[test]
fn patches_light_the_rim_unevenly() {
    let round = |set: &[(&str, f32)]| {
        let s = shown(200, set).expect("lit");
        let at = |k: i32| (k as f32 * 15.0).to_radians().sin_cos();
        // (Not where the cloud is.)
        let lit = (3..=21)
            .map(at)
            .map(|(y, x)| s.at(200.0 + 60.0 * x, 200.0 + 60.0 * y));
        lit.fold((f32::MAX, 0.0), |a: (f32, f32), b| (a.0.min(b), a.1.max(b)))
    };
    let (least, most) = round(&[]);
    assert!(most < 1.2 * least, "even: {least} {most}");
    let (least, most) = round(&[("rim_uneven", 100.0), ("rim_patch", 8.0)]);
    assert!(most > 3.0 * least, "patches: {least} {most}");
}

/// How far from the solid's edge the rim light is half as bright as beside it, every 5 degrees where the
/// cloud isn't.
fn edge(set: &[(&str, f32)]) -> Vec<f32> {
    let falloff = [("rim_reach", 6.0)];
    let s = shown(200, &[&falloff, set].concat()).expect("lit");
    let ways = (9..=63).map(|k| (k as f32 * 5.0).to_radians().sin_cos());
    ways.map(|(y, x)| {
        let at = |out: f32| s.at(200.0 + (47.0 + out) * x, 200.0 + (47.0 + out) * y);
        let half = 0.5 * at(0.0);
        (0..60)
            .map(|k| 2.0 * k as f32)
            .find(|out| at(*out) < half)
            .unwrap_or(120.0)
    })
    .collect()
}

#[test]
fn the_light_reaches_further_in_some_places_smoothly() {
    let spread = |e: &[f32]| {
        let f = |a: (f32, f32), b: &f32| (a.0.min(*b), a.1.max(*b));
        e.iter().fold((f32::MAX, 0.0), f)
    };
    let (near, far) = spread(&edge(&[]));
    assert!(far <= near + 4.0, "a clean ring: {near} {far}");
    let bumps = [("rim_uneven", 100.0), ("rim_patch", 8.0)];
    let bumpy = edge(&bumps);
    let (near, far) = spread(&bumpy);
    assert!(far > 1.8 * near, "bulges: {near} {far}");
    // Bigger patches, a smoother line.
    let step = |e: &[f32]| e.windows(2).map(|w| (w[0] - w[1]).abs()).sum::<f32>();
    let big = edge(&[&bumps[..], &[("rim_patch", 30.0)]].concat());
    assert!(step(&big) < 0.7 * step(&bumpy));
}

#[test]
fn a_cloud_is_bright_toward_the_lamp_and_dark_behind() {
    // (Light that gets through nearly all of it, so that only its depth tells the sides apart.)
    let sides = |depth| {
        let s = shown(200, &[("rim_through", 300.0), ("rim_relief", depth)]).expect("lit");
        [s.at(262.0, 200.0), s.at(298.0, 200.0)]
    };
    let ([near, far], [near_deep, far_deep]) = (sides(0.0), sides(6.0));
    assert!(
        near_deep > 1.2 * near,
        "toward the lamp: {near} {near_deep}"
    );
    assert!(far_deep < 0.7 * far, "behind: {far} {far_deep}");
}

#[test]
fn light_passed_on_inside_the_gas_fills_the_shadow() {
    let shadow = |inside| {
        shown(200, &[("rim_scatter", inside)])
            .expect("lit")
            .at(340.0, 200.0)
    };
    let (none, some, most) = (shadow(0.0), shadow(60.0), shadow(95.0));
    assert!(some > 1.3 * none && most > some, "{none} {some} {most}");
    let lit = shown(200, &[("rim_scatter", 98.0)]).expect("lit");
    assert!(lit.rgb.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
}

#[test]
fn the_light_is_as_bright_whatever_the_gass_grid() {
    let set = [("rim_scatter", 85.0)];
    let [coarse, fine] = [100, 300].map(|n| shown(n, &set).expect("lit"));
    for (x, y) in [(132.0, 200.0), (200.0, 300.0), (60.0, 60.0), (340.0, 200.0)] {
        let (a, b) = (coarse.at(x, y), fine.at(x, y));
        assert!((a / b - 1.0).abs() < 0.15, "at {x}, {y}: {a} {b}");
    }
}

#[test]
fn the_bloom_spills_over_the_solid_and_costs_nothing_when_off() {
    let (device, queue) = device();
    let mut gases = Gases::new(device);
    let place = GasPlace {
        uniforms: vec![0; 16],
        rect: [0.0, 0.0, SIDE, SIDE],
        ring: None,
        cells: 100,
        body: Some([SIDE / 2.0, SIDE / 2.0, 40.0]),
        mm: 0.16,
        colour: false,
    };
    let mut step = |bloom: f32, t: f64| {
        for (name, v) in [("glow_liquid", 1.0), ("gas_bloom", bloom)] {
            assert!(gases.set(KEY, name, v));
        }
        gases.tint(KEY, &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        gases
            .step(device, queue, KEY, CLOUD, &place, t)
            .expect("stepped");
        gases.bloom(KEY).map(read)
    };
    assert!((0..10).all(|k| step(0.0, f64::from(k) / 60.0).is_none()));
    let s = step(100.0, 11.0 / 60.0).expect("blooms");
    // (The cloud is right of the solid, whose own edge is at 240.)
    let (on, far) = (s.cell(232.0, 200.0), s.cell(40.0, 200.0));
    assert!(on > 0.01 && far < 0.1 * on, "{on} {far}");
    let [r, g, b] = s.rgb[(s.size[1] / 2 * s.size[0] + s.size[0] * 7 / 10) as usize];
    assert!(b < 0.5 * r.max(g), "in the gas's colours: {r} {g} {b}");
}

#[test]
fn variety_parts_the_colours_the_gas_was_given() {
    let (device, queue) = device();
    let share = |variety: f32| {
        let mut gases = Gases::new(device);
        for (name, v) in [
            ("glow_liquid", 0.5),
            ("gas_variety", variety),
            ("gas_variety_size", 8.0),
        ] {
            assert!(gases.set(KEY, name, v));
        }
        gases.tint(KEY, &[[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        let place = GasPlace {
            uniforms: vec![0; 16],
            rect: [0.0, 0.0, SIDE, SIDE],
            ring: None,
            cells: 100,
            body: None,
            mm: 0.16,
            colour: false,
        };
        for k in 0..3 {
            let t = f64::from(k) / 60.0;
            gases
                .step(device, queue, KEY, EVEN, &place, t)
                .expect("stepped");
        }
        let s = gases.light(KEY).map(read).expect("glows");
        let of = |ours: fn(&[f32; 3]) -> bool| {
            s.rgb.iter().filter(|c| ours(c)).count() as f32 / s.rgb.len() as f32
        };
        [of(|c| c[0] > 2.0 * c[2]), of(|c| c[2] > 2.0 * c[0])]
    };
    let [red, blue] = share(0.0);
    assert!(red == blue || red + blue == 1.0, "one blend: {red} {blue}");
    let [red, blue] = share(100.0);
    assert!(red > 0.15 && blue > 0.15, "some of each: {red} {blue}");
}
