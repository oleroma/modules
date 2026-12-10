//! The fluid on the graphics card (`engine::gpu`) on a real device: gas poured round a disc
//! spreads out from it, the grid stays finite, swirl never adds energy, and a squeezable flow
//! packs the gas. Run with `--features gpu-test` (on Linux
//! without a graphics card, Mesa's lavapipe: `VK_ICD_FILENAMES=.../lvp_icd.json`). Gated here, not
//! in Cargo.toml: the apps' copy of the engine (engine/sync.sh) has no tests/ folder.
#![cfg(feature = "gpu-test")]

use engine::gpu::{Effects, Fluid, Step};

/// The app's part: no uniforms of its own; gas and an outward push in a band round a disc of
/// radius 20 at (50, 50), which is a wall.
const SOURCE: &str = r#"
struct App { unused: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - vec2<f32>(50.0, 50.0);
    let r = length(q);
    let solid = 1.0 - smoothstep(19.0, 20.0, r);
    let band = exp(-max(r - 20.0, 0.0) / 2.0) * step(20.0, r);
    return vec4<f32>(band * 5.0, q / max(r, 1e-4) * band * 400.0, solid);
}
"#;

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster(instance.request_adapter(&Default::default()))
        .expect("a graphics device (on Linux without one, Mesa's lavapipe)");
    pollster(adapter.request_device(&Default::default())).expect("a device")
}

fn pollster<F: std::future::Future>(f: F) -> F::Output {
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

fn half(bits: u16) -> f32 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1f);
    let man = f32::from(bits & 0x3ff);
    match exp {
        0 => sign * man * 2f32.powi(-24),
        31 if man == 0.0 => sign * f32::INFINITY,
        31 => f32::NAN,
        _ => sign * (1.0 + man / 1024.0) * 2f32.powi(exp - 15),
    }
}

/// The read grid's density, row by row.
fn densities(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<Vec<f32>> {
    cells(device, queue, tex)
        .into_iter()
        .map(|row| row.into_iter().map(|c| c[0]).collect())
        .collect()
}

/// The read grid's cells (density, flow x and y, spin), row by row.
fn cells(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<Vec<[f32; 4]>> {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 8).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        tex.size(),
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buf.slice(..).get_mapped_range().expect("mapped");
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| {
                    let at = (y * row + x * 8) as usize;
                    [0, 1, 2, 3]
                        .map(|k| half(u16::from_le_bytes([data[at + 2 * k], data[at + 2 * k + 1]])))
                })
                .collect()
        })
        .collect()
}

#[test]
fn gas_poured_round_a_disc_spreads_out_from_it() {
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let step = Step {
        uniforms: vec![0; 16],
        rect: [0.0, 0.0, 100.0, 100.0],
        ring: Some([18.0, 50.0]),
        cells: 128,
        rate: 60.0,
        swirl: 4.0,
        fade: 0.3,
        drag: 0.1,
    };
    let mut t = 0.0;
    while t < 1.5 {
        fluid
            .step(&device, &queue, "test", SOURCE, &step, t)
            .expect("the shader compiles");
        t += 1.0 / 60.0;
    }
    let grid = densities(&device, &queue, fluid.read("test").expect("stepped"));
    let rows = grid.len();
    let band = |rs: std::ops::Range<usize>| {
        let cells: Vec<f32> = grid[rs].iter().flatten().copied().collect();
        cells.iter().sum::<f32>() / cells.len() as f32
    };
    assert!(grid.iter().flatten().all(|d| d.is_finite() && *d >= 0.0));
    let near = band(rows / 8..rows / 4);
    let middle = band(rows / 3..rows / 2);
    assert!(near > 0.05, "gas by the rim: {near}");
    assert!(middle > 0.001, "gas carried outward: {middle}");
    assert!(fluid.status().contains("128×"), "{}", fluid.status());
}

/// The app's part for the next tests: its uniform's x turns the push on (1) or off (0). Gas
/// everywhere, a little; and a push round in circles (`y` 1) or in to the middle (`y` 0) of a
/// 100 × 100 box.
const STIR: &str = r#"
struct App { on: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - vec2<f32>(50.0, 50.0);
    let r = max(length(q), 1e-4);
    let round = vec2<f32>(-q.y, q.x) / r;
    let inward = -q / r * smoothstep(5.0, 15.0, r);
    let push = mix(inward, round, u_app.on.y) * 300.0 * u_app.on.x * exp(-r / 30.0);
    return vec4<f32>(0.2 * u_app.on.z, push, 0.0);
}
"#;

fn app(on: f32, round: f32, gas: f32) -> Vec<u8> {
    [on, round, gas, 0.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn boxed(uniforms: Vec<u8>, swirl: f32) -> Step {
    Step {
        uniforms,
        rect: [0.0, 0.0, 100.0, 100.0],
        ring: None,
        cells: 64,
        rate: 60.0,
        swirl,
        fade: 0.0,
        drag: 0.0,
    }
}

/// The box with drag 1 a second, so the steady stir's energy stays bounded (without drag the stir
/// draws gas in through the open edges ever faster).
fn dragged(uniforms: Vec<u8>) -> Step {
    Step {
        drag: 1.0,
        ..boxed(uniforms, 0.0)
    }
}

/// The flow's energy: the sum of its speed squared.
fn energy(grid: &[Vec<[f32; 4]>]) -> f64 {
    grid.iter()
        .flatten()
        .map(|c| f64::from(c[1] * c[1] + c[2] * c[2]))
        .sum()
}

#[test]
fn swirl_never_adds_energy_the_gas_wasnt_given() {
    // Swirl far past what Wall ever asks: before, eddies fed themselves until the speed cap and
    // the healing caught them.
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects::default();
    let mut t = 0.0;
    let dt = 1.0 / 60.0;
    while t < 0.5 {
        let s = boxed(app(1.0, 1.0, 0.0), 200.0);
        fluid
            .step_with(&device, &queue, "swirl", STIR, &s, &e, t)
            .unwrap();
        t += dt;
    }
    let mut last = f64::INFINITY;
    for i in 0..120 {
        let s = boxed(app(0.0, 1.0, 0.0), 200.0);
        fluid
            .step_with(&device, &queue, "swirl", STIR, &s, &e, t)
            .unwrap();
        t += dt;
        let grid = cells(&device, &queue, fluid.read("swirl").unwrap());
        assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
        let now = energy(&grid);
        assert!(now > 0.0, "the stir left the flow moving");
        // Half floats round each cell's speed to about a part in a thousand.
        assert!(
            now <= last * 1.005,
            "step {i}: energy grew from {last} to {now}"
        );
        last = now;
    }
}

#[test]
fn a_squeezable_flow_packs_the_gas_where_it_converges() {
    let (device, queue) = device();
    let peak = |squeeze: f32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            squeeze,
            ..Effects::default()
        };
        let mut t = 0.0;
        while t < 10.0 {
            let s = dragged(app(1.0, 0.0, 1.0));
            fluid
                .step_with(&device, &queue, "squeeze", STIR, &s, &e, t)
                .unwrap();
            t += 1.0 / 60.0;
        }
        let grid = densities(&device, &queue, fluid.read("squeeze").unwrap());
        assert!(grid.iter().flatten().all(|d| d.is_finite() && *d >= 0.0));
        grid.iter().flatten().fold(0f32, |a, b| a.max(*b))
    };
    let stiff = peak(0.0);
    let soft = peak(1.0);
    assert!(soft > stiff * 1.05, "packed {soft}, unsqueezable {stiff}");
}

#[test]
fn a_squeezed_gas_pushes_back_and_never_runs_away() {
    // Build 41: squeezing let the gas pile up without end until its numbers ran out and it died.
    // Then the gas was packed by the flow's divergence read across two cells, which misses a
    // chequered packing the pressure can't see: it grew unresisted into a white blob. Now the gas
    // packs by exactly what the pressure pushes back on.
    let (device, queue) = device();
    for squeeze in [0.3, 1.0] {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            squeeze,
            ..Effects::default()
        };
        let mut t = 0.0;
        while t < 30.0 {
            let s = dragged(app(1.0, 0.0, 1.0));
            fluid
                .step_with(&device, &queue, "hold", STIR, &s, &e, t)
                .unwrap();
            t += 1.0 / 60.0;
        }
        let grid = cells(&device, &queue, fluid.read("hold").unwrap());
        assert!(
            grid.iter().flatten().flatten().all(|v| v.is_finite()),
            "squeeze {squeeze}"
        );
        let most = grid.iter().flatten().fold(0f32, |a, c| a.max(c[0]));
        // Gas comes in at 0.2 a second over 30 s (6 unpacked): unresisted it packs past any bound.
        assert!(most < 50.0, "squeeze {squeeze}: gas packed to {most}");
    }
}

/// The app's part for the moving solid: a still solid disc of radius 10 at its uniform's (x, y),
/// no gas, no push.
const DISC: &str = r#"
struct App { at: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let solid = 1.0 - smoothstep(9.0, 10.0, length(p - u_app.at.xy));
    return vec4<f32>(0.0, 0.0, 0.0, solid);
}
"#;

/// A 100 × 100 box with its corner at `x`, and the disc at its middle.
fn disc_box(x: f32) -> Step {
    let uniforms = [x + 50.0, 50.0, 0.0, 0.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    Step {
        rect: [x, 0.0, 100.0, 100.0],
        ..boxed(uniforms, 0.0)
    }
}

/// The flow (design units a second) in the read grid's cell at design point (x, y) of the box
/// whose corner is at `corner`.
fn flow_at(grid: &[Vec<[f32; 4]>], corner: f32, x: f32, y: f32) -> [f32; 2] {
    let n = grid[0].len() as f32;
    let c = grid[(y / 100.0 * n) as usize][((x - corner) / 100.0 * n) as usize];
    [c[1], c[2]]
}

/// The grid's flow (cells a second) at its cell (x, y) in design units from its corner.
fn flow_in(grid: &[Vec<[f32; 4]>], x: f32, y: f32) -> [f32; 2] {
    flow_at(grid, 0.0, x, y)
}

/// The fastest flow in the grid, design units a second.
fn fastest(grid: &[Vec<[f32; 4]>]) -> f32 {
    grid.iter()
        .flatten()
        .fold(0f32, |a, c| a.max((c[1] * c[1] + c[2] * c[2]).sqrt()))
}

#[test]
fn a_solid_speeding_up_sloshes_the_gas_back_and_it_settles() {
    // Wall: the record slides between pages, and the gas round it rode along as if glued to it.
    // Then it was a wall sweeping through the gas at the swipe's full speed, many cells a step,
    // and the gas waved without end. Now the gas feels the record speed up and slow down, as a
    // liquid in a moving box: it lags, flows round the record, and settles.
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        inertia: 1.0,
        ..Effects::default()
    };
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let mut x = 0.0f32;
    let step = |fluid: &mut Fluid, x: f32, t: f64| {
        let s = Step {
            drag: 1.0,
            ..disc_box(x)
        };
        fluid
            .step_with(&device, &queue, "slide", DISC, &s, &e, t)
            .unwrap();
    };
    for _ in 0..10 {
        step(&mut fluid, x, t);
        t += dt;
    }
    // Speeding up to 30 units a second over a sixth of a second.
    for i in 1..=10 {
        x += 30.0 * i as f32 / 10.0 * dt as f32;
        step(&mut fluid, x, t);
        t += dt;
    }
    let grid = cells(&device, &queue, fluid.read("slide").unwrap());
    // Through the grid the gas lags back (−x), round the disc and far from it.
    let far = flow_in(&grid, 50.0, 90.0);
    assert!(far[0] < -5.0, "far {far:?}");
    let pushed = fastest(&grid);
    // Then sliding on steadily: no more push, and drag settles it.
    for _ in 0..120 {
        x += 30.0 * dt as f32;
        step(&mut fluid, x, t);
        t += dt;
    }
    let grid = cells(&device, &queue, fluid.read("slide").unwrap());
    assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
    let left = fastest(&grid);
    assert!(left < pushed / 3.0, "left {left}, pushed {pushed}");
}

#[test]
fn a_swipe_far_faster_than_the_gas_can_follow_stays_calm() {
    // A page swipe: the record crosses 20 boxes' widths in a third of a second and back.
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        inertia: 1.0,
        ..Effects::default()
    };
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let mut swiped = 0.0;
    for i in 0..160 {
        let phase = (i as f32 * dt as f32 / 0.33).min(2.0);
        let x = 2000.0 * (std::f32::consts::PI * phase).sin().abs();
        let s = Step {
            drag: 1.0,
            ..disc_box(x)
        };
        fluid
            .step_with(&device, &queue, "swipe", DISC, &s, &e, t)
            .unwrap();
        t += dt;
        if i == 40 {
            swiped = fastest(&cells(&device, &queue, fluid.read("swipe").unwrap()));
        }
    }
    let grid = cells(&device, &queue, fluid.read("swipe").unwrap());
    assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
    // Pushed at most half a cell a step faster each step, it sloshes, and then settles: two
    // seconds of drag at 1 a second leave well under half.
    let most = fastest(&grid);
    assert!(
        swiped > 0.0 && most < swiped / 2.0,
        "fastest {most}, after the swipe {swiped}"
    );
}

#[test]
fn a_still_grid_round_a_still_solid_stays_still() {
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let mut t = 0.0;
    for _ in 0..30 {
        fluid
            .step_with(
                &device,
                &queue,
                "still",
                DISC,
                &disc_box(0.0),
                &Effects::default(),
                t,
            )
            .unwrap();
        t += 1.0 / 60.0;
    }
    let grid = cells(&device, &queue, fluid.read("still").unwrap());
    assert!(grid
        .iter()
        .flatten()
        .all(|c| c[1].abs() + c[2].abs() < 1e-3));
}

#[test]
fn a_spinning_solid_drags_the_gas_round() {
    // Wall: the record spins, and its rim now drags the gas round with it by grip.
    let (device, queue) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        spin: 3.0,
        grip: 20.0,
        ..Effects::default()
    };
    let mut t = 0.0;
    for _ in 0..60 {
        fluid
            .step_with(&device, &queue, "spin", DISC, &disc_box(0.0), &e, t)
            .unwrap();
        t += 1.0 / 60.0;
    }
    let grid = cells(&device, &queue, fluid.read("spin").unwrap());
    // Clockwise on a screen whose y runs down: along the rim, right of the disc the gas moves down
    // (+y), left of it up.
    let right = flow_at(&grid, 0.0, 60.2, 50.0);
    let left = flow_at(&grid, 0.0, 39.8, 50.0);
    assert!(right[1] > 3.0, "right {right:?}");
    assert!(left[1] < -3.0, "left {left:?}");
}
