//! The fluid on the graphics card (`engine::gpu`) on a real device, and the liquid on it
//! (`engine::gpu::liquid`, at the end): gas poured round a disc
//! spreads out from it, the grid stays finite, swirl never adds energy, and a squeezable flow
//! packs the gas and keeps it bounded. Run with `--features gpu-test` (on Linux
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

/// One test on the graphics card at a time: each makes its own device and grids, and run side by
/// side they ran a laptop card (8 GB) out of memory. Held for as long as the test runs.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn device() -> (
    wgpu::Device,
    wgpu::Queue,
    std::sync::MutexGuard<'static, ()>,
) {
    let turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    // WGPU_POWER_PREF=low or high picks a laptop's built-in or its own graphics card.
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
        ..Default::default()
    };
    let adapter = pollster(instance.request_adapter(&options))
        .expect("a graphics device (on Linux without one, Mesa's lavapipe)");
    let timed = engine::gpu::clock::timed(&adapter);
    let (device, queue) = pollster(adapter.request_device(&timed)).expect("a device");
    (device, queue, turn)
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
    let row = (w * 16).div_ceil(256) * 256;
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
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let step = Step {
        uniforms: vec![0; 16],
        rect: [0.0, 0.0, 100.0, 100.0],
        ring: Some([18.0, 50.0]),
        cells: 128,
        swirl: 4.0,
        fade: 0.3,
        drag: 0.1,
        body: None,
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
        swirl,
        fade: 0.0,
        drag: 0.0,
        body: None,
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
    let (device, queue, _turn) = device();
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
    let (device, queue, _turn) = device();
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
    // is as thick as its pressure packs it, and the pressure pushes back on itself.
    let (device, queue, _turn) = device();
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

/// A still 200 × 100 box of air, and the disc (radius 10) at (x, 50) moving through it.
fn disc_at(x: f32) -> Step {
    let uniforms = [x, 50.0, 0.0, 0.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    Step {
        rect: [0.0, 0.0, 200.0, 100.0],
        body: Some([x, 50.0, 10.0]),
        ..boxed(uniforms, 0.0)
    }
}

/// The flow (design units a second) in the read grid's cell at design point (x, y) of a box
/// `width` across from 0.
fn flow_at(grid: &[Vec<[f32; 4]>], width: f32, x: f32, y: f32) -> [f32; 2] {
    let n = grid[0].len() as f32;
    let c = grid[(y / width * n) as usize][(x / width * n) as usize];
    [c[1], c[2]]
}

#[test]
fn a_moving_solid_pushes_the_gas_aside() {
    // Wall: the record slides between pages. The air stays put; the record moves through it and
    // shoves it.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects::default();
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    // Still for a moment, then sliding right at 30 units a second, from 50 to 75.
    for i in 0..60 {
        let x = 50.0 + if i < 10 { 0.0 } else { (i - 10) as f32 * 0.5 };
        fluid
            .step_with(&device, &queue, "slide", DISC, &disc_at(x), &e, t)
            .unwrap();
        t += dt;
    }
    let grid = cells(&device, &queue, fluid.read("slide").unwrap());
    assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
    // Just ahead of the disc the gas is pushed on, behind it drawn after; far off it barely moves.
    let ahead = flow_at(&grid, 200.0, 88.0, 50.0);
    let behind = flow_at(&grid, 200.0, 62.0, 50.0);
    let far = flow_at(&grid, 200.0, 75.0, 95.0);
    assert!(ahead[0] > 5.0, "ahead {ahead:?}");
    assert!(behind[0] > 5.0, "behind {behind:?}");
    assert!(
        far[0].abs() < ahead[0] / 3.0,
        "far {far:?}, ahead {ahead:?}"
    );
}

#[test]
fn still_air_round_a_still_solid_stays_still() {
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let mut t = 0.0;
    for _ in 0..30 {
        fluid
            .step_with(
                &device,
                &queue,
                "still",
                DISC,
                &disc_at(100.0),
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
    // Wall: the record spins, and its rim drags the gas round with it by grip.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        spin: 3.0,
        grip: 20.0,
        ..Effects::default()
    };
    let mut t = 0.0;
    for _ in 0..60 {
        fluid
            .step_with(&device, &queue, "spin", DISC, &disc_at(100.0), &e, t)
            .unwrap();
        t += 1.0 / 60.0;
    }
    let grid = cells(&device, &queue, fluid.read("spin").unwrap());
    // Clockwise on a screen whose y runs down: along the rim, right of the disc the gas moves down
    // (+y), left of it up.
    let right = flow_at(&grid, 200.0, 110.4, 50.0);
    let left = flow_at(&grid, 200.0, 89.6, 50.0);
    assert!(right[1] > 3.0, "right {right:?}");
    assert!(left[1] < -3.0, "left {left:?}");
}

/// The fastest flow in the grid, design units a second.
fn fastest(grid: &[Vec<[f32; 4]>]) -> f32 {
    grid.iter()
        .flatten()
        .fold(0f32, |a, c| a.max((c[1] * c[1] + c[2] * c[2]).sqrt()))
}

/// Vinyl's record: a solid disc of diameter `d` at (x, y), gas and an outward push from its rim.
const RECORD: &str = r#"
struct App { at: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - u_app.at.xy;
    let r = length(q);
    let rim = u_app.at.z * 0.5;
    let solid = 1.0 - smoothstep(rim - 2.0, rim, r);
    let band = exp(-max(r - rim, 0.0) / 20.0) * step(rim, r);
    return vec4<f32>(band * 2.0, q / max(r, 1e-4) * band * 300.0, solid);
}
"#;

/// Vinyl's screen, design units.
const SCREEN: [f32; 2] = [1272.0, 2800.0];

/// Where the record is at page `page` of Vinyl's home screen: centre and diameter.
fn record_place(page: f32) -> [f32; 3] {
    let big = 1.0 - page.clamp(0.0, 1.0);
    let beyond = (page - 1.0).max(0.0);
    [
        636.0 - 560.0 * big - beyond * 1.8 * 1272.0,
        754.0 - 400.0 * big,
        1112.0 + 1218.0 * big,
    ]
}

/// The record at page `page`, in the screen's still air.
fn record(page: f32) -> Step {
    let [x, y, d] = record_place(page);
    let uniforms = [x, y, d, 0.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    Step {
        uniforms,
        rect: [0.0, 0.0, SCREEN[0], SCREEN[1]],
        ring: None,
        cells: 96,
        swirl: 4.0,
        fade: 0.6,
        drag: 0.1,
        body: Some([x, y, d / 2.0]),
    }
}

/// All the gas in the screen's cells between design x `x0` and `x1`, y `y0` and `y1`.
fn gas_in(grid: &[Vec<[f32; 4]>], x: [f32; 2], y: [f32; 2]) -> f32 {
    let cell = SCREEN[0] / grid[0].len() as f32;
    let span = |a: [f32; 2]| (a[0] / cell) as usize..(a[1] / cell) as usize;
    span(y)
        .flat_map(|j| span(x).map(move |i| (j, i)))
        .map(|(j, i)| grid[j][i][0])
        .sum()
}

#[test]
fn the_record_swiped_between_pages_leaves_its_gas_behind_and_it_settles() {
    // Builds 43 to 46: the gas's grid was a ring glued to the record, moved and stretched with it
    // every frame and the gas traced back through that, and the gas waved and pulsed. Now the grid
    // is the still air: the record moves through it, its old gas stays where it was and fades,
    // and the flow it stirred settles.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        grip: 2.0,
        ..Effects::default()
    };
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let run = |fluid: &mut Fluid, page: f32, t: f64| {
        fluid
            .step_with(&device, &queue, "record", RECORD, &record(page), &e, t)
            .unwrap();
    };
    // On page 1 (the small record, centred) for 2 s, so gas builds round its rim.
    for _ in 0..120 {
        run(&mut fluid, 1.0, t);
        t += dt;
    }
    let calm = fastest(&cells(&device, &queue, fluid.read("record").unwrap()));
    // Off the small record's rim, down and right, where the big record on page 0 doesn't reach.
    let (gx, gy) = ([1000.0, 1100.0], [1150.0, 1250.0]);
    let before = gas_in(
        &cells(&device, &queue, fluid.read("record").unwrap()),
        gx,
        gy,
    );
    // Swiped to page 0 in 0.3 s.
    for i in 0..=18 {
        let f = i as f32 / 18.0;
        run(&mut fluid, 1.0 - f * f * (3.0 - 2.0 * f), t);
        t += dt;
    }
    let swiped = fastest(&cells(&device, &queue, fluid.read("record").unwrap()));
    let mut settled = Vec::new();
    for k in 0..120 {
        run(&mut fluid, 0.0, t);
        t += dt;
        if k % 30 == 29 {
            settled.push(fastest(&cells(
                &device,
                &queue,
                fluid.read("record").unwrap(),
            )));
        }
    }
    let grid = cells(&device, &queue, fluid.read("record").unwrap());
    assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
    // The old gas is still there 2 s on, only faded (0.6 a second: e^-1.5 ≈ 0.2 of it is left),
    // not swept off with the record.
    let after = gas_in(&grid, gx, gy);
    assert!(before > 1.0, "before {before}");
    assert!(after > 0.1 * before, "gas {before} then {after}");
    // The record's rim moves at most about 6 000 units a second: the gas it pushes goes no
    // faster than about twice that, and settles towards the calm flow.
    assert!(swiped < 2.0 * 6_000.0, "swiped {swiped}, calm {calm}");
    assert!(
        settled.windows(2).all(|w| w[1] <= w[0] * 1.05) && settled[3] < swiped / 3.0,
        "swiped {swiped}, then {settled:?}, calm {calm}"
    );
}

/// Vinyl's record at rest on page 0 (the big one), shooting gas out of its rim in narrow jets.
const JETS: &str = r#"
struct App { at: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let radius = u_app.at.z * 0.5;
    let q = (p - u_app.at.xy) / radius;
    let r = length(q);
    let solid = 1.0 - smoothstep(0.97, 0.995, r);
    let dir = q / max(r, 1e-4);
    let jet = pow(max(sin(atan2(dir.y, dir.x) * 40.0), 0.0), 4.0);
    let band = exp(-max(r - 1.0, 0.0) / 0.035) * smoothstep(0.985, 1.0, r);
    return vec4<f32>(band * (0.05 + jet) * 7.0, dir * band * jet * radius * 40.0, solid);
}
"#;

/// The most gas in any cell, and all of it.
fn most_and_all(grid: &[Vec<f32>]) -> (f32, f32) {
    let most = grid.iter().flatten().fold(0f32, |a, b| a.max(*b));
    (most, grid.iter().flatten().sum())
}

#[test]
fn squeezable_gas_shot_from_a_record_stays_as_thick_as_its_pressure_packs_it() {
    let (device, queue, _turn) = device();
    let film = |squeeze: f32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            squeeze,
            grip: 2.0,
            ..Effects::default()
        };
        let s = Step {
            cells: 192,
            fade: 0.65,
            ..record(0.0)
        };
        let mut out = Vec::new();
        for i in 0..360 {
            fluid
                .step_with(&device, &queue, "jets", JETS, &s, &e, f64::from(i) / 60.0)
                .unwrap();
            if i % 30 == 29 {
                let grid = densities(&device, &queue, fluid.read("jets").unwrap());
                assert!(grid.iter().flatten().all(|d| d.is_finite() && *d >= 0.0));
                out.push(most_and_all(&grid));
            }
        }
        out
    };
    // The gas was packed step by step, by how far each step's pressure stood above the pressure
    // carried along. Every error in the carrying was kept for good: where jets met, the gas grew
    // by a third a step into white blobs ten times as thick as the unsqueezable gas, while its
    // pressure (which alone pushes back) stood still. Now the gas is as thick as its pressure
    // packs it: the jets' pressure packs it by half at most.
    let stiff = film(0.0);
    let soft = film(1.0);
    let thickest = stiff.iter().fold(0f32, |a, b| a.max(b.0));
    for (k, (most, all)) in soft.iter().enumerate() {
        assert!(
            *most < 2.0 * thickest,
            "at {} s the squeezed gas is {most} thick, unsqueezable {thickest}",
            (k + 1) as f32 / 2.0
        );
        assert!(
            *all > 0.3 * stiff[k].1,
            "gas {all}, unsqueezable {}",
            stiff[k].1
        );
    }
}

/// Vinyl's record, gas made evenly everywhere (1 a second), and jets pushing out of its rim.
const EVEN: &str = r#"
struct App { at: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - u_app.at.xy;
    let r = length(q);
    let rim = u_app.at.z * 0.5;
    let solid = 1.0 - smoothstep(rim - 2.0, rim, r);
    let band = exp(-max(r - rim, 0.0) / 20.0) * step(rim, r);
    let jet = pow(max(sin(atan2(q.y, q.x) * 12.0), 0.0), 4.0);
    return vec4<f32>(1.0, q / max(r, 1e-4) * band * jet * 3000.0, solid);
}
"#;

#[test]
fn unsqueezable_gas_stirred_and_swiped_never_packs_anywhere() {
    // Olex on build 49: at no squeeze the gas still looked squeezed. Gas made evenly everywhere
    // and fading 1 a second is at most 1 thick unsqueezed (1 − e^−t): stirred by the jets and the
    // record swiped through it, no cell may grow thicker than that.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        grip: 2.0,
        ..Effects::default()
    };
    for k in 0..200 {
        let page = if k < 160 {
            1.0
        } else {
            1.0 - ((k - 160) as f32 / 20.0).min(1.0)
        };
        let s = Step {
            cells: 192,
            fade: 1.0,
            ..record(page)
        };
        fluid
            .step_with(&device, &queue, "even", EVEN, &s, &e, f64::from(k) / 60.0)
            .unwrap();
    }
    let grid = densities(&device, &queue, fluid.read("even").unwrap());
    let (most, _) = most_and_all(&grid);
    let full = 1.0 - (-200.0f32 / 60.0).exp();
    // The stiffest fluid still gives a little (its waves cross ten cells a step).
    assert!(most < full * 1.02, "{most}, unsqueezed at most {full}");
}

#[test]
fn blurred_gas_only_spreads_and_never_grows() {
    // Vinyl's "Gas blur" at full made gas out of nothing: the blur was worked out where each
    // cell is, but added to the gas just carried in from elsewhere, so where a puff had moved on
    // it took gas away the cell no longer held, and the cut-off at 0 made it up: checkered white
    // blobs, the gas growing threefold in 4 s. Now the blur is of the gas being carried.
    let (device, queue, _turn) = device();
    let film = |spread: f32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            grip: 2.0,
            spread,
            ..Effects::default()
        };
        let s = Step {
            cells: 192,
            fade: 0.65,
            ..record(1.0)
        };
        for i in 0..240 {
            fluid
                .step_with(&device, &queue, "jets", JETS, &s, &e, f64::from(i) / 60.0)
                .unwrap();
        }
        most_and_all(&densities(&device, &queue, fluid.read("jets").unwrap()))
    };
    let sharp = film(0.0);
    // Vinyl's full blur: 0.0002 × the small record's diameter (1112) squared.
    let blurred = film(247.0);
    assert!(
        blurred.0 <= sharp.0,
        "thickest {} blurred, {} sharp",
        blurred.0,
        sharp.0
    );
    assert!(
        blurred.1 <= sharp.1 * 1.02,
        "all {} blurred, {} sharp",
        blurred.1,
        sharp.1
    );
}

/// The app's part for the next test: a puff poured at the middle of a 100 × 100 box while its
/// uniform's x is on, half of it coloured red.
const COLOURED_PUFF: &str = r#"
struct App { on: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - vec2<f32>(50.0, 50.0);
    return vec4<f32>(u_app.on.x * exp(-dot(q, q) / 50.0), 0.0, 0.0, 0.0);
}
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 0.5);
}
"#;

#[test]
fn gas_spreads_as_far_as_its_spread_says_on_any_grid() {
    // The review of 2026-12-22: the blur was one step of its own, held to a quarter of a cell's
    // area, so on a fine grid most of the Spread slider did nothing (Vinyl's own 1.7 mm² a second
    // among it), and how far a gas spread went by Detail. A puff blurred at D for a time t is
    // wider by 4 D t (its mean squared distance from its middle), whatever the cells.
    let (device, queue, _turn) = device();
    // How much wider half a second makes a puff, and how much gas it keeps.
    let widened = |spread: f32, cells: u32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            spread,
            colour: Some(0.0),
            ..Effects::default()
        };
        let read = |fluid: &Fluid| {
            let grid = densities(&device, &queue, fluid.read("puff").unwrap());
            let n = grid.len() as f32;
            let (mut all, mut far) = (0f32, 0f32);
            for (j, row) in grid.iter().enumerate() {
                for (i, d) in row.iter().enumerate() {
                    let at = |k: usize| (k as f32 + 0.5) * 100.0 / n - 50.0;
                    all += d;
                    far += d * (at(i) * at(i) + at(j) * at(j));
                }
            }
            (all, far / all)
        };
        let mut first = (0.0, 0.0);
        for k in 0..40 {
            let s = Step {
                cells,
                ..boxed(app(f32::from(u8::from(k < 10)), 0.0, 0.0), 0.0)
            };
            fluid
                .step_with(
                    &device,
                    &queue,
                    "puff",
                    COLOURED_PUFF,
                    &s,
                    &e,
                    f64::from(k) / 60.0,
                )
                .unwrap();
            if k == 9 {
                first = read(&fluid);
            }
        }
        let last = read(&fluid);
        (last.1 - first.1, last.0 / first.0)
    };
    for (spread, cells) in [(4.0, 64), (40.0, 64), (40.0, 192), (100.0, 192)] {
        let (wider, kept) = widened(spread, cells);
        let due = 4.0 * spread * 0.5;
        eprintln!("spread {spread} on {cells} cells: {wider} wider of {due}, {kept} kept");
        assert!(
            (wider / due - 1.0).abs() < 0.1,
            "spread {spread} on {cells} cells: {wider} wider, {due} due"
        );
        assert!((kept - 1.0).abs() < 0.02, "{kept} of the gas kept");
    }
}

#[test]
fn a_touch_of_backscatter_leaves_swirl_as_strong_as_it_was() {
    // The review of 2026-12-22: Backscatter kept what the small eddies took where Swirl reads
    // what the carry smoothed away, so any Backscatter at all changed how hard Swirl spins the
    // eddies up, and with no Turbulence Swirl could put nothing back at all.
    let (device, queue, _turn) = device();
    let film = |swirl: f32, turbulence: f32, backscatter: f32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            turbulence,
            backscatter,
            viscosity: 0.01,
            ..Effects::default()
        };
        let s = Step {
            cells: 96,
            swirl,
            ..record(1.0)
        };
        for i in 0..60 {
            fluid
                .step_with(&device, &queue, "touch", JETS, &s, &e, f64::from(i) / 60.0)
                .unwrap();
        }
        energy(&cells(&device, &queue, fluid.read("touch").unwrap()))
    };
    for turbulence in [0.0, 0.05] {
        let none = film(0.0, turbulence, 0.0);
        let swirl = film(20.0, turbulence, 0.0);
        let touched = film(20.0, turbulence, 1e-6);
        eprintln!("turbulence {turbulence}: {none} without swirl, {swirl} with, {touched} touched");
        let does = (swirl - none).abs();
        assert!(does > 0.02 * none, "swirl does something: {does}");
        assert!(
            (touched - swirl).abs() < 0.1 * does,
            "turbulence {turbulence}: {touched} with a touch of backscatter, {swirl} without"
        );
    }
}

/// Gas squeezed by `squeeze` comes out about as thick from frames that come unevenly as from even
/// ones.
///
/// Build 50 stepped every frame, each step as long as the frame. On the phone frames come unevenly
/// (a swipe draws at once, between screen refreshes), and a squeezable gas's pressure, held from
/// step to step as a push over a step, was read by a step a tenth as long as ten times too big: the
/// gas packed without bound and vanished. Frames here come 0.2 ms to 25 ms apart, the record swiped
/// meanwhile.
fn survives_uneven_frames(device: &wgpu::Device, queue: &wgpu::Queue, squeeze: f32) {
    let uneven = [0.0083, 0.0005, 0.0078, 0.001, 0.016, 0.0002, 0.025, 0.0083];
    let film = |gaps: &[f64]| {
        let mut fluid = Fluid::new(device);
        let e = Effects {
            grip: 2.0,
            squeeze,
            spread: 120.0,
            ..Effects::default()
        };
        let mut t = 0.0f64;
        for k in 0.. {
            if t >= 4.0 {
                break;
            }
            let page = if t < 2.0 {
                1.0
            } else {
                (1.0 - (t - 2.0) / 0.3).clamp(0.0, 1.0) as f32
            };
            let s = Step {
                cells: 192,
                fade: 0.65,
                ..record(page)
            };
            fluid
                .step_with(device, queue, "jets", JETS, &s, &e, t)
                .unwrap();
            t += gaps[k % gaps.len()];
        }
        densities(device, queue, fluid.read("jets").unwrap())
    };
    let grid = film(&uneven);
    assert!(grid.iter().flatten().all(|d| d.is_finite() && *d >= 0.0));
    let (most, all) = most_and_all(&grid);
    let (even_most, even_all) = most_and_all(&film(&[1.0 / 60.0]));
    assert!(
        most < 2.0 * even_most && all > 0.5 * even_all && all < 2.0 * even_all,
        "squeeze {squeeze}: thickest {most}, all {all}; at even frames {even_most}, {even_all}"
    );
}

#[test]
fn unsqueezable_gas_survives_frames_that_come_unevenly() {
    let (device, queue, _turn) = device();
    survives_uneven_frames(&device, &queue, 0.0);
}

#[test]
fn half_squeezed_gas_survives_frames_that_come_unevenly() {
    // Olex's PC, 2026-12-14: from engine 0.32.0 a squeeze about 0.3 ran away on one graphics card
    // and tipped over on another a ten-thousandth away; around it every squeeze must hold.
    let (device, queue, _turn) = device();
    survives_uneven_frames(&device, &queue, 0.3);
    // A processor standing in for a graphics card (CI's) never showed it, with that bug put back
    // (2026-12-24), so only a real card tries the squeezes round it.
    if device.adapter_info().device_type == wgpu::DeviceType::Cpu {
        return;
    }
    for squeeze in [0.29, 0.2999, 0.3001, 0.31] {
        survives_uneven_frames(&device, &queue, squeeze);
    }
}

#[test]
fn squeezable_gas_survives_frames_that_come_unevenly() {
    let (device, queue, _turn) = device();
    survives_uneven_frames(&device, &queue, 1.0);
}

/// How fine the flow is: its change from cell to cell against its speed (bigger for smaller
/// whirls), over the cells that move.
fn fineness(grid: &[Vec<[f32; 4]>]) -> f64 {
    let (mut change, mut speed) = (0.0f64, 0.0f64);
    for y in 0..grid.len() - 1 {
        for x in 0..grid[y].len() - 1 {
            let [_, u, v, _] = grid[y][x];
            let [_, ux, vx, _] = grid[y][x + 1];
            let [_, uy, vy, _] = grid[y + 1][x];
            change += f64::from(
                (ux - u).powi(2) + (vx - v).powi(2) + (uy - u).powi(2) + (vy - v).powi(2),
            );
            speed += f64::from(u * u + v * v);
        }
    }
    change / speed.max(1e-9)
}

#[test]
fn a_wider_swirl_size_rolls_the_gas_into_bigger_whirls() {
    // Swirl size, as the liquid's: the eddies swirl keeps spinning are this many cells wide, so
    // the jets curl up in bigger rolls, and the flow changes less from cell to cell.
    let (device, queue, _turn) = device();
    let film = |swirl_size: f32, swirl: f32| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            grip: 2.0,
            // Cells as design units (128 across the screen).
            swirl_size: swirl_size * SCREEN[0] / 128.0,
            ..Effects::default()
        };
        let s = Step {
            cells: 128,
            swirl,
            ..record(1.0)
        };
        for i in 0..180 {
            fluid
                .step_with(&device, &queue, "rolls", JETS, &s, &e, f64::from(i) / 60.0)
                .unwrap();
        }
        let grid = cells(&device, &queue, fluid.read("rolls").unwrap());
        assert!(grid.iter().flatten().flatten().all(|v| v.is_finite()));
        fineness(&grid)
    };
    let fine = film(1.0, 8.0);
    let wide = film(6.0, 8.0);
    assert!(wide < 0.8 * fine, "fineness {wide} at 6 cells, {fine} at 1");
}

/// The app's part for the next test: a puff of gas poured at the middle of a 100 × 100 box.
const PUFF: &str = r#"
struct App { unused: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p - vec2<f32>(50.0, 50.0);
    return vec4<f32>(20.0 * exp(-dot(q, q) / 50.0), 0.0, 0.0, 0.0);
}
"#;

/// Where the gas is, on average (design units).
fn middle_of(grid: &[Vec<f32>]) -> [f32; 2] {
    let n = grid.len() as f32;
    let (mut sum, mut x, mut y) = (0f32, 0f32, 0f32);
    for (j, row) in grid.iter().enumerate() {
        for (i, d) in row.iter().enumerate() {
            sum += d;
            x += d * (i as f32 + 0.5) * 100.0 / n;
            y += d * (j as f32 + 0.5) * 100.0 / n;
        }
    }
    [x / sum, y / sum]
}

#[test]
fn gas_rises_the_way_the_app_says_or_along_the_grid() {
    let (device, queue, _turn) = device();
    let rise = |way: Option<[f32; 2]>| {
        let mut fluid = Fluid::new(&device);
        let e = Effects {
            lift: 400.0,
            lift_way: way,
            ..Effects::default()
        };
        let mut t = 0.0;
        while t < 1.0 {
            fluid
                .step_with(
                    &device,
                    &queue,
                    "rise",
                    PUFF,
                    &dragged(app(0.0, 0.0, 0.0)),
                    &e,
                    t,
                )
                .unwrap();
            t += 1.0 / 60.0;
        }
        middle_of(&densities(&device, &queue, fluid.read("rise").unwrap()))
    };
    let along_y = rise(None);
    assert!(
        along_y[1] > 53.0 && (along_y[0] - 50.0).abs() < 1.0,
        "{along_y:?}"
    );
    let sideways = rise(Some([-1.0, 0.0]));
    assert!(
        sideways[0] < 47.0 && (sideways[1] - 50.0).abs() < 1.0,
        "{sideways:?}"
    );
    let flat = rise(Some([0.0, 0.0]));
    assert!(
        (flat[0] - 50.0).abs() < 0.5 && (flat[1] - 50.0).abs() < 0.5,
        "{flat:?}"
    );
}

/// The app's part for the colour tests: gas poured along the box's left and right edges, pushed
/// in toward the middle, coloured as the picture is where it is poured (the picture spans the
/// box). Uniform x: how much of the gas is coloured.
const TWO_COLOURS: &str = r#"
struct App { share: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let left = 1.0 - smoothstep(8.0, 12.0, p.x);
    let right = smoothstep(88.0, 92.0, p.x);
    let mid = 1.0 - smoothstep(10.0, 20.0, abs(p.y - 50.0));
    return vec4<f32>((left + right) * mid * 4.0, vec2<f32>(left - right, 0.0) * mid * 300.0, 0.0);
}
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(sim_picture(p / 100.0).rgb, u_app.share.x);
}
"#;

/// Two pixels side by side, red and blue: the picture the colour tests pour from.
const RED_BLUE: [u8; 8] = [255, 0, 0, 255, 0, 0, 255, 255];

fn coloured(fluid: &mut Fluid, device: &wgpu::Device, queue: &wgpu::Queue, share: f32, e: Effects) {
    let mut step = boxed(app(share, 0.0, 0.0), 0.0);
    step.fade = 0.2;
    step.drag = 1.0;
    let mut t = 0.0;
    while t < 2.0 {
        fluid
            .step_with(device, queue, "colour", TWO_COLOURS, &step, &e, t)
            .expect("the shader compiles");
        t += 1.0 / 60.0;
    }
}

/// The colour grid's cell at (x, y) of 64 × 64 over the 100 × 100 box.
fn hue_at(grid: &[Vec<[f32; 4]>], x: f32, y: f32) -> [f32; 4] {
    grid[(y / 100.0 * 64.0) as usize][(x / 100.0 * 64.0) as usize]
}

#[test]
fn a_gass_colour_stays_as_strong_as_the_gas_however_often_it_is_stepped() {
    // The colour rides in half floats, blurred in stages: had each one cut off what a half float can't
    // hold, the gas would have turned plain within seconds.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    fluid.picture(&device, &queue, "colour", Some(([2, 1], &RED_BLUE)));
    let e = Effects {
        colour: Some(3.0),
        spread: 2.0,
        ..Effects::default()
    };
    let mut step = boxed(app(1.0, 0.0, 0.0), 0.0);
    step.fade = 0.2;
    for k in 0..480 {
        fluid
            .step_with(
                &device,
                &queue,
                "colour",
                TWO_COLOURS,
                &step,
                &e,
                f64::from(k) / 240.0,
            )
            .expect("the shader compiles");
    }
    let gas = densities(&device, &queue, fluid.read("colour").unwrap());
    let hue = cells(&device, &queue, fluid.colour("colour").unwrap());
    let (mut all, mut tinted) = (0.0, 0.0);
    for (g, c) in gas.iter().flatten().zip(hue.iter().flatten()) {
        all += g;
        tinted += g * c[3];
    }
    // (All the gas is poured coloured; blurred further than its gas, a little colour is past where the gas is.)
    assert!(
        tinted / all > 0.95,
        "{tinted} of {all} gas is still coloured"
    );
}

#[test]
fn a_coloured_gass_step_stays_as_few_passes_as_it_was_made() {
    // Each pass is a walk over the grid's memory, and that is what a phone's frame waits for. This gas
    // took 42 before 0.79.0.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    fluid.picture(&device, &queue, "few", Some(([2, 1], &RED_BLUE)));
    let e = Effects {
        colour: Some(3.0),
        spread: 2.0,
        viscosity: 0.02,
        ..Effects::default()
    };
    let step = Step {
        cells: 424,
        ..boxed(app(1.0, 0.0, 0.0), 4.0)
    };
    fluid
        .step_with(&device, &queue, "few", TWO_COLOURS, &step, &e, 0.0)
        .expect("the shader compiles");
    let status = fluid.status();
    assert!(status.contains(" steps of 30 passes"), "{status}");
}

#[test]
fn a_thin_gass_friction_in_one_pass_is_what_its_sweeps_make_of_it() {
    // A fluid as thick everywhere has its friction solved in one pass, one with a thickness of its own in
    // five: made as thick everywhere, the second flows as the first does, round a wall too.
    let (device, queue, _turn) = device();
    let e = Effects {
        viscosity: 2.0,
        ..Effects::default()
    };
    let run = |wgsl: &str| {
        let mut fluid = Fluid::new(&device);
        for k in 0..30 {
            let mut step = boxed(app(f32::from(u8::from(k < 15)), 1.0, 1.0), 4.0);
            step.drag = 1.0;
            fluid
                .step_with(
                    &device,
                    &queue,
                    "thin",
                    wgsl,
                    &step,
                    &e,
                    f64::from(k) / 60.0,
                )
                .expect("the shader compiles");
        }
        (
            cells(&device, &queue, fluid.read("thin").unwrap()),
            fluid.status(),
        )
    };
    let (thin, passes) = run(STIR);
    let thickness = "fn gas_thickness(c: vec2<i32>) -> f32 { return 1.0; }";
    let (swept, more) = run(&format!("{STIR}{thickness}"));
    assert_ne!(passes, more, "one took fewer passes");
    let top = fastest(&swept);
    assert!(top > 1.0, "it flows: {top}");
    for (a, b) in thin.iter().flatten().zip(swept.iter().flatten()) {
        let off = (a[1] - b[1]).hypot(a[2] - b[2]);
        assert!(off < 0.005 * top, "{a:?} and {b:?}, {top} at the fastest");
    }
}

#[test]
fn gas_carries_the_colour_of_the_picture_where_it_was_poured() {
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    fluid.picture(&device, &queue, "colour", Some(([2, 1], &RED_BLUE)));
    let e = Effects {
        colour: Some(0.0),
        ..Effects::default()
    };
    coloured(&mut fluid, &device, &queue, 1.0, e);
    let grid = cells(&device, &queue, fluid.colour("colour").expect("coloured"));
    assert!(grid
        .iter()
        .flatten()
        .all(|c| c.iter().all(|v| v.is_finite() && *v >= 0.0)));
    let left = hue_at(&grid, 20.0, 50.0);
    let right = hue_at(&grid, 80.0, 50.0);
    assert!(
        left[0] > 0.8 && left[2] < 0.2 && left[3] > 0.9,
        "left: {left:?}"
    );
    assert!(
        right[2] > 0.8 && right[0] < 0.2 && right[3] > 0.9,
        "right: {right:?}"
    );
}

#[test]
fn gas_poured_partly_coloured_is_that_much_coloured_and_no_colour_costs_nothing() {
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    fluid.picture(&device, &queue, "colour", Some(([2, 1], &RED_BLUE)));
    coloured(&mut fluid, &device, &queue, 0.4, Effects::default());
    assert!(fluid.colour("colour").is_none(), "no colour asked");
    let e = Effects {
        colour: Some(0.0),
        ..Effects::default()
    };
    coloured(&mut fluid, &device, &queue, 0.4, e);
    let grid = cells(&device, &queue, fluid.colour("colour").expect("coloured"));
    let left = hue_at(&grid, 20.0, 50.0);
    assert!((left[3] - 0.4).abs() < 0.08, "share coloured: {left:?}");
    assert!(left[0] > 0.8, "still red: {left:?}");
    // The two streams meet head on in the middle and turn aside: their colours meet there. Mixing
    // faster blends them over more of the cells round where they meet (purple: red and blue).
    let mixed = |mix: f32| {
        let mut fluid = Fluid::new(&device);
        fluid.picture(&device, &queue, "colour", Some(([2, 1], &RED_BLUE)));
        let e = Effects {
            colour: Some(mix),
            ..Effects::default()
        };
        coloured(&mut fluid, &device, &queue, 1.0, e);
        let grid = cells(&device, &queue, fluid.colour("colour").expect("coloured"));
        grid.iter()
            .flatten()
            .filter(|c| c[3] > 0.5 && c[0] > 0.2 && c[2] > 0.2)
            .count()
    };
    let (still, fast) = (mixed(0.0), mixed(100.0));
    assert!(
        fast > still * 2 + 4,
        "purple cells: {still} unmixed, {fast} mixed"
    );
}

/// Vinyl's jets round a disc (tests/gas_jets.wgsl), as Goo lab, the old test app, ran them.
const LAB_JETS: &str = include_str!("gas_jets.wgsl");

/// Goo lab's Gas scene at Olex's settings (2026-12-12: Cell size 2, Drag 2, Spread 0, 51 jets) on
/// its 890 × 676 stage, stepped `gap` seconds a frame: how much gas there is, and whether all of it
/// is a number. (On his PC the gas vanished at Cell size 2.)
fn lab_gas(device: &wgpu::Device, queue: &wgpu::Queue, cell: f32, gap: f64) -> (f64, bool) {
    let (w, h) = (890.0f32, 676.0f32);
    let d = w.min(h) * 0.46;
    let mut fluid = Fluid::new(device);
    let mut t = 0.0;
    for _ in 0..40 {
        t += gap;
        let lab: [f32; 12] = [
            w / 2.0,
            h / 2.0,
            d,
            1.0,
            1.1,
            1.0,
            51.0,
            1.0,
            0.4,
            t as f32,
            0.5,
            0.0,
        ];
        let step = Step {
            uniforms: lab.iter().flat_map(|v| v.to_le_bytes()).collect(),
            rect: [0.0, 0.0, w, h],
            ring: None,
            body: Some([w / 2.0, h / 2.0, d / 2.0]),
            cells: engine::gpu::cells_across(w, h, cell, 280_000.0),
            swirl: 4.0,
            fade: 0.65,
            drag: 2.0,
        };
        let e = Effects {
            grip: 2.0,
            spin: std::f32::consts::TAU / 60.0,
            ..Effects::default()
        };
        fluid
            .step_with(device, queue, "lab", LAB_JETS, &step, &e, t)
            .unwrap();
    }
    let grid = densities(device, queue, fluid.read("lab").unwrap());
    let all = grid.iter().flatten();
    let finite = all.clone().all(|d| d.is_finite());
    (all.map(|d| f64::from(*d)).sum(), finite)
}

#[test]
fn goo_labs_jets_keep_their_gas_on_a_fine_grid_and_at_a_slow_frame_rate() {
    let (device, queue, _turn) = device();
    for (cell, gap) in [(6.6, 1.0 / 60.0), (2.0, 1.0 / 60.0), (2.0, 0.25)] {
        let (gas, finite) = lab_gas(&device, &queue, cell, gap);
        eprintln!("cell {cell}, a frame {gap} s: gas {gas:.1}, all numbers {finite}");
        assert!(
            finite,
            "cell {cell}, a frame {gap} s: not a number somewhere"
        );
        assert!(gas > 100.0, "cell {cell}, a frame {gap} s: gas {gas}");
    }
}

/// Goo lab's Gas scene on a phone's screen (427 × 700 px, a 300 px record) with Vinyl's settings,
/// its waves `wave` mm a second fast (0: incompressible), run `secs` at `fps` frames a second on `cell` px cells, its
/// jets `push` times as strong as by default: each cell's gas, and how much the gas differs from
/// cell to cell (its grain, a share of the gas).
fn vinyl(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    wave: f32,
    (secs, fps): (f64, f64),
    (cell, push): (f32, f32),
) -> (Vec<Vec<f32>>, f64) {
    use engine::host::gas::{cell_of, Gases};
    let (w, h, d) = (427.0f32, 700.0f32, 300.0f32);
    let mm = engine::material::MM_PER_DIP;
    let mut gases = Gases::new(device);
    for (name, v) in [
        ("turbulence", 0.6),
        ("nu", 0.005),
        ("flow", 1.0),
        ("backscatter", 0.0),
        ("drag", 0.1),
        ("swirl", 4.0),
        ("ink_spread", 1.7),
        ("ink_fade", 1.5),
        ("grip", 2.0),
    ] {
        assert!(gases.set("vinyl", name, v), "{name}");
    }
    // The waves as they are, not as the slider gives them: it ends far below the stiffest here.
    let effects = Effects {
        wave: wave / mm,
        ..gases.effects("vinyl", mm, false)
    };
    let set = |name| gases.get("vinyl", name).unwrap();
    let mut fluid = Fluid::new(device);
    let frames = (secs * fps).round() as usize;
    for i in 1..=frames {
        let t = i as f64 / fps;
        let (x, y) = (w / 2.0, h / 2.0);
        let lab = [
            x, y, d, 1.0, 1.0, push, 90.0, 1.0, 0.4, t as f32, 0.5, 0.0f32,
        ];
        let step = Step {
            uniforms: lab.iter().flat_map(|v| v.to_le_bytes()).collect(),
            rect: [0.0, 0.0, w, h],
            ring: None,
            cells: engine::gpu::cells_across(w, h, cell_of(cell, mm), 400_000.0),
            swirl: set("swirl"),
            fade: 1.0 / set("ink_fade"),
            drag: set("drag"),
            body: Some([x, y, d / 2.0]),
        };
        fluid
            .frame_with(device, queue, "vinyl", LAB_JETS, &step, &effects, t)
            .unwrap();
    }
    let gas = densities(device, queue, fluid.read("vinyl").unwrap());
    let (mut rough, mut all) = (0.0, 0.0);
    for y in 1..gas.len() - 1 {
        for x in 1..gas[0].len() - 1 {
            let round = gas[y - 1][x] + gas[y + 1][x] + gas[y][x - 1] + gas[y][x + 1];
            rough += f64::from((gas[y][x] - 0.25 * round).abs());
            all += f64::from(gas[y][x]);
        }
    }
    (gas, rough / all)
}

#[test]
fn vinyls_gas_holds_at_every_stiff_wave_speed_as_it_does_sealed() {
    // Olex 2026-12-27: "It completely breaks everything when I change it". From about 400 mm/s to
    // just under the slider's end the air ran away from the screen's right and bottom edges, a
    // tenth more every step: what the pressure solve left unsettled there was packed air. Within a
    // second the whole screen was white (65504, the most a cell reads, against 0.6).
    let (device, queue, _turn) = device();
    let run = |wave| {
        let (gas, _) = vinyl(&device, &queue, wave, (0.75, 60.0), (2.35, 1.0));
        most_and_all(&gas)
    };
    let sealed = run(0.0);
    for wave in [400.0, 1000.0, 4900.0] {
        let (most, all) = run(wave);
        eprintln!("wave {wave}: most {most:.2}, gas {all:.0}; sealed {sealed:?}");
        assert!(
            most < 1.2 * sealed.0,
            "wave {wave}: {most}, sealed {}",
            sealed.0
        );
        assert!(
            (all / sealed.1 - 1.0).abs() < 0.05,
            "wave {wave}: gas {all}"
        );
    }
}

#[test]
fn soft_gas_stays_on_the_record_it_pours_from() {
    // The jets blew the air off the rim and what they poured brought none, so at a soft Wave speed
    // the gas tore loose in a ring of its own with a dark gap round the record.
    let (device, queue, _turn) = device();
    for wave in [1.0, 7.0] {
        let (gas, _) = vinyl(&device, &queue, wave, (1.0, 60.0), (2.35, 1.0));
        let (w, h) = (gas[0].len() as f32, gas.len() as f32);
        // The mean gas over a band of cells round the record, radii `from` to `to` (px).
        let band = |from: f32, to: f32| {
            let (mut sum, mut n) = (0.0, 0);
            for (j, row) in gas.iter().enumerate() {
                for (i, g) in row.iter().enumerate() {
                    let x = (i as f32 + 0.5) / w * 427.0 - 213.5;
                    let y = (j as f32 + 0.5) / h * 700.0 - 350.0;
                    if (from..to).contains(&x.hypot(y)) {
                        sum += g;
                        n += 1;
                    }
                }
            }
            sum / n as f32
        };
        let (rim, out) = (band(152.0, 157.0), band(157.0, 190.0));
        eprintln!("wave {wave}: gas at the rim {rim:.3}, further out {out:.3}");
        assert!(
            rim > 0.35 * out,
            "wave {wave}: rim {rim}, further out {out}"
        );
    }
}

#[test]
fn strong_jets_never_tear_the_gas_on_a_slow_screen() {
    // A liquid's frame is stepped in parts where its flow crosses many cells; a gas's was one step
    // whatever its speed, and at 30 frames a second the jets tore it into bright shreds.
    let (device, queue, _turn) = device();
    let (fast, smooth) = vinyl(&device, &queue, 1000.0, (0.5, 120.0), (1.6, 2.0));
    let (slow, grain) = vinyl(&device, &queue, 1000.0, (0.5, 30.0), (1.6, 2.0));
    let (most, least) = (most_and_all(&slow).0, most_and_all(&fast).0);
    eprintln!("30 fps: most {most:.2}, grain {grain:.4}; 120 fps: {least:.2}, {smooth:.4}");
    assert!(most < 1.5 * least, "torn: {most}, at 120 fps {least}");
    assert!(grain < 1.25 * smooth, "torn: {grain}, at 120 fps {smooth}");
}

/// The app's part for the cling tests: a still disc of radius 20 at the box's middle, which is a
/// wall, and a puff of gas poured a little way out from it, at radius 32 to 36, with no push.
const PUFF_ROUND_A_DISC: &str = r#"
struct App { unused: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let r = length(p - vec2<f32>(50.0, 50.0));
    let solid = 1.0 - smoothstep(19.0, 20.0, r);
    let puff = smoothstep(31.0, 32.0, r) * (1.0 - smoothstep(36.0, 37.0, r));
    return vec4<f32>(puff * 3.0, 0.0, 0.0, solid);
}
"#;

/// How far from the disc's centre the gas is, on average (design units), and how much gas there
/// is in all, after 2 s with `cling`.
fn gas_radius(cling: f32) -> (f64, f64) {
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let mut step = boxed(vec![0; 16], 0.0);
    step.cells = 100;
    step.body = Some([50.0, 50.0, 20.0]);
    step.drag = 1.0;
    let e = Effects {
        cling,
        ..Effects::default()
    };
    let mut t = 0.0;
    while t < 2.0 {
        fluid
            .step_with(&device, &queue, "cling", PUFF_ROUND_A_DISC, &step, &e, t)
            .expect("the shader compiles");
        t += 1.0 / 60.0;
    }
    let grid = densities(&device, &queue, fluid.read("cling").expect("stepped"));
    assert!(grid.iter().flatten().all(|d| d.is_finite() && *d >= 0.0));
    let (mut sum, mut all) = (0.0, 0.0);
    for (y, row) in grid.iter().enumerate() {
        for (x, d) in row.iter().enumerate() {
            let r = ((x as f64 + 0.5 - 50.0).powi(2) + (y as f64 + 0.5 - 50.0).powi(2)).sqrt();
            sum += r * f64::from(*d);
            all += f64::from(*d);
        }
    }
    (sum / all.max(1e-9), all)
}

#[test]
fn a_body_that_clings_draws_its_gas_in_round_its_edge() {
    let (free, free_all) = gas_radius(0.0);
    assert!((free - 34.0).abs() < 3.0, "free: {free}");
    // Even settling as fast as it goes (it is held to a fifth of a cell a step).
    for cling in [10.0, 1e5] {
        let (clung, all) = gas_radius(cling);
        // Without cling the puff stays where it was poured (about 34 out); with it, the gas
        // settles toward the disc's edge (20), never inside it, and is only moved: no more of it.
        assert!(
            clung < free - 3.0 && clung > 20.0,
            "clinging {cling}: {clung}, free: {free}"
        );
        assert!(
            all < free_all * 1.05,
            "gas: {all} clinging {cling}, {free_all} free"
        );
    }
}

/// The physical model's textbook cases: a closed box of fluid, walls all round, with a push the
/// app turns on and off (its uniforms: the push across, design units a second², and a stir round
/// the middle).
const BOX: &str = r#"
struct App { k: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let wall = select(0.0, 1.0, p.x < 2.0 || p.x > 98.0 || p.y < 2.0 || p.y > 18.0);
    let q = p - vec2<f32>(50.0, 10.0);
    let stir = u_app.k.y * vec2<f32>(-q.y, q.x) * exp(-dot(q, q) / 200.0);
    return vec4<f32>(0.0, vec2<f32>(u_app.k.x, 0.0) + stir, wall);
}
"#;

/// The box 100 × 20 design units, one unit a cell, pushed across by `push` and stirred by `stir`.
fn closed_box(push: f32, stir: f32) -> Step {
    Step {
        uniforms: [push, stir, 0.0, 0.0]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
        rect: [0.0, 0.0, 100.0, 20.0],
        ring: None,
        cells: 100,
        swirl: 0.0,
        fade: 0.0,
        drag: 2.0,
        body: None,
    }
}

/// A one-channel full-float grid (the mass), row by row.
fn floats(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<Vec<f32>> {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 4).div_ceil(256) * 256;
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
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buf.slice(..).get_mapped_range().unwrap();
    (0..h as usize)
        .map(|j| {
            (0..w as usize)
                .map(|i| {
                    let k = j * row as usize + i * 4;
                    f32::from_le_bytes([data[k], data[k + 1], data[k + 2], data[k + 3]])
                })
                .collect()
        })
        .collect()
}

/// The box's open cells (2..98 across, 2..18 down).
fn box_open(i: usize, j: usize) -> bool {
    let (x, y) = (i as f32 + 0.5, j as f32 + 0.5);
    (2.0..=98.0).contains(&x) && (2.0..=18.0).contains(&y)
}

#[test]
fn a_closed_box_keeps_its_mass_while_stirred_hard() {
    // Olex 2026-12-12: the liquid on the graphics chip went dim after a few stirs. It had no mass
    // of its own: its depth was made anew each step from a pressure whose level drifted, and
    // stirred for 13 s it lost a sixth. Now each cell's mass moves across its sides as a flux.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        share: 0.0,
        wave: 60.0,
        ..Effects::default()
    };
    let mut t = 0.0;
    let mut spread = 0f32;
    for k in 0..600 {
        let stir = if k < 400 {
            40.0 * (1.0 + (k as f32 * 0.07).sin())
        } else {
            0.0
        };
        let push = if (100..140).contains(&k) { 600.0 } else { 0.0 };
        fluid
            .step_with(&device, &queue, "box", BOX, &closed_box(push, stir), &e, t)
            .unwrap();
        t += 1.0 / 60.0;
        if k == 139 {
            let mass = floats(&device, &queue, fluid.mass("box").unwrap());
            let open = || {
                mass.iter()
                    .enumerate()
                    .flat_map(|(j, row)| row.iter().enumerate().map(move |(i, m)| (i, j, *m)))
                    .filter(|(i, j, _)| box_open(*i, *j))
                    .map(|(_, _, m)| m)
            };
            spread = open().fold(f32::MIN, f32::max) - open().fold(f32::MAX, f32::min);
        }
    }
    let mass = floats(&device, &queue, fluid.mass("box").unwrap());
    let (mut sum, mut n, mut most, mut least) = (0f64, 0f64, f32::MIN, f32::MAX);
    for (j, row) in mass.iter().enumerate() {
        for (i, m) in row.iter().enumerate() {
            if box_open(i, j) {
                assert!(m.is_finite());
                sum += f64::from(*m);
                n += 1.0;
                most = most.max(*m);
                least = least.min(*m);
            }
        }
    }
    assert!(
        spread > 0.05,
        "the push piles it up: {spread} from end to end"
    );
    assert!(least >= -1.0, "never below empty: {least}");
    // Kept to a thousandth: only where the flow outruns a cell a step and empties one can the
    // sweeps' sum come short of it, and the cell is then empty, not below.
    assert!(
        (sum / n).abs() < 1e-3,
        "mass kept: off by {} a cell",
        sum / n
    );
}

#[test]
fn a_push_sloshes_back_and_forth_at_the_wave_speed() {
    // A layer pushed to one end piles up there and runs back as a wave: it crosses the box (96
    // units between its walls) and back in 2 L / c. The pile at the far end peaks, then empties
    // half a period later.
    let (device, queue, _turn) = device();
    let c = 48.0;
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        share: 0.0,
        wave: c,
        ..Effects::default()
    };
    let mut t = 0.0;
    let mut end = Vec::new();
    for k in 0..360 {
        let push = if k < 6 { 60.0 } else { 0.0 };
        // Barely dragged: drag slows a slosh as well as calming it.
        let slow = Step {
            drag: 0.1,
            ..closed_box(push, 0.0)
        };
        fluid
            .step_with(&device, &queue, "slosh", BOX, &slow, &e, t)
            .unwrap();
        t += 1.0 / 60.0;
        let mass = floats(&device, &queue, fluid.mass("slosh").unwrap());
        // How much of the layer is heaped toward the far end: the box's longest wave.
        let mut at = 0.0;
        for row in &mass[2..18] {
            for (i, m) in row.iter().enumerate().take(98).skip(2) {
                at -= m * (std::f32::consts::PI * (i as f32 - 1.5) / 96.0).cos();
            }
        }
        end.push(at / (16.0 * 48.0));
    }
    // Pushed right, the pile starts at the far end; half a slosh later it is at the near end (the
    // far end at its lowest), and a whole slosh later back.
    let when = |from: f32, to: f32, high: bool| {
        let (a, b) = ((from * 60.0) as usize, (to * 60.0) as usize);
        let pick = (a..b).map(|k| (k, end[k]));
        let k = if high {
            pick.max_by(|x, y| x.1.total_cmp(&y.1))
        } else {
            pick.min_by(|x, y| x.1.total_cmp(&y.1))
        };
        k.unwrap().0 as f32 / 60.0
    };
    let want = 96.0 / c;
    let high = when(0.0, 0.5 * want, true);
    let low = when(0.5 * want, 1.5 * want, false);
    let back = when(1.5 * want, 2.5 * want, true);
    let half = low - high;
    assert!(
        end[(high * 60.0) as usize] > 0.02,
        "the push piles the layer at the far end"
    );
    assert!(
        (half - want).abs() < 0.15 * want && (back - low - want).abs() < 0.15 * want,
        "half a slosh took {half} s and the next {} s, a wave at {c} crosses in {want} s",
        back - low
    );
}

#[test]
fn changing_compressibility_mid_stir_never_blows_up() {
    // Olex 2026-12-12: moving Squeeze while the liquid ran glitched it out. The pressure carried
    // from step to step meant one thing sealed and another squeezable; now the mass is the same
    // thing at any wave speed.
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let mut t = 0.0;
    for k in 0..480 {
        let wave = [0.0, 20.0, 0.0, 200.0, 8.0, 0.0][(k / 80) % 6];
        let e = Effects {
            share: 0.0,
            wave,
            ..Effects::default()
        };
        // Stirred about as fast as the slowest wave runs: hard, but not a shock wave.
        let stir = 1.0 + (k as f32 * 0.05).sin();
        fluid
            .step_with(
                &device,
                &queue,
                "switch",
                BOX,
                &closed_box(0.0, stir),
                &e,
                t,
            )
            .unwrap();
        t += 1.0 / 60.0;
        if k % 40 == 39 {
            let mass = floats(&device, &queue, fluid.mass("switch").unwrap());
            for (j, row) in mass.iter().enumerate() {
                for (i, m) in row.iter().enumerate() {
                    if box_open(i, j) {
                        assert!(m.is_finite() && *m >= -1.0 && *m < 10.0, "step {k}: {m}");
                    }
                }
            }
            let flow = cells(&device, &queue, fluid.read("switch").unwrap());
            assert!(flow
                .iter()
                .flatten()
                .all(|c| c[1].is_finite() && c[1].abs() < 1000.0));
        }
    }
}

/// A chessboard of eddies turning opposite ways (Taylor and Green's vortices), each `k.x` design
/// units across, in a box 256 units wide: pushed up to speed `k.y` while `k.z` is 1. With `k.w`
/// above 0 they fade out that far from the middle, so none reach the edges.
const EDDIES: &str = r#"
struct App { k: vec4<f32> };
@group(0) @binding(0) var<uniform> u_app: App;
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let q = p * 3.14159265 / u_app.k.x;
    var push = vec2<f32>(sin(q.x) * cos(q.y), -cos(q.x) * sin(q.y)) * u_app.k.y * u_app.k.z;
    if (u_app.k.w > 0.0) {
        let d = (p - vec2<f32>(128.0)) / u_app.k.w;
        push *= exp(-dot(d, d));
    }
    return vec4<f32>(0.0, push / max(u_sim.grid.z, 1e-6), 0.0);
}
"#;

/// The box of eddies `size` across at `speed`, pushed (`on`) or left alone.
fn eddies(size: f32, speed: f32, on: bool, fade: f32) -> Step {
    Step {
        uniforms: [size, speed, if on { 1.0 } else { 0.0 }, fade]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
        rect: [0.0, 0.0, 256.0, 256.0],
        ring: None,
        cells: 256,
        swirl: 0.0,
        fade: 0.0,
        drag: 0.0,
        body: None,
    }
}

/// The flow's energy in the box's middle half.
fn middle_energy(grid: &[Vec<[f32; 4]>]) -> f64 {
    grid[64..192]
        .iter()
        .flat_map(|row| &row[64..192])
        .map(|c| f64::from(c[1] * c[1] + c[2] * c[2]))
        .sum()
}

/// How fast eddies `size` across die in a fluid of viscosity `nu`, a second (their speed's
/// share), over `steps` steps of 1/60 s after the push.
fn eddies_die(device: &wgpu::Device, queue: &wgpu::Queue, nu: f32, size: f32, steps: usize) -> f64 {
    let mut fluid = Fluid::new(device);
    let e = Effects {
        share: 0.0,
        viscosity: nu,
        ..Effects::default()
    };
    let dt = 1.0 / 60.0;
    // Slow eddies: carrying them hardly moves them, so what is left is their friction alone.
    let mut go = |on: bool, t: f64| {
        fluid
            .step_with(
                device,
                queue,
                "eddies",
                EDDIES,
                &eddies(size, 0.5, on, 0.0),
                &e,
                t,
            )
            .unwrap();
        middle_energy(&cells(device, queue, fluid.read("eddies").unwrap()))
    };
    let first = go(true, 0.0);
    let mut last = first;
    for k in 1..=steps {
        last = go(false, k as f64 * dt);
    }
    assert!(first > 0.0 && last > 0.0, "{first} then {last}");
    // Energy goes as the speed squared.
    let rate = 0.5 * (first / last).ln() / (steps as f64 * dt);
    println!("viscosity {nu}: eddies {size} across die at {rate:.4} a second");
    rate
}

#[test]
fn eddies_die_as_fast_as_the_viscosity_says() {
    // The textbook case (Taylor and Green): a chessboard of eddies L across keeps its shape and
    // slows as e^(−2 ν (π / L)² t). The explicit step this replaces held ν dt / h² under a
    // quarter: a liquid 400 times as thick as the thin one here was no thicker than 5 times.
    let (device, queue, _turn) = device();
    let k2 = |size: f64| (std::f64::consts::PI / size).powi(2);
    // Thin: ν dt / h² = 0.05, eddies 8 cells across.
    let thin = eddies_die(&device, &queue, 3.0, 8.0, 60);
    let want = 2.0 * 3.0 * k2(8.0);
    assert!(
        (thin / want - 1.0).abs() < 0.1,
        "thin: {thin} a second, by the book {want}"
    );
    // Thick: ν dt / h² = 20, eddies 64 cells across.
    let thick = eddies_die(&device, &queue, 1200.0, 64.0, 20);
    let want = 2.0 * 1200.0 * k2(64.0);
    assert!(
        (thick / want - 1.0).abs() < 0.1,
        "thick: {thick} a second, by the book {want}"
    );
}

#[test]
fn small_eddies_outlive_a_stir() {
    // Eddies 6 cells across in a fluid with no friction at all: nothing should slow them, and
    // nothing may speed them up. What wears them down is the step itself (the carry's reading
    // between cells, and carrying and pressing in turn): turning gently (a seventh of a cell a
    // step) they keep three quarters of their energy two seconds on. (A flow carried by a
    // straight-line read between cells, as the first gas was, keeps under a tenth.)
    let (device, queue, _turn) = device();
    let mut fluid = Fluid::new(&device);
    let e = Effects {
        share: 0.0,
        ..Effects::default()
    };
    let dt = 1.0 / 60.0;
    let mut energies = Vec::new();
    for k in 0..=120 {
        let s = eddies(6.0, 8.0, k == 0, 60.0);
        fluid
            .step_with(&device, &queue, "eddies", EDDIES, &s, &e, k as f64 * dt)
            .unwrap();
        if k % 30 == 0 {
            energies.push(energy(&cells(
                &device,
                &queue,
                fluid.read("eddies").unwrap(),
            )));
        }
    }
    assert!(
        energies.windows(2).all(|w| w[1] <= w[0] * 1.001),
        "the eddies' energy grew: {energies:?}"
    );
    assert!(energies[4] > 0.75 * energies[0], "after 2 s: {energies:?}");
}

/// The liquid on the graphics card (`engine::gpu::liquid`), fed by the host as Goo lab feeds it:
/// it fills its shape and rests, a finger stirs it, ink pours where it's poured, and squeezed it
/// piles up.
mod liquid {
    use super::device;
    use engine::fluid::FluidInput;
    use engine::gpu::liquid::Liquid;
    use engine::host::settings::{liquid_uses, Setting, SETTINGS};
    use engine::host::{Host, Shape};
    use engine::material::Layer;
    use engine::pushes::Finger;

    /// Sets `set` on `host`, "gravity" (a share of Earth's) as the Wave speed a layer as deep as
    /// the set's Layer depth (else the host's) has under it, √(g × gravity × depth), and "stirred_px"
    /// (Finger width and Pour width, px) as so many of the set's cells ("detail", else the host's).
    fn set_all(host: &mut Host, set: &[(&str, f32)]) {
        let depth = set
            .iter()
            .find(|(n, _)| *n == "depth")
            .map_or(host.layer().depth, |&(_, d)| d);
        // Finer or coarser cells alone, and another level's: what stirs the liquid stays as wide.
        use engine::host::settings::IN_CELLS;
        let wide = IN_CELLS.map(|s| host.get(s) * host.budget().detail);
        if let Some(&(name, power)) = set.iter().find(|(n, _)| *n == "power") {
            assert!(host.set(name, power));
        }
        let cell = set
            .iter()
            .find(|(n, _)| *n == "detail")
            .map_or(host.budget().detail, |&(_, d)| d);
        for (s, px) in IN_CELLS.iter().zip(wide) {
            host.vals[*s as usize] = px / cell;
        }
        for &(name, v) in set {
            if name == "gravity" {
                set_gravity(host, v, depth);
            } else if name == "stirred_px" {
                assert!(host.set("finger_width", v / cell) && host.set("pour_width", v / cell));
            } else {
                assert!(host.set(name, v), "no setting {name}");
            }
        }
    }

    /// Wave speed as a layer `depth` mm deep pulled by `gravity` (a share of Earth's) has.
    fn set_gravity(host: &mut Host, gravity: f32, depth: f32) {
        assert!(host.set("wave", engine::material::Layer::wave_of(gravity, depth)));
    }

    /// A map's texels (RGBA, 0..255), row by row.
    fn texels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex: &wgpu::Texture,
    ) -> Vec<Vec<[u8; 4]>> {
        let (w, h) = (tex.width(), tex.height());
        let row = (w * 4).div_ceil(256) * 256;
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
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = buf.slice(..).get_mapped_range().unwrap();
        (0..h as usize)
            .map(|j| {
                (0..w as usize)
                    .map(|i| {
                        let k = j * row as usize + i * 4;
                        [data[k], data[k + 1], data[k + 2], data[k + 3]]
                    })
                    .collect()
            })
            .collect()
    }

    /// Layer `layer` of a Rgba32Float texture array, texel by texel, row by row.
    fn layer_texels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex: &wgpu::Texture,
        layer: u32,
    ) -> Vec<Vec<[f32; 4]>> {
        let (w, h) = (tex.width(), tex.height());
        // (One to four floats a texel; those it hasn't read as 0.)
        let bytes = tex.format().block_copy_size(None).unwrap();
        let row = (w * bytes).div_ceil(256) * 256;
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = buf.slice(..).get_mapped_range().unwrap();
        let f = |k: usize| f32::from_le_bytes([data[k], data[k + 1], data[k + 2], data[k + 3]]);
        (0..h as usize)
            .map(|j| {
                (0..w as usize)
                    .map(|i| {
                        let k = j * row as usize + i * bytes as usize;
                        std::array::from_fn(|c| {
                            if c < bytes as usize / 4 {
                                f(k + 4 * c)
                            } else {
                                0.0
                            }
                        })
                    })
                    .collect()
            })
            .collect()
    }

    /// A pill 240 × 120 px.
    const SHAPE: Shape = Shape {
        cx: 200.0,
        cy: 200.0,
        hx: 120.0,
        hy: 60.0,
        rc: 60.0,
    };

    /// The host and the liquid, stepped `secs` at 60 frames a second (or `frames`), the finger as
    /// `finger` has it at each time.
    struct Run {
        host: Host,
        liquid: Liquid,
        /// Sealed: the layer can't be squeezed at all (no setting makes it; Wall's gas is).
        sealed: bool,
        /// Frames a second.
        frames: f32,
        /// How far the shape is shaken to and fro, px each way (as Goo lab's is, dragged by the
        /// mouse): 0 not at all.
        shake: f32,
        /// Goo lab's stream's nozzle, pushing as the finger holds (ripples a second).
        jet: (f32, f32),
        /// Ink of this colour (ARGB) poured where the finger is, as Goo lab's stream pours it.
        ink: Option<i32>,
        /// The shape it is in ([`SHAPE`]).
        shape: Shape,
        /// How many px a second one unit of the flow map is (the app's 14): at a wide push it
        /// would be full (so flat) long before the flow has run away.
        flow_px: f32,
    }

    impl Run {
        /// The liquid at its default settings, but for `set`.
        fn new(device: &wgpu::Device, set: &[(&str, f32)]) -> Run {
            let mut host = Host::default();
            host.gpu = true;
            set_all(&mut host, set);
            Run {
                host,
                liquid: Liquid::new(device),
                sealed: false,
                frames: 60.0,
                shake: 0.0,
                jet: (0.0, 0.0),
                ink: None,
                shape: SHAPE,
                flow_px: engine::pushes::UNIT,
            }
        }

        fn go(
            &mut self,
            device: &wgpu::Device,
            queue: &wgpu::Queue,
            secs: f32,
            finger: impl Fn(f32) -> Option<Finger>,
        ) {
            let n = (secs * self.frames) as usize;
            for k in 0..n {
                let t = k as f32 / self.frames;
                if self.shake > 0.0 {
                    let dx = self.shake * (SHAKE_TURN * t).cos() * SHAKE_TURN / self.frames;
                    self.host.moved(dx, 0.3 * dx);
                }
                // As Goo lab steps it: as many steps as the host says are due this frame.
                for j in 0..self.host.due(1.0 / self.frames) {
                    let len = self.host.step_len();
                    let f = finger(t + j as f32 * len).map(|f| (f, self.jet));
                    if let (Some(c), Some((f, _))) = (self.ink, f) {
                        self.host.pour(&self.shape, (f.x, f.y), c);
                    }
                    self.host.step(len, &self.shape, f);
                    let mut layer = self.host.layer();
                    if self.sealed {
                        layer.wave = 0.0;
                    }
                    for mut i in self.host.take_fed() {
                        i.push_unit = self.flow_px / i.r;
                        self.liquid.step(device, queue, &i, &layer).unwrap();
                    }
                }
            }
        }

        fn map(&self, device: &wgpu::Device, queue: &wgpu::Queue, k: usize) -> Vec<Vec<[u8; 4]>> {
            texels(device, queue, self.liquid.maps().unwrap()[k])
        }

        /// Where the liquid is, a texel a cell: alpha 255 where the height map has liquid (its
        /// open cells, and the walls beside them, which hold their open neighbours'), else 0.
        /// (The ink map held the liquid's own dye everywhere and told the same; since 0.38 it
        /// holds the inks alone.)
        fn open(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<Vec<[u8; 4]>> {
            self.map(device, queue, 2)
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|t| [0, 0, 0, if t[2] > 0 { 255 } else { 0 }])
                        .collect()
                })
                .collect()
        }
    }

    /// A finger run fast round the shape, 3000 px a second (a mouse thrown about).
    fn round_fast(t: f32) -> Option<Finger> {
        let (rx, ry) = (0.7 * SHAPE.hx, 0.6 * SHAPE.hy);
        let w = 3000.0 / rx;
        Some(Finger {
            x: rx * (w * t).cos(),
            y: ry * (w * t).sin(),
            vx: -rx * w * (w * t).sin(),
            vy: ry * w * (w * t).cos(),
        })
    }

    /// How fast a shaken shape goes to and fro, radians a second (about two shakes a second).
    const SHAKE_TURN: f32 = 12.0;

    /// A finger swept to and fro across the middle.
    fn sweep(t: f32) -> Option<Finger> {
        let w = 6.0;
        Some(Finger {
            x: 90.0 * (w * t).sin(),
            y: 0.0,
            vx: 90.0 * w * (w * t).cos(),
            vy: 0.0,
        })
    }

    /// How fast the liquid flows (mean speed squared over its open cells), and its poured ink:
    /// how much there is (cells' worth times a cell's size squared, px²) and the middle of it on
    /// the screen, px from (`cx`, `cy`), a grid unit `r` px.
    fn flow_and_ink(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        liquid: &Liquid,
        (cx, cy, r): (f32, f32, f32),
    ) -> (f32, f32, (f32, f32)) {
        let flow = super::cells(device, queue, liquid.read().unwrap());
        let ink = layer_texels(device, queue, liquid.fields().unwrap(), 0);
        let [rx, ry, ..] = liquid.grid();
        let h = liquid.cell();
        let (mut speed, mut open) = (0.0, 0.0f32);
        let (mut all, mut x, mut y) = (0.0, 0.0, 0.0);
        for (j, row) in ink.iter().enumerate() {
            for (k, c) in row.iter().enumerate() {
                // (A wall holds no gas, whatever ink the cell had as it closed.)
                let f = flow[j][k];
                if f[0] == 0.0 {
                    continue;
                }
                speed += f[1] * f[1] + f[2] * f[2];
                open += 1.0;
                all += c[3];
                x += c[3] * ((k as f32 - 0.5) * h - rx);
                y += c[3] * ((j as f32 - 0.5) * h - ry);
            }
        }
        let at = (cx + x / all * r, cy + y / all * r);
        (speed / open, all * h * h * r * r, at)
    }

    #[test]
    fn a_shape_that_grows_keeps_its_flow_and_its_ink_where_they_were() {
        // The review of 2026-12-22: Oryx's input growing a line gave the liquid a grid of another
        // size, and with it a new liquid: at rest, all plain water.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("ink_fade", 0.0)]);
        run.ink = Some(0xFF20_60FFu32 as i32);
        run.go(&device, &queue, 0.8, sweep);
        run.ink = None;
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        run.go(&device, &queue, 0.05, |_| None);
        let r = run.host.input_mut().r;
        let before = flow_and_ink(&device, &queue, &run.liquid, (200.0, 200.0, r));
        let made = run.liquid.made();
        // A line more at the bottom, its middle that much lower.
        run.shape.hy += 14.0;
        run.shape.cy += 14.0;
        run.host.shifted(0.0, 14.0);
        run.go(&device, &queue, 0.017, |_| None);
        let r = run.host.input_mut().r;
        let after = flow_and_ink(&device, &queue, &run.liquid, (200.0, 214.0, r));
        eprintln!("before {before:?}, after {after:?}");
        assert!(run.liquid.made() > made, "it got a new grid");
        assert!(after.0 > 0.5 * before.0, "it flows on");
        assert!((after.1 / before.1 - 1.0).abs() < 0.03, "its ink is there");
        let off = (after.2 .0 - before.2 .0).hypot(after.2 .1 - before.2 .1);
        assert!(off < 2.0, "and where it was: {off} px off");
    }

    /// Swipely's dot, its radius 70 px, and the layer its settings make.
    fn swipelys_dot(device: &wgpu::Device) -> (Liquid, FluidInput, Layer) {
        use engine::fluid::{Bucket, FluidLook};
        let mut liquid = Liquid::new(device);
        liquid.set_px_per_dp(3.5);
        let mut host = Host::default();
        host.vals = engine::host::profile::values("swipely").unwrap();
        let i = FluidInput {
            cx: 600.0,
            cy: 900.0,
            r: 70.0,
            cells: 40,
            base: Bucket {
                colour: [1.0, 0.42, 0.96],
                dye: 0.46,
                glow: 1.0,
            },
            look: FluidLook {
                ink: 1.0,
                ink_pour: 1.0,
                ..FluidLook::default()
            },
            dt: 1.0 / 120.0,
            ..FluidInput::default()
        };
        (liquid, i, host.layer())
    }

    #[test]
    fn a_tail_that_opens_leaves_the_dots_ink_where_it_is() {
        // The review of 2026-12-22: the dot's grid reaches as far as its tail, the same cells
        // over more room, and the liquid stayed by cell: it stretched out with the tail and
        // shrank back with it.
        let (device, queue, _turn) = device();
        // A blob poured right of the middle, then a tail out to the left and in again (or none):
        // the ink at each, and the grid's reach.
        let runs = [false, true].map(|tail| {
            let (mut liquid, mut i, layer) = swipelys_dot(&device);
            let go = |liquid: &mut Liquid, i: &FluidInput, n: usize| {
                for _ in 0..n {
                    liquid.step(&device, &queue, i, &layer).unwrap();
                }
                let (_, ink, at) = flow_and_ink(&device, &queue, liquid, (0.0, 0.0, 1.0));
                (ink, at.0, liquid.grid()[0])
            };
            i.pour_x = 0.3;
            i.ink_color = 0xFF20_60FFu32 as i32;
            go(&mut liquid, &i, 20);
            i.ink_color = 0;
            let start = go(&mut liquid, &i, 1);
            i.parts[..6].copy_from_slice(&[600.0, 900.0, 40.0, 320.0, 900.0, 30.0]);
            i.part_n = usize::from(tail);
            let out = go(&mut liquid, &i, 40);
            i.part_n = 0;
            [start, out, go(&mut liquid, &i, 160)]
        });
        eprintln!("no tail {:?}\ntail {:?}", runs[0], runs[1]);
        let [none, tail] = runs;
        assert!(tail[1].2 > 1.5 * none[1].2, "the grid reaches the tail");
        assert_eq!(tail[2].2, none[2].2, "and back");
        for (name, a, b) in [("out", none[1], tail[1]), ("in", none[2], tail[2])] {
            assert!(
                (b.1 - a.1).abs() < 0.03,
                "tail {name}: the ink's middle at {} radii, {} without",
                b.1,
                a.1
            );
            // (Its cells along the dot's rim are cut anew on each grid: a few hundredths.)
            assert!(
                (b.0 / a.0 - 1.0).abs() < 0.08,
                "tail {name}: {} of ink, {} without",
                b.0,
                a.0
            );
        }
    }

    #[test]
    fn a_new_swipe_starts_with_the_liquid_still() {
        // The review of 2026-12-22: a swipe that starts afresh (`FluidInput::fresh`) cleared the
        // ink and left the last swipe's flow and heaps running under it.
        let (device, queue, _turn) = device();
        let (mut liquid, mut i, layer) = swipelys_dot(&device);
        for k in 0..60 {
            i.finger_x = 600.0 + 40.0 * (k as f32 * 0.2).sin();
            i.finger_y = 900.0;
            i.finger_vx = 960.0 * (k as f32 * 0.2).cos();
            liquid.step(&device, &queue, &i, &layer).unwrap();
        }
        let speed = |liquid: &Liquid| flow_and_ink(&device, &queue, liquid, (0.0, 0.0, 1.0)).0;
        let stirred = speed(&liquid);
        i.finger_x = f32::NAN;
        i.finger_y = f32::NAN;
        i.fresh = true;
        liquid.step(&device, &queue, &i, &layer).unwrap();
        let anew = speed(&liquid);
        eprintln!("stirred {stirred}, afresh {anew}");
        assert!(stirred > 0.01 && anew < 1e-4 * stirred);
    }

    #[test]
    fn a_still_liquid_takes_no_steps_until_something_moves_it() {
        // Olex 2026-12-23: the engine light enough for a panel on battery: a liquid nothing has
        // moved for a while costs the graphics chip nothing, and moves at once when something does.
        let (device, queue, _turn) = device();
        let (mut liquid, mut i, layer) = swipelys_dot(&device);
        let mut o = engine::fluid::FluidOutput::default();
        let mut go = |liquid: &mut Liquid, i: &engine::fluid::FluidInput| {
            liquid.step_out(&device, &queue, i, &layer, &mut o).unwrap();
            liquid.rests()
        };
        let slept = (0..600).position(|_| go(&mut liquid, &i));
        eprintln!("at rest after {slept:?} steps");
        assert!(slept.is_some(), "a liquid nothing moves never rests");
        assert!(go(&mut liquid, &i), "and stays so");
        (i.finger_x, i.finger_y, i.finger_vx) = (600.0, 900.0, 600.0);
        assert!(!go(&mut liquid, &i), "a finger wakes it");
        for _ in 0..20 {
            assert!(!go(&mut liquid, &i), "it moves");
        }
        let speed = flow_and_ink(&device, &queue, &liquid, (0.0, 0.0, 1.0)).0;
        assert!(speed > 0.01, "the finger moves it: {speed}");
        // Let go of, it moves on.
        (i.finger_x, i.finger_y, i.finger_vx) = (f32::NAN, f32::NAN, 0.0);
        for _ in 0..20 {
            assert!(!go(&mut liquid, &i), "it still flows");
        }
    }

    #[test]
    fn a_level_carries_as_many_sparkles_as_its_share_says() {
        // Olex 2026-12-23: none at Light, up to three times as many at Ultra.
        let (device, queue, _turn) = device();
        let counts = [0.0, 1.0, 3.0].map(|share| {
            let (mut liquid, mut i, layer) = swipelys_dot(&device);
            i.sparkles = share;
            for _ in 0..3 {
                liquid.step(&device, &queue, &i, &layer).unwrap();
            }
            liquid.sparkle_count()
        });
        eprintln!("sparkles {counts:?}");
        assert_eq!(counts[0], 0);
        assert!(counts[1] > 20);
        assert!(counts[2].abs_diff(3 * counts[1]) <= 3, "{counts:?}");
    }

    #[test]
    fn a_warmed_chip_scatters_its_sparkles_over_all_its_liquid() {
        // Warming the passes up steps a small round liquid, and its sparkles stayed in the middle
        // of the first real one: Oryx's wide input had them all in one spot.
        let (device, queue, _turn) = device();
        let mut host = Host::default();
        host.vals = engine::host::profile::values("oryx-win").unwrap();
        let mut chip = engine::host::Chip::new(&device);
        chip.warm(&queue).unwrap();
        host.attach_chip(chip);
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 280.0,
            hy: 20.0,
            rc: 9.0,
        };
        for _ in 0..3 {
            host.step(host.step_len(), &shape, None);
        }
        host.run_chip(&queue);
        let glints = host.chip().unwrap().liquid().maps().unwrap()[3];
        let mut lit = [0usize; 5];
        for row in texels(&device, &queue, glints) {
            let fifth = row.len().div_ceil(lit.len());
            for (part, cells) in lit.iter_mut().zip(row.chunks(fifth)) {
                *part += cells.iter().filter(|c| c[0] > 0).count();
            }
        }
        eprintln!("lit cells along the liquid, a fifth each: {lit:?}");
        let (most, least) = (lit.iter().max().unwrap(), lit.iter().min().unwrap());
        assert!(*least > 0 && *most < 3 * least, "{lit:?}");
    }

    #[test]
    fn a_tail_that_opens_and_closes_swipe_after_swipe_never_drains_the_dot() {
        // Olex 2026-12-15 (Swipely build 601): "i see swirls only on first couple swipes, then
        // water becomes completely clear". Each swipe Swipely's dot grows a tail (a part of the
        // shape) and the finger packs liquid into it; when the tail closed the liquid in it was
        // lost (a wall kept it, then held its open neighbours' mean), and the tail opened again
        // with the dot's own: each swipe took about 3 % of the dot, 15 % in eight. Now a wall
        // gives what it holds back to the liquid round it, and a cell that opens starts at rest.
        use engine::fluid::{Bucket, FluidInput, FluidLook};
        let (device, queue, _turn) = device();
        let mut liquid = Liquid::new(&device);
        liquid.set_px_per_dp(3.5);
        let mut host = Host::default();
        host.vals = engine::host::profile::values("swipely").unwrap();
        let depth = host.layer().depth;
        set_gravity(&mut host, 0.03, depth);
        let layer = host.layer();
        let mut i = FluidInput {
            cx: 600.0,
            cy: 900.0,
            r: 70.0,
            cells: 40,
            sparkles: 1.0,
            base: Bucket {
                colour: [1.0, 0.42, 0.96],
                dye: 0.46,
                glow: 1.0,
            },
            look: FluidLook {
                ink: 1.0,
                brightness: 1.0,
                ..FluidLook::default()
            },
            dt: 1.0 / 120.0,
            ..FluidInput::default()
        };
        // The liquid's mass past its rest, over the cells the liquid fills (the dot's, the tail
        // closed), its mean a cell.
        let spare = |liquid: &Liquid| {
            let mass = texels(&device, &queue, liquid.mass().unwrap());
            let height = texels(&device, &queue, liquid.maps().unwrap()[2]);
            let (mut sum, mut open) = (0.0, 0usize);
            for (j, row) in mass.iter().enumerate() {
                for (k, m) in row.iter().enumerate() {
                    if height[j][k][2] > 0 {
                        sum += f64::from(f32::from_le_bytes(*m));
                        open += 1;
                    }
                }
            }
            sum / open as f64
        };
        for _ in 0..10 {
            liquid.step(&device, &queue, &i, &layer).unwrap();
        }
        let rest = spare(&liquid);
        for swipe in 0..6 {
            for k in 0..160 {
                // Half a second dragged right, the tail out to the right, then let go.
                let pressed = k < 60;
                let t = k as f32;
                i.finger_x = if pressed { 560.0 + 2.0 * t } else { f32::NAN };
                i.finger_y = if pressed {
                    900.0 + 30.0 * (t * 0.2).sin()
                } else {
                    f32::NAN
                };
                i.finger_vx = if pressed { 240.0 } else { 0.0 };
                i.parts[..6].copy_from_slice(&[600.0, 900.0, 40.0, 680.0, 900.0, 30.0]);
                i.part_n = usize::from(pressed);
                liquid.step(&device, &queue, &i, &layer).unwrap();
            }
            let now = spare(&liquid) - rest;
            eprintln!("swipe {swipe}: spare mass {now:+.4} a cell");
            assert!(
                now.abs() < MASS_KEPT,
                "swipe {swipe}: the dot holds {:+.1} % more liquid than at rest",
                100.0 * now
            );
        }
    }

    #[test]
    fn swipelys_dot_stepped_on_the_chip_keeps_its_maps_and_sparkles_there_and_gives_back_its_readings(
    ) {
        // Swipely 2026-12-15: its goo dot must look as it did, its liquid moved by the chip's.
        // Its own input (the dot, the finger) goes in; its maps and sparkles stay on the chip for
        // its goo shader to read there (2026-12-18: no map comes back to the processor), and
        // the flow's readings and the sparkles' flashes come back, a step late.
        use engine::fluid::{Bucket, FluidCore, FluidInput, FluidLook, FluidOutput};
        let (device, queue, _turn) = device();
        let mut liquid = Liquid::new(&device);
        // As on the phone: device px, 3.5 a dp; Swipely's own layer.
        liquid.set_px_per_dp(3.5);
        let mut host = Host::default();
        host.vals = engine::host::profile::values("swipely").unwrap();
        let layer = host.layer();
        let base = 0x99_33_66_CCu32 as i32;
        let mut i = FluidInput {
            cx: 600.0,
            cy: 900.0,
            r: 70.0,
            cells: 30,
            sparkles: 1.0,
            base_color: base,
            base: Bucket {
                colour: [0.2, 0.4, 0.8],
                dye: 0.6,
                glow: 0.0,
            },
            look: FluidLook {
                ink: 1.0,
                brightness: 1.0,
                ..FluidLook::default()
            },
            dt: 1.0 / 60.0,
            ..FluidInput::default()
        };
        let mut o = FluidOutput::default();
        let mut kinetic = 0f32;
        let mut flashes = 0;
        for k in 0..60 {
            // A finger drawn across the dot for half a second, then let go.
            let pressed = k < 30;
            i.finger_x = if pressed {
                530.0 + 6.0 * k as f32
            } else {
                f32::NAN
            };
            i.finger_y = if pressed { 900.0 } else { f32::NAN };
            i.finger_vx = if pressed { 360.0 } else { 0.0 };
            i.fresh = k == 0;
            liquid
                .step_out(&device, &queue, &i, &layer, &mut o)
                .unwrap();
            kinetic = kinetic.max(o.kinetic);
            flashes += o.glint_n;
        }
        assert_eq!(o.cells, 30, "the dot's grid as asked");
        assert!(
            !(o.liquid_drawn || o.height_drawn || o.glints_drawn),
            "no map comes back"
        );
        assert!(
            kinetic > 0.05,
            "the finger stirred it, as its readings say: {kinetic}"
        );
        assert!(o.reach >= FluidCore::MIN_R, "the grid's reach: {}", o.reach);
        assert!(flashes > 0, "the sparkles flash as they tumble: {flashes}");
        assert!(
            liquid.sparkle_count() > 20,
            "sparkles ride it: {}",
            liquid.sparkle_count()
        );
        let [flow, ink, height, glints] = liquid.maps().unwrap();
        let ink = texels(&device, &queue, ink);
        let w = ink[0].len();
        let mid = ink[w / 2][w / 2];
        assert!(
            (120..=170).contains(&mid[3]),
            "the dye map holds the base liquid's dye (153) at the middle: {mid:?}"
        );
        let stirred = texels(&device, &queue, flow)
            .iter()
            .flatten()
            .any(|t| t[0] != 128 || t[1] != 128);
        assert!(stirred, "the flow map shows it flowing");
        let deep = texels(&device, &queue, height)[w / 2][w / 2];
        assert!(
            deep[3] == 255 && (120..=200).contains(&deep[2]),
            "the height map holds the layer about as deep as at rest: {deep:?}"
        );
        let glints = texels(&device, &queue, glints);
        assert_eq!(
            (glints[0].len(), glints.len()),
            (FluidCore::G, FluidCore::G),
            "the dot's glints map, G cells each way"
        );
        let lit = glints.iter().flatten().filter(|t| t[2] > 0).count();
        assert!(lit > 10, "sparkles ride the liquid: {lit}");
    }

    #[test]
    fn a_shape_that_grows_gets_new_grids_but_its_passes_are_compiled_once() {
        // Swipely 2026-12-15: the goo dot grew a little and the phone's graphics chip spent 2 s
        // compiling every pass again for the new grid size, the app frozen meanwhile.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        let mut sizes = Vec::new();
        for grow in [1.0, 1.3, 0.8] {
            let shape = Shape {
                hx: SHAPE.hx * grow,
                hy: SHAPE.hy * grow,
                rc: SHAPE.rc * grow,
                ..SHAPE
            };
            for _ in 0..3 {
                let len = run.host.step_len();
                run.host.step(len, &shape, None);
                let layer = run.host.layer();
                for i in run.host.take_fed() {
                    run.liquid.step(&device, &queue, &i, &layer).unwrap();
                }
            }
            sizes.push(run.liquid.grid()[2..].to_vec());
        }
        assert!(
            sizes[0] != sizes[1] && sizes[1] != sizes[2],
            "each size its own grid: {sizes:?}"
        );
        assert_eq!(run.liquid.compiled(), 1);
    }

    #[test]
    fn the_liquid_fills_its_shape_and_only_drifts_when_nothing_moves_it() {
        // Left alone the liquid is never quite still: it drifts, slowly, as the processor's
        // does (its fastest cell under a twentieth of what the flow map holds after a second).
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 1.0, |_| None);
        let [_, _, nx, ny] = run.liquid.grid();
        let flow = run.map(&device, &queue, 0);
        assert_eq!(flow.len(), ny as usize + 2);
        assert_eq!(flow[0].len(), nx as usize + 2);
        for row in &flow {
            for t in row {
                assert!(
                    t[0].abs_diff(128) <= 5 && t[1].abs_diff(128) <= 5,
                    "still: {t:?}"
                );
            }
        }
    }

    #[test]
    fn ink_pours_where_it_is_poured() {
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 0.1, |_| None);
        run.host.pour(&SHAPE, (-80.0, 0.0), 0xFFFF_2020_u32 as i32);
        run.go(&device, &queue, 1.0, |_| None);
        let ink = run.map(&device, &queue, 1);
        let [rx, _, nx, ny] = run.liquid.grid();
        let r = run.host.ripple(&SHAPE);
        // The texel at `x` px from the middle, on the middle row.
        let at = |x: f32| {
            let i = ((x / r + rx) / (2.0 * rx) * nx + 1.0) as usize;
            ink[ny as usize / 2 + 1][i]
        };
        let red = |t: [u8; 4]| i32::from(t[0]) - i32::from(t[2]);
        let (poured, far) = (at(-80.0), at(90.0));
        assert!(
            red(poured) > red(far) + 20,
            "poured {poured:?}, far {far:?}"
        );
    }

    #[test]
    fn squeezed_liquid_piles_up_where_it_is_pushed() {
        let (device, queue, _turn) = device();
        let spread = |sealed: bool, gravity: f32| {
            let mut run = Run::new(&device, &[("gravity", gravity)]);
            run.sealed = sealed;
            run.go(&device, &queue, 1.0, sweep);
            let height = run.map(&device, &queue, 2);
            let deep: Vec<u8> = height
                .iter()
                .flatten()
                .map(|t| t[2])
                .filter(|b| *b > 0)
                .collect();
            (
                deep.iter().max().unwrap() - deep.iter().min().unwrap(),
                unevenness(deep.iter().copied()),
            )
        };
        let (sealed, _) = spread(true, 0.01);
        let (soft, soft_heaps) = spread(false, 0.01);
        let (_, earth_heaps) = spread(false, 1.0);
        eprintln!("piles: sealed {sealed}, gravity 0.01 {soft} ({soft_heaps:.1}), gravity 1 {earth_heaps:.1}");
        assert!(sealed <= 1, "unsqueezable stays level: {sealed}");
        assert!(soft >= 4, "in weak gravity it piles up: {soft}");
        // Under the Earth's whole gravity the layer levels a hundred times as hard. (Its heaps
        // are told by how unevenly deep it is over all, not by its deepest and shallowest cell:
        // the cores of the eddies the finger sheds stay dimpled while they spin.)
        assert!(
            earth_heaps <= soft_heaps / 2.0,
            "gravity levels it: {earth_heaps:.1} against {soft_heaps:.1}"
        );
    }

    /// How fast the flow map's open texels run, on average (128 still: 0).
    fn speed(flow: &[Vec<[u8; 4]>], ink: &[Vec<[u8; 4]>]) -> f64 {
        let open: Vec<f64> = flow
            .iter()
            .flatten()
            .zip(ink.iter().flatten())
            .filter(|(_, i)| i[3] > 0)
            .map(|(t, _)| (f64::from(t[0]) - 128.0).hypot(f64::from(t[1]) - 128.0))
            .collect();
        open.iter().sum::<f64>() / open.len() as f64
    }

    #[test]
    fn sealed_liquid_stirred_stays_level_calms_and_never_runs_away() {
        // Olex 2026-12-12: "putting compressibility to 0 breaks everything". Sealed, the liquid
        // sped up on its own once stirred, until every cell ran as fast as the flow map holds,
        // and never calmed (23 of 127 after a two-second stir, 105 two seconds later, left
        // alone). The pressure solve's coarsest grid had
        // no cell for the grid's last rows (72 rows halve to 36, 18, 9, and 9 to 4 with one
        // left over), which here held liquid along the pill's lower wall: the coarser answer no
        // longer fitted what the walls shut in, and started from the last step's pressure the
        // error grew step by step. (Squeezable, the pressure's own softness hid it.)
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.sealed = true;
        run.go(&device, &queue, 2.0, sweep);
        let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        // Olex 2026-12-13: swirls left shiny dots that faded only after a very long time. The
        // surface wasn't the liquid's: it was a made-up height, dipped in every swirl and where
        // the liquid ran fast, so each small eddy the swirl keeper kept spinning showed as a dot.
        // Now the surface is where the liquid stands, its depth: sealed, the layer stays level
        // however it swirls, so the surface does too.
        let level = tilt(&run.map(&device, &queue, 2));
        assert!(stirred > 5.0, "the finger stirred it: {stirred:.1}");
        assert!(level < 0.5, "a swirl tilted the surface: {level:.3}");
        run.go(&device, &queue, 2.0, |_| None);
        let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        eprintln!("sealed: stirred {stirred:.1}, two seconds on {later:.1}, tilt {level:.3}");
        assert!(stirred < 40.0, "the stirred flow ran away: {stirred:.1}");
        assert!(
            later < stirred,
            "left alone it sped up: {stirred:.1} to {later:.1}"
        );
        // Sealed, it never piles up: the mass stays at rest everywhere.
        let height = run.map(&device, &queue, 2);
        let ink = run.open(&device, &queue);
        let deep: Vec<u8> = height
            .iter()
            .flatten()
            .zip(ink.iter().flatten())
            .filter(|(_, i)| i[3] > 0)
            .map(|(t, _)| t[2])
            .collect();
        assert!(
            deep.iter().max().unwrap() - deep.iter().min().unwrap() <= 1,
            "sealed stays level"
        );
        // Squeezable, the heaps the finger pushes up tilt it.
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 2.0, sweep);
        let heaped = tilt(&run.map(&device, &queue, 2));
        eprintln!("heaped: tilt {heaped:.3}");
        assert!(heaped > 2.0, "heaps leave the surface flat: {heaped:.3}");
    }

    /// All the ink there is: the ink map's alpha, summed (mixing never lowers it: two inks mixed
    /// cover at least as much as each did alone).
    fn all_ink(ink: &[Vec<[u8; 4]>]) -> f64 {
        ink.iter().flatten().map(|t| f64::from(t[3])).sum()
    }

    /// How much of the flow map's motion is grain: what each texel differs from its neighbours'
    /// mean, against the motion itself.
    fn grain(flow: &[Vec<[u8; 4]>]) -> f64 {
        let v = |j: usize, i: usize| {
            let t = flow[j][i];
            (f64::from(t[0]) - 128.0, f64::from(t[1]) - 128.0)
        };
        let (mut rough, mut all) = (0.0, 0.0);
        for j in 2..flow.len() - 2 {
            for i in 2..flow[0].len() - 2 {
                let (x, y) = v(j, i);
                let n = [v(j - 1, i), v(j + 1, i), v(j, i - 1), v(j, i + 1)];
                let mx = n.iter().map(|p| p.0).sum::<f64>() / 4.0;
                let my = n.iter().map(|p| p.1).sum::<f64>() / 4.0;
                rough += (x - mx).powi(2) + (y - my).powi(2);
                all += x * x + y * y;
            }
        }
        rough / all.max(1.0)
    }

    #[test]
    fn stirred_liquid_keeps_whole_eddies_not_grain() {
        // The swirl kept spinning the finest eddies, cell by cell, fed by what the carry smoothed
        // there: after a stir the flow broke up into grain and the liquid looked muddy.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 1.5, sweep);
        run.go(&device, &queue, 2.5, |_| None);
        let g = grain(&run.map(&device, &queue, 0));
        eprintln!("grain {g:.3}");
        assert!(g < GRAIN_MOST, "the flow is grainy: {g:.3}");
    }

    /// How much of the flow map's motion is small eddies: what each texel differs from the mean
    /// of the four places `span` texels from it, against the motion itself.
    fn small_eddies(flow: &[Vec<[u8; 4]>], span: f64) -> f64 {
        let v = |j: usize, i: usize| {
            let t = flow[j][i];
            (f64::from(t[0]) - 128.0, f64::from(t[1]) - 128.0)
        };
        let at = |y: f64, x: f64| {
            let (j, i) = (y as usize, x as usize);
            let (fy, fx) = (y - j as f64, x - i as f64);
            let mix = |a: f64, b: f64, c: f64, d: f64| {
                (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
            };
            let (a, b, c, d) = (v(j, i), v(j, i + 1), v(j + 1, i), v(j + 1, i + 1));
            (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
        };
        let edge = span.ceil() as usize + 1;
        let (mut rough, mut all) = (0.0, 0.0);
        for j in edge..flow.len() - edge {
            for i in edge..flow[0].len() - edge {
                let (x, y) = v(j, i);
                let (fj, fi) = (j as f64, i as f64);
                let n = [
                    at(fj - span, fi),
                    at(fj + span, fi),
                    at(fj, fi - span),
                    at(fj, fi + span),
                ];
                let mx = n.iter().map(|p| p.0).sum::<f64>() / 4.0;
                let my = n.iter().map(|p| p.1).sum::<f64>() / 4.0;
                rough += (x - mx).powi(2) + (y - my).powi(2);
                all += x * x + y * y;
            }
        }
        rough / all.max(1.0)
    }

    /// How steeply the liquid's surface tilts, on average: the height map's slope (red and
    /// green, 128 level) over its texels. The shine is drawn from it.
    fn tilt(height: &[Vec<[u8; 4]>]) -> f64 {
        let slopes: Vec<f64> = height
            .iter()
            .flatten()
            .filter(|t| t[2] > 0)
            .map(|t| (f64::from(t[0]) - 128.0).hypot(f64::from(t[1]) - 128.0))
            .collect();
        slopes.iter().sum::<f64>() / slopes.len() as f64
    }

    /// The size of the eddies [`small_eddies`] is asked for, in the shape's radii.
    const SMALL_EDDY: f32 = 0.13;

    /// The most of a stirred flow's motion that may be grain: whole eddies measure about 0.1,
    /// the grain the finest swirl made about 0.3.
    const GRAIN_MOST: f64 = 0.2;

    #[test]
    fn a_steady_stream_pushes_a_smooth_flow_not_a_spray_of_small_swirls() {
        // Olex 2026-12-13: the right button's jet "creates too much turbulence and looks quite
        // granular". The finger stamped small eddies off each flank as it went (its wake, a look
        // rule matching the processor's small eddies), a constant spray of them under a jet.
        // Now a finger only pushes, and the eddies are what the liquid makes of the push
        // (measured: 0.0027 with the wake, 0.0006 without).
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("nu", 0.3)]);
        // Goo lab's stream: held near the middle, its nozzle pushing at 25 ripples a second.
        let jet = 25.0 * run.host.ripple(&SHAPE);
        run.go(&device, &queue, 1.5, |t| {
            Some(Finger {
                x: -60.0 + 20.0 * t,
                y: 0.0,
                vx: jet + 20.0,
                vy: 0.0,
            })
        });
        let flow = run.map(&device, &queue, 0);
        let fine = small_eddies(&flow, f64::from(SMALL_EDDY / run.liquid.cell()));
        eprintln!("a steady stream's small eddies: {fine:.4}");
        assert!(fine < 0.0012, "a spray of small swirls: {fine:.4}");
    }

    /// A deep, thin-running layer (Olex's Goo lab settings, 2026-12-13) with `turbulence` and
    /// `backscatter`, stirred 2 s and left: its speed and small eddies as the stir ends and every
    /// 2 s after, and its shallowest open texel on the way (the height map's thickness).
    fn deep_layer(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        turbulence: f32,
        backscatter: f32,
    ) -> (Vec<f64>, Vec<f64>, u8) {
        let mut run = Run::new(
            device,
            &[
                ("depth", 30.0),
                ("nu", 0.107),
                ("gravity", 1.0),
                ("stirred_px", 40.0),
                ("detail", 3.67),
                ("turbulence", turbulence),
                ("backscatter", backscatter),
            ],
        );
        run.go(device, queue, 2.0, sweep);
        let (mut speeds, mut fine, mut least) = (Vec::new(), Vec::new(), u8::MAX);
        for _ in 0..4 {
            let flow = run.map(device, queue, 0);
            let ink = run.open(device, queue);
            speeds.push(speed(&flow, &ink));
            fine.push(small_eddies(
                &flow,
                f64::from(SMALL_EDDY / run.liquid.cell()),
            ));
            let height = run.map(device, queue, 2);
            let open = height.iter().flatten().zip(ink.iter().flatten());
            least = least.min(
                open.filter(|(_, i)| i[3] > 0)
                    .map(|(t, _)| t[2])
                    .min()
                    .unwrap(),
            );
            run.go(device, queue, 2.0, |_| None);
        }
        (speeds, fine, least)
    }

    #[test]
    fn a_deep_layers_own_eddies_break_its_big_swirls_up_and_backscatter_keeps_it_lively() {
        // Olex 2026-12-13: with no swirl keeper the liquid "settles into 2 or 3 big swirls" that
        // "don't vanish easily": a flow that is only 2D hands its energy to ever bigger swirls
        // and nothing breaks them. A real layer 30 mm deep is 3D too, and its own eddies mix it
        // (Elder's eddy viscosity, Turbulence 1): measured, 6.1 against 12.0 eight seconds on.
        let (device, queue, _turn) = device();
        let (none, _, _) = deep_layer(&device, &queue, 0.0, 0.0);
        let (real, _, least) = deep_layer(&device, &queue, 1.0, 0.0);
        eprintln!("only 2D {none:.1?}, its eddies too {real:.1?}");
        assert!(
            real[3] < 0.7 * none[3],
            "its eddies broke nothing up: {real:?} {none:?}"
        );
        assert!(least > 150, "a swirl's middle emptied: {least}");
        // What the eddies take a share comes back as swirls as wide as the layer is deep
        // (stochastic backscatter), so the liquid stays lively: left alone it keeps more of its
        // motion than with none given back. Even at twice what they took (a cheat) the flow only
        // calms once the stir ends, and no swirl's middle empties.
        let (speeds, _, least) = deep_layer(&device, &queue, 1.0, 2.0);
        eprintln!("given back twice {speeds:.2?}, shallowest {least}");
        assert!(
            speeds[3] > 1.1 * real[3],
            "it kept no more of its motion: {speeds:?} {real:?}"
        );
        for pair in speeds.windows(2) {
            assert!(pair[1] < pair[0], "left alone it sped up: {speeds:?}");
        }
        assert!(least > 150, "a swirl's middle emptied: {least}");
    }

    /// How unevenly deep the liquid is: the height map's thickness (blue) over the open cells,
    /// its standard deviation.
    fn unevenness(blue: impl Iterator<Item = u8>) -> f64 {
        let v: Vec<f64> = blue.map(f64::from).collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    }

    /// The share of the open texels whose thickness hit the height map's ends, over 3 s of a
    /// stream at Stream 3 (25 of Goo lab's 31.7 px widths a second) on Olex's Goo lab layer
    /// (2026-12-13) with `more` settings: a ripped layer, emptied in spots and heaped in others.
    fn ripped(device: &wgpu::Device, queue: &wgpu::Queue, more: &[(&str, f32)]) -> f64 {
        let mut set = vec![
            ("detail", 1.89),
            ("stirred_px", 31.7),
            ("flow", 0.5),
            ("gravity", 1.0),
        ];
        set.extend_from_slice(more);
        let mut run = Run::new(device, &set);
        run.jet = (3.0 * 25.0 * 31.7, 0.0);
        let (mut ends, mut open) = (0usize, 0usize);
        for _ in 0..6 {
            run.go(device, queue, 0.5, round_fast);
            let height = run.map(device, queue, 2);
            let ink = run.open(device, queue);
            for (t, i) in height.iter().flatten().zip(ink.iter().flatten()) {
                if i[3] > 0 {
                    open += 1;
                    if t[2] <= 65 || t[2] >= 254 {
                        ends += 1;
                    }
                }
            }
        }
        ends as f64 / open as f64
    }

    #[test]
    fn a_strong_stream_never_rips_the_layer() {
        // Olex 2026-12-13: a strong stream "rips into bursts where high velocity areas meet".
        // At Stream 3 the flow crossed about 25 cells a step, past what carrying the mass across
        // cells and pressing it back hold. A frame the flow would cross more than 4 cells in is
        // now stepped in parts. Measured: 0.115 of the layer at the map's ends before, 0 now.
        let (device, queue, _turn) = device();
        let more = [
            ("depth", 26.7),
            ("nu", 1.285),
            ("turbulence", 0.0),
            ("backscatter", 0.0),
        ];
        let share = ripped(&device, &queue, &more);
        eprintln!("a strong stream: {share:.4} of the layer at the map's ends");
        assert!(share < 0.001, "the layer ripped: {share:.4}");
    }

    #[test]
    fn backscatter_at_its_most_never_rips_a_deep_layer() {
        // Olex 2026-12-13: on a layer deeper than about 1 mm Backscatter "completely rips the
        // liquid". Its kick was a new random field every step, as strong as all the eddies' take
        // at once: it flickered, and where much was taken it spiked the flow past 100 radii a
        // second. It now drifts on smoothly over SCATTER_TIME, as weak a step as that makes it.
        // Measured at his settings, Backscatter 2, the open texels at the map's ends over 3 s:
        // 0.0075 before, 0 now.
        let (device, queue, _turn) = device();
        let more = [
            ("depth", 4.6),
            ("nu", 0.005),
            ("turbulence", 5.0),
            ("backscatter", 2.0),
        ];
        let share = ripped(&device, &queue, &more);
        eprintln!("backscatter at its most: {share:.4} of the layer at the map's ends");
        assert!(share < 0.001, "the layer ripped: {share:.4}");
    }

    #[test]
    fn a_stream_into_a_thick_deep_liquid_never_runs_away() {
        // Olex 2026-12-13: "high values [of Viscosity] break the liquid and make it collapse
        // entirely". Friction is solved on the pressure's coarser grids too, and a coarser cell
        // counted as liquid where half its finer cells were walls: so thick (ν dt / h² in the
        // hundreds) the coarser grids' answer beside the walls overshot, more each cycle, and the
        // flow there grew by half again a step. A coarser cell is now liquid only where all its
        // finer cells are. Measured, the fastest texel of the flow map a second on: 127 (all it
        // holds) before, 3.2 now.
        let (device, queue, _turn) = device();
        for nu in [1000.0, 5000.0] {
            let mut run = Run::new(
                &device,
                &[
                    ("depth", 30.0),
                    ("nu", nu),
                    ("gravity", 1.0),
                    ("stirred_px", 40.0),
                    ("detail", 3.67),
                    ("backscatter", 0.0),
                ],
            );
            run.jet = (0.26 * 25.0 * 40.0, 0.0);
            run.go(&device, &queue, 1.0, |_| {
                Some(Finger {
                    x: -60.0,
                    y: 0.0,
                    vx: 0.0,
                    vy: 0.0,
                })
            });
            let flow = run.map(&device, &queue, 0);
            let fastest = flow
                .iter()
                .flatten()
                .map(|t| (f64::from(t[0]) - 128.0).hypot(f64::from(t[1]) - 128.0))
                .fold(0.0, f64::max);
            let height = run.map(&device, &queue, 2);
            let ink = run.open(&device, &queue);
            let thick: Vec<u8> = height
                .iter()
                .flatten()
                .zip(ink.iter().flatten())
                .filter(|(_, i)| i[3] > 0)
                .map(|(t, _)| t[2])
                .collect();
            let (lo, hi) = (thick.iter().min().unwrap(), thick.iter().max().unwrap());
            eprintln!("Viscosity {nu}: fastest {fastest:.1}, thickness {lo}..{hi}");
            assert!(fastest < 60.0, "Viscosity {nu} ran away: {fastest:.1}");
            assert!(hi - lo < 20, "Viscosity {nu} heaped up: {lo}..{hi}");
        }
    }

    #[test]
    fn ink_a_jet_pours_on_a_fine_grid_stays_whole_not_specks() {
        // Olex 2026-12-13: at Detail 1 a stream's ink "glitches out of that spot and fills the
        // whole shape". The ink's spread was the old ink's, added where the flow had carried
        // other ink to: on a fine grid the flow moves it several cells a step, and it scattered
        // into specks of every colour. Measured, texels unlike all their neighbours: 0.000 now,
        // 0.56 before.
        let (device, queue, _turn) = device();
        let mut run = Run::new(
            &device,
            &[
                ("depth", 30.0),
                ("nu", 0.107),
                ("gravity", 1.0),
                ("stirred_px", 40.0),
                ("detail", 1.0),
                ("ink_spread", 0.44),
                ("ink_pour", 1.0),
                ("b1_random", 1.0),
            ],
        );
        run.jet = (0.26 * 25.0 * 40.0, 0.0);
        run.ink = Some(0xFF20_C0E0_u32 as i32);
        run.go(&device, &queue, 2.0, |_| {
            Some(Finger {
                x: -60.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
            })
        });
        let ink = run.map(&device, &queue, 1);
        let (rows, cols) = (ink.len(), ink[0].len());
        let (mut specks, mut inked) = (0usize, 0usize);
        for j in 1..rows - 1 {
            for i in 1..cols - 1 {
                let here = ink[j][i];
                if here[3] < 64 {
                    continue;
                }
                inked += 1;
                let unlike = |t: [u8; 4]| {
                    (0..3)
                        .map(|k| (i32::from(t[k]) - i32::from(here[k])).abs())
                        .max()
                        .unwrap()
                        > 48
                };
                if [ink[j - 1][i], ink[j + 1][i], ink[j][i - 1], ink[j][i + 1]]
                    .into_iter()
                    .all(unlike)
                {
                    specks += 1;
                }
            }
        }
        let share = specks as f64 / inked.max(1) as f64;
        eprintln!("a jet's ink on a fine grid: {inked} inked texels, specks {share:.4}");
        assert!(inked > 100, "the jet poured no ink: {inked}");
        assert!(share < 0.002, "the ink scattered into specks: {share:.4}");
    }

    #[test]
    fn inside_a_jets_swirls_no_spot_reads_as_still_water() {
        // Olex 2026-12-13: a jet's two swirls each showed "2 dark dots from left and right". Flow
        // clear and glow read how stirred the water is from its shear, which a swirl's own and
        // its neighbour's cancel to nothing at a spot either side of its middle: read at that
        // instant, those spots were still water. Ink shows the stretch it went through on its
        // way, and the water flows on through them: the remembered shear (the flow map's alpha)
        // has no such spots. Measured, the least shear within the swirls over its middle value:
        // 0.09 read at that instant, 0.54 remembered (2.5 s into the stream).
        let (device, queue, _turn) = device();
        let mut run = Run::new(
            &device,
            &[
                ("depth", 30.0),
                ("nu", 0.107),
                ("gravity", 1.0),
                ("stirred_px", 40.0),
                ("detail", 3.67),
            ],
        );
        run.flow_px = 40.0;
        // Goo lab's stream at Olex's strength (0.26), held still, its nozzle pointing right.
        run.jet = (0.26 * 25.0 * 40.0, 0.0);
        run.go(&device, &queue, 2.5, |_| {
            Some(Finger {
                x: -60.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
            })
        });
        let flow = run.map(&device, &queue, 0);
        let ink = run.open(&device, &queue);
        let (rows, cols) = (flow.len(), flow[0].len());
        // The flow (across, down) and the shear remembered, square-rooted (alpha).
        let v = |j: usize, i: usize| {
            let t = flow[j][i];
            (
                f64::from(t[0]) - 128.0,
                f64::from(t[1]) - 128.0,
                f64::from(t[3]),
            )
        };
        let span = 2;
        let (mut swirl, mut now, mut kept) = (Vec::new(), Vec::new(), Vec::new());
        for j in span + 1..rows - span - 1 {
            for i in span + 1..cols - span - 1 {
                let open = (j - span - 1..=j + span + 1)
                    .all(|y| (i - span - 1..=i + span + 1).all(|x| ink[y][x][3] > 0));
                if !open {
                    continue;
                }
                let (r, l, d, u) = (
                    v(j, i + span),
                    v(j, i - span),
                    v(j + span, i),
                    v(j - span, i),
                );
                let (dx, dy) = ((r.0 - l.0, r.1 - l.1), (d.0 - u.0, d.1 - u.1));
                swirl.push((dx.1 - dy.0).abs());
                let slide = dx.1 + dy.0;
                now.push((2.0 * (dx.0 * dx.0 + dy.1 * dy.1) + slide * slide).sqrt());
                kept.push(v(j, i).2.powi(2));
            }
        }
        let most = swirl.iter().copied().fold(0.0, f64::max);
        let least_over_middle = |s: &[f64]| {
            let mut x: Vec<f64> = s
                .iter()
                .zip(&swirl)
                .filter(|(_, w)| **w > 0.3 * most)
                .map(|(a, _)| *a)
                .collect();
            x.sort_by(f64::total_cmp);
            x[0] / x[x.len() / 2]
        };
        let (now, kept) = (least_over_middle(&now), least_over_middle(&kept));
        eprintln!(
            "least over middle within the swirls: at that instant {now:.2}, remembered {kept:.2}"
        );
        assert!(
            now < 0.15,
            "the jet's swirls had no still spots to remove: {now:.2}"
        );
        assert!(kept > 0.4, "still spots within the swirls: {kept:.2}");
    }

    #[test]
    fn stirred_for_long_the_liquid_stays_as_deep() {
        // Olex 2026-12-12: the liquid on the graphics card went dim after the first stirs. Its
        // depth was made anew each step from a pressure whose level drifted: stirred 13 s, it
        // lost a sixth (the depth map's 160 at rest fell to 135), and the glow that follows the
        // depth faded with it. Now the liquid's mass moves and is never made or lost.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 0.5, |_| None);
        let deep = |run: &Run| {
            let ink = run.open(&device, &queue);
            let height = run.map(&device, &queue, 2);
            let open: Vec<f32> = height
                .iter()
                .flatten()
                .zip(ink.iter().flatten())
                .filter(|(_, i)| i[3] > 0)
                .map(|(t, _)| f32::from(t[2]))
                .collect();
            open.iter().sum::<f32>() / open.len() as f32
        };
        let at_rest = deep(&run);
        run.go(&device, &queue, 13.0, sweep);
        run.go(&device, &queue, 2.0, |_| None);
        let stirred = deep(&run);
        assert!(
            (stirred - at_rest).abs() < 0.03 * at_rest,
            "deep {at_rest} at rest, {stirred} after 13 s stirred"
        );
    }

    /// The liquid's open cells' thickness (the height map's blue), mean and standard deviation.
    fn thickness(run: &Run, device: &wgpu::Device, queue: &wgpu::Queue) -> (f64, f64) {
        let ink = run.open(device, queue);
        let height = run.map(device, queue, 2);
        let open: Vec<f64> = height
            .iter()
            .flatten()
            .zip(ink.iter().flatten())
            .filter(|(_, i)| i[3] > 0)
            .map(|(t, _)| f64::from(t[2]))
            .collect();
        let mean = open.iter().sum::<f64>() / open.len() as f64;
        let sd = (open.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / open.len() as f64).sqrt();
        (mean, sd)
    }

    #[test]
    fn detail_draws_the_same_liquid_finer_or_coarser() {
        // Detail is how finely the liquid is drawn, not what it is: stirred the same way on
        // cells 1.3, 1.82 and 2.6 px across, it runs as fast, stays as deep and heaps up alike.
        let (device, queue, _turn) = device();
        let read = |detail: f32| {
            let mut run = Run::new(&device, &[("detail", detail)]);
            run.go(&device, &queue, 1.5, sweep);
            let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            let (_, heaped) = thickness(&run, &device, &queue);
            run.go(&device, &queue, 1.5, |_| None);
            let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            let (deep, _) = thickness(&run, &device, &queue);
            let [_, _, nx, ny] = run.liquid.grid();
            eprintln!(
                "detail {detail}: {nx}×{ny} cells, speed {stirred:.1} stirred, {later:.1} later, \
                 heaped {heaped:.1}, deep {deep:.1}"
            );
            (stirred, later, heaped, deep, nx)
        };
        let fine = read(1.3);
        let usual = read(1.82);
        let coarse = read(2.6);
        assert!(fine.4 > usual.4 && usual.4 > coarse.4, "the grids differ");
        for other in [fine, coarse] {
            let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by * b;
            assert!(
                near(other.0, usual.0, DETAIL_APART),
                "stirred speed {:.1} against {:.1}",
                other.0,
                usual.0
            );
            assert!(
                near(other.1, usual.1, DETAIL_APART),
                "later speed {:.1} against {:.1}",
                other.1,
                usual.1
            );
            assert!(
                near(other.2, usual.2, DETAIL_HEAPS_APART),
                "heaped {:.1} against {:.1}",
                other.2,
                usual.2
            );
            assert!(
                near(other.3, usual.3, 0.02),
                "deep {:.1} against {:.1}",
                other.3,
                usual.3
            );
        }
    }

    /// How wide the whirls of a flow map are, in its texels: as wide as those of an even flow that
    /// turns as much for its speed (λ = 2π √(Σ|v|² / Σω²)).
    fn whirls(flow: &[Vec<[u8; 4]>], open: &[Vec<[u8; 4]>]) -> f64 {
        let v = |j: usize, i: usize| [0, 1].map(|k| f64::from(flow[j][i][k]) - 128.0);
        let (mut motion, mut turn) = (0.0, 0.0);
        for j in 1..flow.len() - 1 {
            for i in 1..flow[0].len() - 1 {
                let around = [(j, i), (j - 1, i), (j + 1, i), (j, i - 1), (j, i + 1)];
                if around.iter().any(|&(y, x)| open[y][x][3] == 0) {
                    continue;
                }
                let curl =
                    (v(j, i + 1)[1] - v(j, i - 1)[1] - v(j + 1, i)[0] + v(j - 1, i)[0]) / 2.0;
                motion += v(j, i)[0].powi(2) + v(j, i)[1].powi(2);
                turn += curl * curl;
            }
        }
        std::f64::consts::TAU * (motion / turn.max(1e-9)).sqrt()
    }

    #[test]
    fn a_throws_swirls_are_as_wide_as_their_setting_says_in_a_dot_and_in_a_shape() {
        // Olex 2026-12-24: "swipelys feature size does not seem to affect my swirls": what a snap
        // threw up was always 0.2 to 0.4 of the dot wide.
        let (device, queue, _turn) = device();
        let mut host = Host::default();
        host.step(1.0 / 60.0, &SHAPE, None);
        let motion = host.input().look.motion;
        let [made, wide, widest] = [3.85, 8.0, 16.0].map(|cells| {
            let (mut liquid, mut i, layer) = swipelys_dot(&device);
            i.look.motion = motion;
            i.swirl_width = cells * 2.0 * engine::fluid::FluidCore::MIN_R / i.cells as f32;
            // At rest, then thrown, and the step after.
            i.tick_ax[0] = 400.0 * i.r;
            for thrown in [0, 0, 1, 0] {
                i.tick_n = thrown;
                liquid.step(&device, &queue, &i, &layer).unwrap();
            }
            let maps = [0, 2].map(|m| texels(&device, &queue, liquid.maps().unwrap()[m]));
            let dot = whirls(&maps[0], &maps[1]);
            let mut run = Run::new(&device, &[("snap_swirl", cells)]);
            run.go(&device, &queue, 0.1, |_| None);
            run.host.burst();
            run.go(&device, &queue, 0.1, |_| None);
            let shape = whirls(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            eprintln!("{cells} cells: a dot's whirls {dot:.1} cells wide, a shape's {shape:.1}");
            [dot, shape]
        });
        // (The dot is 15 cells across, and thrown as one whole besides: its whirls grow less.)
        for (k, most) in [(0, 1.4), (1, 2.0)] {
            assert!(wide[k] > 1.1 * made[k], "{wide:?} {made:?}");
            assert!(widest[k] > most * made[k], "{widest:?} {made:?}");
        }
    }

    /// How far apart two Details' flows may be (a share of the usual Detail's).
    const DETAIL_APART: f64 = 0.1;
    /// How far apart two Details' heaps may be.
    const DETAIL_HEAPS_APART: f64 = 0.15;

    #[test]
    fn a_slow_screen_never_makes_the_liquid_run_away() {
        // Stepped once a frame shown, a screen at 20 frames a second made steps of 1/20 s:
        // stirred with a wide reach (60 px) the layer emptied patches of cells in one
        // step, its mass grew a thousandfold and every cell ran as fast as the flow map holds
        // (121 of 127 a second after the stir began), at any Gravity. A frame that long is now
        // stepped in parts.
        let (device, queue, _turn) = device();
        for gravity in [0.01, 1.0] {
            let mut run = Run::new(&device, &[("stirred_px", 60.0), ("gravity", gravity)]);
            run.flow_px = 60.0;
            run.frames = 20.0;
            run.go(&device, &queue, 3.0, sweep);
            let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            let (deep, _) = thickness(&run, &device, &queue);
            run.go(&device, &queue, 2.0, |_| None);
            let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            eprintln!("gravity {gravity}: stirred {stirred:.1}, later {later:.1}, deep {deep:.1}");
            assert!(stirred < 70.0, "the stirred flow ran away: {stirred:.1}");
            assert!(
                later < stirred,
                "left alone it sped up: {stirred:.1} to {later:.1}"
            );
        }
    }

    /// The mass the liquid holds past its rest, a cell: the mean of ρ − 1 where the ink's map
    /// has liquid, which stays what it was at rest (about 0) in a liquid that makes and loses
    /// none.
    fn spare_mass(run: &Run, device: &wgpu::Device, queue: &wgpu::Queue) -> f64 {
        let mass = texels(device, queue, run.liquid.mass().unwrap());
        let ink = run.open(device, queue);
        let (mut sum, mut open) = (0.0, 0usize);
        for (j, row) in mass.iter().enumerate() {
            for (i, m) in row.iter().enumerate() {
                if ink[j][i][3] > 0 {
                    sum += f64::from(f32::from_le_bytes(*m));
                    open += 1;
                }
            }
        }
        sum / open as f64
    }

    /// How far the mean mass may read off in a level liquid, and in a torn or sloshing one.
    /// (The ink's map marks the walls beside the liquid as open too; each of those gives what it
    /// holds back to the liquid, so holds none at rest.)
    const MASS_KEPT: f64 = 0.01;
    const MASS_KEPT_TORN: f64 = 0.1;

    /// Olex's settings in Goo lab on 2026-12-13, but Gravity.
    const OLEXS: [(&str, f32); 5] = [
        ("stirred_px", 24.8),
        ("detail", 2.0),
        ("nu", 0.3),
        ("flow", 2.0),
        ("depth", 30.0),
    ];

    #[test]
    fn gravity_turned_up_on_a_shaken_liquid_makes_no_mass() {
        // Olex 2026-12-13: "putting Gravity at 1 makes it freak out very violently and then it
        // breaks in the end". Shaken at Gravity 0.003 the layer tears (dry patches, heaps of
        // four to six times its depth); where the flow pulled apart by more than a cell a step,
        // the carry asked cells for more than they held and filled the gap from nothing: this
        // shake left 3.5 times the liquid's mass over, and with Gravity then put to 1 the stiff
        // layer threw that about and it grew to 6e10 times, the flow map full. Now the carry
        // can't ask a cell for more than it holds, and the pressure pushes the flow by the
        // mass it moved.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &OLEXS);
        run.frames = 144.0;
        run.go(&device, &queue, 0.1, |_| None);
        let rest = spare_mass(&run, &device, &queue);
        run.shake = 300.0;
        run.go(&device, &queue, 1.0, |_| None);
        let shaken = spare_mass(&run, &device, &queue) - rest;
        let (_, heaped) = thickness(&run, &device, &queue);
        for k in 0..20 {
            let depth = run.host.layer().depth;
            set_gravity(
                &mut run.host,
                0.003 * (1.0f32 / 0.003).powf((k + 1) as f32 / 20.0),
                depth,
            );
            run.go(&device, &queue, 0.015, |_| None);
        }
        run.shake = 0.0;
        run.go(&device, &queue, 1.0, |_| None);
        let heavy = spare_mass(&run, &device, &queue) - rest;
        let fast = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        let (_, level) = thickness(&run, &device, &queue);
        eprintln!(
            "shaken: mass {shaken:+.4}, heaped {heaped:.1}; heavy: mass {heavy:+.4}, speed \
             {fast:.1}, heaped {level:.1}"
        );
        assert!(heaped > 30.0, "the shake hardly heaped it: {heaped:.1}");
        assert!(
            shaken.abs() < MASS_KEPT_TORN,
            "shaken, its mass is off by {shaken:+.3}"
        );
        assert!(
            heavy.abs() < MASS_KEPT,
            "made heavy, its mass is off by {heavy:+.4}"
        );
        assert!(fast < 100.0, "made heavy, it runs away: {fast:.1}");
        assert!(level < 5.0, "made heavy, it never levels: {level:.1}");
    }

    #[test]
    fn a_heavy_liquid_stirred_behind_another_window_makes_no_mass() {
        // The same fault with nothing shaken: at Gravity 1, behind another window (4 frames a
        // second, each three steps of 1/60 s), a fast stir tore the layer and it ended with 28
        // times its mass over, heaped and the flow map full.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &OLEXS);
        let depth = run.host.layer().depth;
        set_gravity(&mut run.host, 1.0, depth);
        run.go(&device, &queue, 0.1, |_| None);
        let rest = spare_mass(&run, &device, &queue);
        run.frames = 4.0;
        run.go(&device, &queue, 3.0, round_fast);
        let stirred = spare_mass(&run, &device, &queue) - rest;
        run.go(&device, &queue, 1.0, |_| None);
        let later = spare_mass(&run, &device, &queue) - rest;
        let fast = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        let (_, level) = thickness(&run, &device, &queue);
        eprintln!(
            "stirred: mass {stirred:+.4}; later: mass {later:+.4}, speed {fast:.1}, heaped \
             {level:.1}"
        );
        assert!(
            stirred.abs() < MASS_KEPT_TORN && later.abs() < MASS_KEPT_TORN,
            "its mass is off by {stirred:+.4} stirred, {later:+.4} later"
        );
        assert!(level < 10.0, "left alone it never levels: {level:.1}");
    }

    #[test]
    fn a_swirls_middle_dips_only_as_deep_as_its_spin_asks() {
        // Olex 2026-12-13: a sloshed liquid filled with dark dots, "like chia seeds in water".
        // Each was a swirl's middle emptied almost dry (5 % of the layer left a second and a
        // half after a stir): the swirl keeper, a look rule copied from the processor's liquid,
        // spun small eddies up to about 2.4 times what the stir left them, and a spinning
        // layer's middle sinks with its spin squared. Gone, a swirl turns only as fast as the
        // stir and the liquid's own physics leave it, and its middle dips a little.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 2.0, sweep);
        run.go(&device, &queue, 1.5, |_| None);
        let ink = run.open(&device, &queue);
        let least = run
            .map(&device, &queue, 2)
            .iter()
            .flatten()
            .zip(ink.iter().flatten())
            .filter(|(_, i)| i[3] > 0)
            .map(|(t, _)| t[2])
            .min()
            .unwrap();
        // The height map's thickness: 64 + 191 × (0.5 + 0.8 × (depth − 1)) eased into 64..255,
        // so 72 is 0.4 of the layer left (measured 0.49; with the keeper 0.05, the map's floor).
        eprintln!("shallowest a second and a half after a stir: {least} (rest 159)");
        assert!(least >= 72, "a swirl's middle emptied: {least}");
    }

    #[test]
    fn a_thin_liquid_holds_at_every_wave_speed() {
        // The same setting as Vinyl's gas, and the same solver, so it holds over the same range
        // (Olex 2026-12-27: one Wave speed that works in one app and breaks another is "diverging
        // behavior"): a liquid as thin as can be, on a layer so deep the glass hardly slows it.
        let (device, queue, _turn) = device();
        for wave in [2.0, 21.0, 120.0, 499.0] {
            let set = [
                ("wave", wave),
                ("nu", 0.005),
                ("depth", 30.0),
                ("flow", 1.0),
            ];
            let mut run = Run::new(&device, &set);
            run.go(&device, &queue, 1.0, sweep);
            let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            // Long enough that a slosh handing its heaps' energy back to the flow is past.
            run.go(&device, &queue, 3.0, |_| None);
            let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            let spare = spare_mass(&run, &device, &queue);
            eprintln!("wave {wave}: stirred {stirred:.1}, later {later:.1}, spare {spare:.4}");
            assert!(later < stirred, "wave {wave}: {stirred} then {later}");
            assert!(spare.abs() < 0.02, "wave {wave}: mass {spare}");
        }
    }

    #[test]
    fn a_stiff_layer_on_a_fine_grid_stays_whole() {
        // The stiffest layer the settings make on the finest grid (Gravity 1, cells 0.5 px, the
        // waves crossing 60 cells a step and more), stirred on a slow screen: with nothing
        // holding it softer than it is, it levels and calms.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("detail", 0.5), ("gravity", 1.0)]);
        run.frames = 30.0;
        run.go(&device, &queue, 2.0, sweep);
        let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        let (_, heaped) = thickness(&run, &device, &queue);
        run.go(&device, &queue, 1.0, |_| None);
        let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        eprintln!("stiff and fine: stirred {stirred:.1}, heaped {heaped:.1}, later {later:.1}");
        assert!(stirred < 60.0, "the stirred flow ran away: {stirred:.1}");
        assert!(
            later < stirred,
            "left alone it sped up: {stirred:.1} to {later:.1}"
        );
        assert!(
            heaped < 4.0,
            "under the Earth's gravity it heaped up: {heaped:.1}"
        );
    }

    /// How thick the water is drawn at a height map's texel `t` whose cell the text's zone
    /// covers `cover` of, rest depths: its blue is the water's, the dip the look draws there
    /// `rise` of a rest depth under the zone (1 less Text depth, at its thinnest).
    fn water(t: [u8; 4], cover: f32, rise: f32) -> f32 {
        let thick = (f32::from(t[2]) - 64.0) / 191.0;
        let surface = (thick - 0.5) / 0.8 + 1.0;
        surface - cover * rise
    }

    /// No water at texel `t` at Text depth 0, its cell `cover` in the zone: dry land.
    fn dry(t: [u8; 4], cover: f32) -> bool {
        water(t, cover, 0.98) < 0.05
    }

    /// Text over the middle of the shape, as an app draws it (one spot a px, the shape's size):
    /// a bar `w` × `h` px, fully covered.
    fn text_bar(run: &mut Run, w: u32, h: u32) {
        let (tw, th) = ((2.0 * SHAPE.hx) as u32, (2.0 * SHAPE.hy) as u32);
        let cover: Vec<u8> = (0..tw * th)
            .map(|k| {
                let (x, y) = (
                    (k % tw) as i32 - tw as i32 / 2,
                    (k / tw) as i32 - th as i32 / 2,
                );
                if x.unsigned_abs() < w / 2 && y.unsigned_abs() < h / 2 {
                    255
                } else {
                    0
                }
            })
            .collect();
        run.host.set_text(tw, th, &cover);
    }

    #[test]
    fn at_depth_1_the_text_leaves_the_liquid_as_it_is() {
        // Olex 2026-12-17: "if depth is 1 that means depth for or text and icons is disbled
        // completely". The liquid, stirred the same, is the same with text on it as without.
        let (device, queue, _turn) = device();
        let stirred = |text: bool| {
            let mut run = Run::new(&device, &[("gravity", 0.1), ("shallow", 1.0)]);
            if text {
                text_bar(&mut run, 100, 30);
            }
            run.go(&device, &queue, 1.0, sweep);
            (run.map(&device, &queue, 0), run.map(&device, &queue, 2))
        };
        let (plain, over) = (stirred(false), stirred(true));
        assert!(plain == over, "the text changed the liquid");
    }

    /// A finger swept to and fro beside a text bar (100 × 30 px, just off the finger's path) at
    /// Shallows › Depth `depth`: how far the water over the bar's middle (|x| < 40 px, |y| <
    /// 6 px) stands off its rest (as much as has flowed in or out), summed over its cells and
    /// the last half second; and the highest the water stands anywhere.
    fn flow_over_the_text(device: &wgpu::Device, queue: &wgpu::Queue, depth: f32) -> (f32, f32) {
        let mut run = Run::new(device, &[("gravity", 0.1), ("shallow", depth)]);
        text_bar(&mut run, 100, 30);
        let beside = |t: f32| sweep(t).map(|f| Finger { y: 38.0, ..f });
        run.go(device, queue, 1.0, beside);
        let (mut sum, mut top) = (0.0, 0f32);
        for k in 0..5 {
            run.go(device, queue, 0.1, |t| beside(1.0 + 0.1 * k as f32 + t));
            let flow = run.map(device, queue, 0);
            let height = run.map(device, queue, 2);
            let [rx, ry, nx, ny] = run.liquid.grid();
            let r = run.host.ripple(&SHAPE);
            for (j, row) in flow.iter().enumerate() {
                for (i, t) in row.iter().enumerate() {
                    let x = ((i as f32 - 0.5) / nx * 2.0 - 1.0) * r * rx;
                    let y = ((j as f32 - 0.5) / ny * 2.0 - 1.0) * r * ry;
                    if x.abs() < 40.0 && y.abs() < 6.0 {
                        let _ = t;
                        sum += (f32::from(height[j][i][2]) - 159.0).abs();
                    }
                    top = top.max(f32::from(height[j][i][2]));
                }
            }
        }
        (sum, top)
    }

    #[test]
    fn the_liquid_goes_round_text_at_depth_0_and_gets_over_it_the_more_the_deeper() {
        // Olex 2026-12-17: "where depth is 0, water cant pass there, so it naturally avoids that
        // zone, and if theres some depth it can pass, but if its very shallow, its harder for
        // liquid to squeeze in". The text's zone is a floor under the liquid as deep as Depth:
        // a side passes only as much as the water's depth across it, and thin water rubs hard.
        let (device, queue, _turn) = device();
        let runs: Vec<(f32, (f32, f32))> = [0.0f32, 0.2, 0.5, 1.0]
            .iter()
            .map(|&d| (d, flow_over_the_text(&device, &queue, d)))
            .collect();
        for (d, (flow, top)) in &runs {
            eprintln!("depth {d}: water moved over the text {flow:.1}, highest water {top}");
        }
        let flow = |k: usize| runs[k].1 .0;
        assert!(
            flow(3) > 50.0,
            "with no depth taken water moves over the text: {}",
            flow(3)
        );
        assert!(
            flow(0) < 0.02 * flow(3),
            "at depth 0 none gets in or out: {} of {}",
            flow(0),
            flow(3)
        );
        assert!(
            flow(0) <= flow(1) && flow(1) <= flow(2) && flow(2) <= flow(3),
            "the deeper the more gets in: {runs:?}"
        );
        // And it pushes no water off the text to pile round it (the old double depth).
        let (plain_top, zero_top) = (runs[3].1 .1, runs[0].1 .1);
        assert!(
            zero_top <= plain_top + 8.0,
            "no water piled round the text: {zero_top} against {plain_top}"
        );
    }

    #[test]
    fn sealed_the_liquid_goes_round_text_and_settles() {
        // The review of 2026-12-22: Wave speed at its end (sealed) with text at Depth 0. What a
        // cell's flow packed was counted through every side whole, while the pressure moves
        // nothing through a side the text's floor shuts: a cell with all four shut asked for a
        // pressure without end, and the liquid round the text broke.
        let (device, queue, _turn) = device();
        // The mean speed squared, stirred and 1.5 s on.
        let settles = |depth: f32| {
            let mut run = Run::new(&device, &[("wave", 500.0), ("shallow", depth)]);
            text_bar(&mut run, 100, 30);
            [1.0, 1.5].map(|secs| {
                run.go(&device, &queue, secs, |t| {
                    let f = Finger {
                        y: 38.0,
                        ..sweep(t)?
                    };
                    (secs < 1.2).then_some(f)
                });
                let all = super::cells(&device, &queue, run.liquid.read().unwrap());
                assert!(all.iter().flatten().flatten().all(|v| v.is_finite()));
                super::energy(&all)
            })
        };
        let [plain, round, over] = [1.0, 0.0, 0.3].map(settles);
        eprintln!("no text {plain:?}, depth 0 {round:?}, depth 0.3 {over:?}");
        for [stirred, later] in [round, over] {
            assert!(stirred > 0.1 * plain[0], "it was stirred");
            assert!(stirred < 2.0 * plain[0], "no harder than without the text");
            assert!(later < 0.9 * stirred, "it settles: {stirred}, then {later}");
        }
    }

    #[test]
    fn inks_spread_as_far_as_spread_says_on_any_grid() {
        // The review of 2026-12-22: a substep's spread was held to a quarter of a cell's area
        // and no substeps were added for it, so Spread's upper end did nothing on a fine grid,
        // nor under a narrow pour (`Host::settled` held it there).
        let (device, queue, _turn) = device();
        // How much wider (mean squared distance from its middle, px²) 0.25 s makes a drop.
        let widened = |detail: f32, feature: f32| {
            let set = [
                ("ink_spread", 5.0),
                ("detail", detail),
                ("stirred_px", feature),
                ("ink_fade", 0.0),
            ];
            let mut run = Run::new(&device, &set);
            run.host.pour(&SHAPE, (0.0, 0.0), 0xFF20_60FFu32 as i32);
            run.go(&device, &queue, 0.05, |_| None);
            run.host.pour(&SHAPE, (0.0, 0.0), 0);
            run.go(&device, &queue, 0.05, |_| None);
            let wide = |run: &mut Run| {
                let ink = layer_texels(&device, &queue, run.liquid.fields().unwrap(), 0);
                let [rx, ry, ..] = run.liquid.grid();
                let px = run.host.input_mut().r;
                let h = run.liquid.cell();
                let (mut all, mut far) = (0.0, 0.0);
                for (j, row) in ink.iter().enumerate() {
                    for (k, c) in row.iter().enumerate() {
                        let x = ((k as f32 - 0.5) * h - rx) * px;
                        let y = ((j as f32 - 0.5) * h - ry) * px;
                        all += c[3];
                        far += c[3] * (x * x + y * y);
                    }
                }
                far / all
            };
            let before = wide(&mut run);
            run.go(&device, &queue, 0.25, |_| None);
            wide(&mut run) - before
        };
        let runs = [(3.0, 30.0), (0.75, 30.0), (0.75, 8.0)].map(|(d, f)| widened(d, f));
        eprintln!("wider by {runs:?} px²");
        for w in &runs[1..] {
            assert!((w / runs[0] - 1.0).abs() < 0.15, "{runs:?}");
        }
    }

    #[test]
    fn letters_grown_and_shrunk_merge_into_one_zone_that_follows_them() {
        // Olex 2026-12-16: "grow it and then shrink merged, so our mask can follow our letters
        // precisely if we want". Two letters (bars 10 px apart) at Text depth 0 with a hard edge
        // and no margin: at Grow 0 each is its own land with water between; grown 8 and shrunk 8
        // the gap between them closes, while their outer sides stay where the letters end.
        let (device, _queue, _turn) = device();
        let land = |grow: f32| {
            let mut run = Run::new(
                &device,
                &[
                    ("shallow", 0.0),
                    ("shallow_margin", 0.0),
                    ("shallow_soft", 0.0),
                    ("shallow_merge", grow),
                ],
            );
            let (tw, th) = ((2.0 * SHAPE.hx) as u32, (2.0 * SHAPE.hy) as u32);
            let (mx, my) = (tw as f32 / 2.0, th as f32 / 2.0);
            let cover: Vec<u8> = (0..tw * th)
                .map(|k| {
                    let (x, y) = ((k % tw) as f32 + 0.5 - mx, (k / tw) as f32 + 0.5 - my);
                    let bar = (x.abs() - 15.0).abs() < 10.0 && y.abs() < 12.0;
                    if bar {
                        255
                    } else {
                        0
                    }
                })
                .collect();
            run.host.set_text(tw, th, &cover);
            let zone = run.host.maps[4].clone();
            // In the zone (half of it at least) at (x, y) px from the middle.
            move |x: f32, y: f32| {
                let (i, j) = ((x + mx) as usize, (y + my) as usize);
                zone.rgba[(j * zone.w as usize + i) * 4 + 3] >= 128
            }
        };
        let (apart, merged) = (land(0.0), land(8.0));
        assert!(
            apart(-15.0, 0.0) && apart(15.0, 0.0),
            "each letter is in it"
        );
        assert!(!apart(0.0, 0.0), "none between the letters at Grow 0");
        assert!(
            merged(0.0, 0.0),
            "grown and shrunk, the gap between them closed"
        );
        assert!(
            !merged(-30.0, 0.0) && !merged(0.0, 18.0),
            "and the zone still ends where the letters do"
        );
    }

    #[test]
    fn the_waters_edge_over_the_text_lies_on_the_zone_to_the_pixel_wherever_the_cells_fall() {
        // Olex 2026-12-17: Oryx's text shallows had rough edges "of depth map", as Swipely's
        // icons had: the depth was read off the liquid's cells (1.8 px each) and the land drawn
        // where cells were dry, so the edge stepped with the grid. The height map's blue is the
        // water's, smooth across the edge; the look draws the text's dip at each pixel from its
        // zone. Read as the look reads it, at Text depth 0 the water
        // ends where the zone does to within a pixel, however the text sits on the cells.
        let (device, queue, _turn) = device();
        for shift in [0.0f32, 0.3, 0.55, 0.8] {
            let mut run = Run::new(
                &device,
                &[
                    ("shallow", 0.0),
                    ("shallow_margin", 0.0),
                    ("shallow_soft", 0.0),
                    ("shallow_merge", 0.0),
                ],
            );
            let (tw, th) = ((2.0 * SHAPE.hx) as u32, (2.0 * SHAPE.hy) as u32);
            let (mx, my) = (tw as f32 / 2.0, th as f32 / 2.0);
            // A bar 60 × 16 px whose left edge falls `shift` px into a pixel.
            let left = -30.0 + shift;
            let cover: Vec<u8> = (0..tw * th)
                .map(|k| {
                    let (x, y) = ((k % tw) as f32 + 0.5 - mx, (k / tw) as f32 + 0.5 - my);
                    let a = ((x + 0.5 - left).clamp(0.0, 1.0))
                        * f32::from(u8::from(x < 30.0 && y.abs() < 8.0));
                    (a * 255.0).round() as u8
                })
                .collect();
            run.host.set_text(tw, th, &cover);
            run.go(&device, &queue, 0.3, |_| None);
            let height = run.map(&device, &queue, 2);
            let [rx, ry, nx, ny] = run.liquid.grid();
            let r = run.host.ripple(&SHAPE);
            let zone = run.host.maps[4].clone();
            // The map read between its texels, as the look reads it, at (x, y) px from the middle.
            let between = |x: f32, y: f32| -> [f32; 4] {
                let fx = (x / r / rx + 1.0) / 2.0 * nx + 0.5;
                let fy = (y / r / ry + 1.0) / 2.0 * ny + 0.5;
                let (i, j) = (fx.floor() as usize, fy.floor() as usize);
                let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
                let t = |i: usize, j: usize| height[j][i].map(f32::from);
                let mut out = [0f32; 4];
                for (k, o) in out.iter_mut().enumerate() {
                    let top = t(i, j)[k] + (t(i + 1, j)[k] - t(i, j)[k]) * tx;
                    let low = t(i, j + 1)[k] + (t(i + 1, j + 1)[k] - t(i, j + 1)[k]) * tx;
                    *o = top + (low - top) * ty;
                }
                out
            };
            let zone_at = |x: f32, y: f32| {
                let (i, j) = (
                    (x + mx - 0.5).round() as usize,
                    (y + my - 0.5).round() as usize,
                );
                f32::from(zone.rgba[(j * zone.w as usize + i) * 4 + 3]) / 255.0
            };
            // Along the bar's middle row, a pixel at a time from the open water in.
            // As the look: the water less the dip at this pixel (goo.look's `shoal`).
            let water_at = |x: f32| {
                let t = between(x, 0.0);
                let surface = ((t[2] - 64.0) / 191.0 - 0.5) / 0.8 + 1.0;
                surface - zone_at(x, 0.0) * engine::sdf::shoal(0.0)
            };
            let first_dry = (0..60)
                .map(|k| -45.0 + k as f32 + 0.5)
                .find(|&x| water_at(x) < 0.05)
                .expect("land");
            let zone_edge = (0..60)
                .map(|k| -45.0 + k as f32 + 0.5)
                .find(|&x| zone_at(x, 0.0) >= 0.5)
                .expect("zone");
            eprintln!("shift {shift}: dry from {first_dry}, the zone from {zone_edge}");
            assert!(
                (first_dry - zone_edge).abs() <= 1.0,
                "shift {shift}: dry from {first_dry}, the zone from {zone_edge}"
            );
            // And open water a couple of px out from it has its full depth's worth, no dip.
            assert!(
                water_at(zone_edge - 3.0) > 0.5,
                "shift {shift}: thin water by the edge: {}",
                water_at(zone_edge - 3.0)
            );
        }
    }

    #[test]
    fn the_height_map_is_whole_under_the_shallows() {
        // Olex 2026-12-17, Swipely build 619: "Swipely again has banding like before". The height
        // map's alpha held what of each cell the shallows' floor leaves open, and Android's
        // bitmaps scale every colour by its alpha: Swipely read the depth and slope round its
        // icons as next to none, a ring of depth (as build 611's). The look draws the dip from
        // the app's own zone; the map's alpha is whole everywhere.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("shallow", 0.0), ("shallow_margin", 0.0)]);
        text_bar(&mut run, 60, 30);
        run.go(&device, &queue, 0.3, |_| None);
        let height = run.map(&device, &queue, 2);
        let least = height.iter().flatten().map(|t| t[3]).min().unwrap();
        assert_eq!(
            least, 255,
            "the height map's alpha is whole, under the text too"
        );
    }

    #[test]
    fn a_thin_film_keeps_its_swirls_once_the_liquid_is_calm() {
        // Olex 2026-12-30: "it doesnt look like yours". The film's thickness was worked out from the
        // liquid as it is, so half a second after a stir its swirls had gone to plain bands. The
        // liquid carries the film now: seconds later it still holds them, unless it is to even out.
        let (device, queue, _turn) = device();
        let uneven = |evens: f32| {
            let set = [
                ("iri_light", 4.0),
                ("iri_depth", 100.0),
                ("iri_stretch", 1.0),
                ("iri_evens", evens),
                ("iri_carried", 100.0),
            ];
            let mut run = Run::new(&device, &set);
            run.shake = 60.0;
            run.go(&device, &queue, 1.0, |_| None);
            run.shake = 0.0;
            run.go(&device, &queue, 4.0, |_| None);
            let height = run.map(&device, &queue, 2);
            let film: Vec<f32> = height
                .iter()
                .flatten()
                .filter(|t| t[2] > 64)
                .map(|t| f32::from(t[3]) / 127.0)
                .collect();
            let mean = film.iter().sum::<f32>() / film.len() as f32;
            (film.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / film.len() as f32).sqrt()
        };
        let (kept, evened) = (uneven(0.0), uneven(0.5));
        assert!(kept > 0.05, "its swirls are gone: {kept:.3}");
        // (Not to nothing: the liquid still sways a little and remakes it, by 0.018 to 0.024 as the
        // machine rounds, against 0.31 kept.)
        assert!(
            evened < kept / 8.0,
            "it evens out in time: {evened:.3} of {kept:.3}"
        );
    }

    #[test]
    fn a_thin_film_not_carried_is_as_thick_as_the_liquid_is_deep() {
        // Olex 2026-12-30: "match everything!". The first pictures' broad pools of colour: the film
        // shows the very depth the height map does.
        let (device, queue, _turn) = device();
        let mut set = vec![("iri_light", 4.0), ("iri_depth", 100.0)];
        set.extend([("iri_stretch", 0.0), ("iri_carried", 0.0)]);
        let mut run = Run::new(&device, &set);
        run.shake = 60.0;
        run.go(&device, &queue, 1.0, |_| None);
        let height = run.map(&device, &queue, 2);
        let wet = height.iter().flatten().filter(|t| t[2] > 64 && t[2] < 255);
        let (mut n, mut off, mut most) = (0, 0, 0.0f32);
        for t in wet {
            let (deep, film) = ((f32::from(t[2]) - 64.0) / 95.5, f32::from(t[3]) / 127.0);
            n += 1;
            off += usize::from((deep - film).abs() > 0.03);
            most = most.max((film - 1.0).abs());
        }
        assert!(n > 500 && most > 0.2, "the liquid sloshes: {n}, {most:.2}");
        assert!(off * 50 < n, "the film is off its depth in {off} of {n}");
    }

    /// How rough the surface's slope is all along the edge of a round shape thrown sideways, whose
    /// cells are `cell` px: how far it is off its own mean over the five cells round it (of the
    /// height map's 127 for a full slope), walking round the edge a cell inside it.
    fn rough_edge(device: &wgpu::Device, queue: &wgpu::Queue, cell: f32) -> f32 {
        let mut run = Run::new(device, &[("power", 2.0), ("detail", cell)]);
        run.shape = Shape {
            cx: 200.0,
            cy: 200.0,
            hx: 100.0,
            hy: 100.0,
            rc: 100.0,
        };
        run.go(device, queue, 0.2, |_| None);
        for k in 0..14 {
            let by = 0.8 * k as f32;
            run.host.moved(by, 0.5 * by);
            run.go(device, queue, 1.01 / 60.0, |_| None);
        }
        let map = run.map(device, queue, 2);
        let mid = (map[0].len() as f32 / 2.0, map.len() as f32 / 2.0);
        let r = mid.0 - 2.5;
        let n = (std::f32::consts::TAU * r) as usize;
        let read = |k: usize, ch: usize| {
            let a = std::f32::consts::TAU * k as f32 / n as f32;
            let (x, y) = (mid.0 + r * a.cos() - 0.5, mid.1 + r * a.sin() - 0.5);
            let (i, j, f, g) = (x as usize, y as usize, x.fract(), y.fract());
            let at = |i: usize, j: usize| f32::from(map[j][i][ch]) - 128.0;
            (at(i, j) * (1.0 - f) + at(i + 1, j) * f) * (1.0 - g)
                + (at(i, j + 1) * (1.0 - f) + at(i + 1, j + 1) * f) * g
        };
        let (mut off, mut steep) = (0.0, 0.0f32);
        for ch in 0..2 {
            let v: Vec<f32> = (0..n).map(|k| read(k, ch)).collect();
            for k in 0..n {
                let mean = (0..5).map(|d| v[(k + n + d - 2) % n]).sum::<f32>() / 5.0;
                off += (v[k] - mean).powi(2);
                steep = steep.max(v[k].abs());
            }
        }
        assert!(steep > 20.0, "the throw heaps the liquid: {steep}");
        (off / n as f32).sqrt()
    }

    #[test]
    fn a_thrown_round_shape_has_no_teeth_along_its_edge_on_any_grid() {
        // Olex 2026-12-31: "When we are on the coarse grids ... it's still tearing ... 1.5 cell size
        // is edge where tearing start be quite visible". The slope beside the edge jumped at each
        // step of the grid's stair, and the light on it broke the edge into teeth a cell wide.
        let (device, queue, _turn) = device();
        for cell in [0.8, 1.5, 2.6, 4.0] {
            let rough = rough_edge(&device, &queue, cell);
            eprintln!("Cell size {cell}: {rough:.2}");
            assert!(rough < 6.0, "teeth at Cell size {cell}: {rough:.2}");
        }
    }

    #[test]
    fn a_fast_fingers_ink_is_a_line_not_dots() {
        // Olex 2026-12-31: "there's still some tearing occasionally on edges of swirls". A finger that
        // moved further than its pour is wide in a step left a dot of ink and a dent at each step.
        let (device, queue, _turn) = device();
        let mut run = run_as(&device, "swipely", &[("power", 2.0), ("detail", 1.5)]);
        run.ink = Some(0xff20_c0ffu32 as i32);
        run.shape = Shape {
            cx: 200.0,
            cy: 200.0,
            hx: 132.0,
            hy: 132.0,
            rc: 132.0,
        };
        let fast = 1500.0;
        for k in 0..8 {
            let x = -100.0 + fast / 60.0 * k as f32;
            run.go(&device, &queue, 1.01 / 60.0, |_| {
                Some(Finger {
                    x,
                    y: 0.0,
                    vx: fast,
                    vy: 0.0,
                })
            });
        }
        let ink = run.map(&device, &queue, 1);
        let base = f32::from(ink[ink.len() / 2][ink[0].len() - 6][1]);
        // The most ink across the finger's way, along it from its second place to its last but one.
        let mid = ink.len() / 2;
        let at = |x: f32| (ink[0].len() as f32 / 2.0 + x / 1.5) as usize;
        let line: Vec<f32> = (at(-70.0)..at(45.0))
            .map(|i| {
                (mid - 8..mid + 8)
                    .map(|j| (f32::from(ink[j][i][1]) - base).abs())
                    .fold(0.0, f32::max)
            })
            .collect();
        let least = line.iter().copied().fold(f32::MAX, f32::min);
        let most = line.iter().copied().fold(0.0, f32::max);
        eprintln!("ink {least} to {most}");
        assert!(most > 20.0, "it pours: {most}");
        assert!(least > 0.6 * most, "gaps in the ink: {least} to {most}");
    }

    #[test]
    fn ink_stirred_on_a_fine_grid_never_ripples_from_cell_to_cell() {
        // Engine 0.67.0 (2026-12-31): the ink went whole cells through a side, and what evens it out was
        // worked out at the wrong edge of the cell it came from, so a ripple two cells wide turned over
        // each substep and grew: the ink in Swipely's look broke up into stripes and blobs at Cell size 0.8.
        let (device, queue, _turn) = device();
        let cell = 0.8;
        let mut run = run_as(&device, "swipely", &[("power", 2.0), ("detail", cell)]);
        run.ink = Some(0xff20_c0ffu32 as i32);
        run.shape = Shape {
            cx: 200.0,
            cy: 200.0,
            hx: 132.0,
            hy: 132.0,
            rc: 132.0,
        };
        // Goo lab's stream, drawn round and round in loops.
        for k in 0..80 {
            let (a, b) = (0.15 * k as f32, 0.2 * k as f32);
            let (vx, vy) = (-470.0 * a.sin(), 610.0 * b.cos());
            let v = vx.hypot(vy).max(1.0);
            run.jet = (350.0 * vx / v, 350.0 * vy / v);
            run.go(&device, &queue, 1.01 / 60.0, |_| {
                Some(Finger {
                    x: 52.0 * a.cos(),
                    y: 52.0 * b.sin(),
                    vx,
                    vy,
                })
            });
        }
        let ink = run.map(&device, &queue, 1);
        // How far the poured colour takes each cell from the base liquid's own green, which a
        // cell by the shape's left side still has.
        let base = f32::from(ink[ink.len() / 2][4][1]);
        let a = |i: usize, j: usize| match ink[j][i] {
            [_, _, _, 0] => 0.0,
            t => (f32::from(t[1]) - base).abs(),
        };
        // Combs: five cells in a row, each other one a good step up and down.
        let comb = |v: [f32; 5]| {
            let step = |k: usize| (v[k + 1] - v[k]) * if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            let all = [step(0), step(1), step(2), step(3)];
            all.iter().all(|d| *d > 6.0) || all.iter().all(|d| *d < -6.0)
        };
        let (mut combs, mut dyed) = (0, 0);
        for j in 2..ink.len() - 2 {
            for i in 2..ink[0].len() - 2 {
                combs += usize::from(comb(std::array::from_fn(|k| a(i + k - 2, j))));
                combs += usize::from(comb(std::array::from_fn(|k| a(i, j + k - 2))));
                dyed += usize::from(a(i, j) > 20.0);
            }
        }
        eprintln!("Cell size {cell}: {combs} of {dyed}");
        assert!(dyed > 500, "ink was poured: {dyed}");
        assert!(combs < 3, "stripes at Cell size {cell}: {combs}");
    }

    #[test]
    fn a_spot_run_dry_reads_as_no_depth_at_all() {
        // Olex's Swipely, 2026-12-27: where the liquid's depth is 0 only the film under it shows.
        // The map's limit eased toward no depth without reaching it, so dry cells kept a sliver.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("wave", 2.0), ("nu", 0.005), ("shallow", 1.0)]);
        run.shake = 60.0;
        run.go(&device, &queue, 1.5, |_| None);
        let height = run.map(&device, &queue, 2);
        let blues: Vec<u8> = height.iter().flatten().map(|t| t[2]).collect();
        let dry = blues.iter().filter(|b| **b == 64).count();
        eprintln!(
            "{dry} dry of {}, {} nearly",
            blues.len(),
            blues.iter().filter(|b| (65..=70).contains(*b)).count()
        );
        assert!(dry > 0, "the torn liquid's dry spots hold no depth");
    }

    #[test]
    fn a_small_label_at_margin_0_is_land_to_its_edge() {
        // Olex 2026-12-15: "with margin 0 it seem our shallow area suddenly disappears". Land
        // took the water of the nearest open cell within three cells, as the shape's walls do,
        // so a label 10 px tall showed no land at all. Land shows as land right to its edge.
        let (device, queue, _turn) = device();
        let mut run = Run::new(
            &device,
            &[
                ("shallow", 0.0),
                ("shallow_margin", 0.0),
                ("shallow_soft", 0.0),
            ],
        );
        text_bar(&mut run, 40, 10);
        run.go(&device, &queue, 0.3, |_| None);
        let height = run.map(&device, &queue, 2);
        let [rx, ry, nx, ny] = run.liquid.grid();
        let r = run.host.ripple(&SHAPE);
        let zone = run.host.maps[4].clone();
        let (mx, my) = (zone.w as f32 / 2.0, zone.h as f32 / 2.0);
        let dry = |x: f32, y: f32| {
            let i = ((x / r / rx + 1.0) / 2.0 * nx + 0.5).round() as usize;
            let j = ((y / r / ry + 1.0) / 2.0 * ny + 0.5).round() as usize;
            let (zi, zj) = ((x + mx) as usize, (y + my) as usize);
            let cover = f32::from(zone.rgba[(zj * zone.w as usize + zi) * 4 + 3]) / 255.0;
            dry(height[j][i], cover)
        };
        assert!(
            dry(0.0, 0.0) && dry(17.0, 0.0) && dry(0.0, 3.0),
            "the label is land to near its edge"
        );
        assert!(!dry(0.0, 8.0) && !dry(24.0, 0.0), "water past it");
    }

    #[test]
    fn an_icon_and_its_label_keep_zones_of_their_own() {
        // Olex 2026-12-15 (Oryx build 279): the tab's icon "should have separate shallow zone
        // that goes all around its circle backplate", the label its own, with the tab's own
        // margin (the text's Margin, wide for the input's text, filled the whole tab). At Text
        // depth 0 with a hard edge: a circle of land round the icon's backplate, a box round the
        // label, each out to its part's margin, water between them and round them.
        let (device, _queue, _turn) = device();
        let mut run = Run::new(
            &device,
            &[
                ("shallow", 0.0),
                ("shallow_margin", 3.0),
                ("shallow_soft", 0.0),
            ],
        );
        let (tw, th) = ((2.0 * SHAPE.hx) as u32, (2.0 * SHAPE.hy) as u32);
        // Px from the shape's middle to the cover's px and back.
        let (mx, my) = (tw as f32 / 2.0, th as f32 / 2.0);
        // The icon's backplate: a disc 24 px across at (-40, 0); the label 40 × 10 px from x -10.
        let cover: Vec<u8> = (0..tw * th)
            .map(|k| {
                let (x, y) = ((k % tw) as f32 + 0.5 - mx, (k / tw) as f32 + 0.5 - my);
                let disc = (x + 40.0).hypot(y) < 12.0;
                let label = (-10.0..30.0).contains(&x) && y.abs() < 5.0;
                if disc || label {
                    255
                } else {
                    0
                }
            })
            .collect();
        run.host.set_text(tw, th, &cover);
        let part = |x0: f32, y0: f32, x1: f32, y1: f32, circle: bool| engine::host::Part {
            x0: x0 + mx,
            y0: y0 + my,
            x1: x1 + mx,
            y1: y1 + my,
            circle,
        };
        run.host.set_text_parts(&[
            part(-52.0, -12.0, -28.0, 12.0, true),
            part(-18.0, -12.0, 40.0, 12.0, false),
        ]);
        let zone = run.host.maps[4].clone();
        // In the zone (half of it at least) at (x, y) px from the middle.
        let dry = |x: f32, y: f32| {
            let (i, j) = ((x + mx) as usize, (y + my) as usize);
            zone.rgba[(j * zone.w as usize + i) * 4 + 3] >= 128
        };
        // The icon's land: a circle of 12 + 3 px round its middle (the cells its edge crosses
        // only part covered, so dry to within a cell of it).
        assert!(
            dry(-40.0, 0.0) && dry(-40.0, 11.0) && dry(-51.0, 0.0),
            "land round the icon's backplate"
        );
        assert!(
            !dry(-40.0 - 12.0, 12.0),
            "the backplate's box corner, past the circle, is water"
        );
        assert!(!dry(-40.0, 19.0), "water past the icon's margin");
        // The label's land: its letters and 3 px round them.
        assert!(
            dry(10.0, 0.0) && dry(26.0, 4.0) && dry(-10.0, -4.0),
            "land round the label"
        );
        assert!(!dry(10.0, 11.0), "water past the label's margin");
        // Between them: the icon's land ends 15 px from its middle (x -25), the label's at -13.
        assert!(!dry(-19.0, 0.0), "water between the icon and its label");
    }

    /// Bucket `k` (Pouring › From bucket's) poured where the finger is, from the next step on.
    fn pour_bucket(run: &mut Run, k: usize, at: (f32, f32)) {
        run.host.pour_from(&SHAPE, at, k, None);
    }

    /// The open cells' texels of map `m` of `run` (where the height map has liquid).
    fn opened(run: &Run, device: &wgpu::Device, queue: &wgpu::Queue, m: usize) -> Vec<[u8; 4]> {
        let open = run.open(device, queue);
        run.map(device, queue, m)
            .into_iter()
            .flatten()
            .zip(open.into_iter().flatten())
            .filter(|(_, o)| o[3] > 0)
            .map(|(t, _)| t)
            .collect()
    }

    /// Clear base water, and bucket 1 as the base is but for `set` (its keys without `b1_`).
    fn clear_and_bucket(device: &wgpu::Device, more: &[(&str, f32)]) -> Run {
        let mut set: Vec<(String, f32)> = vec![
            ("liquid_dye".into(), 0.0),
            ("glow_liquid".into(), 0.0),
            ("gravity".into(), 0.05),
            ("b1_dye".into(), 100.0),
            ("b1_glow".into(), 0.0),
        ];
        for (k, v) in more {
            set.retain(|(n, _)| n != k);
            set.push(((*k).into(), *v));
        }
        let named: Vec<(&str, f32)> = set.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        Run::new(device, &named)
    }

    /// How many of the open cells hold poured dye (the ink map's alpha over `least`).
    fn dyed(run: &Run, device: &wgpu::Device, queue: &wgpu::Queue, least: u8) -> usize {
        opened(run, device, queue, 1)
            .iter()
            .filter(|t| t[3] > least)
            .count()
    }

    #[test]
    fn buckets_taken_away_and_added_between_two_steps_keep_their_own_liquids() {
        // Review 2026-12-22, 35: changed while Goo lab is paused, no step comes between the
        // changes, and only the last bucket taken away left the water.
        let (device, queue, _turn) = device();
        let own = [
            ("buckets", 3.0),
            ("ink_spread", 0.0),
            ("b1_hue", 0.0),
            ("b1_vivid", 1.0),
            ("b2_hue", 120.0),
            ("b2_vivid", 1.0),
            ("b2_dye", 100.0),
            ("b2_glow", 0.0),
            ("b3_hue", 240.0),
            ("b3_vivid", 1.0),
            ("b3_dye", 100.0),
            ("b3_glow", 0.0),
        ];
        let mut run = clear_and_bucket(&device, &own);
        run.go(&device, &queue, 0.1, |_| None);
        for (k, x) in [(1, -60.0), (2, 0.0), (3, 60.0)] {
            pour_bucket(&mut run, k, (x, 0.0));
            run.go(&device, &queue, 0.3, |_| None);
        }
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        // How much red, green and blue dye the water shows.
        let shown = |run: &Run| {
            opened(run, &device, &queue, 1)
                .iter()
                .fold([0u32; 3], |s, t| {
                    std::array::from_fn(|c| s[c] + u32::from(t[c]))
                })
        };
        run.go(&device, &queue, 1.0 / 60.0, |_| None);
        let [r, g, b] = shown(&run);
        assert!(r > 1000 && g > 1000 && b > 1000, "all poured: {r} {g} {b}");

        // Red and green taken away, one after the other: only blue is left, as bucket 1.
        assert!(run.host.remove_bucket(1) && run.host.remove_bucket(1));
        run.go(&device, &queue, 1.0 / 60.0, |_| None);
        let [r, g, b2] = shown(&run);
        assert!(
            r < 100 && g < 100 && 10 * b2 > 9 * b,
            "blue alone, as it was ({b}): {r} {g} {b2}"
        );

        // Blue moved to the end behind a new bucket, taken away, and a green one added in its
        // place: none of the new one's liquid is in the water.
        assert_eq!(run.host.add_bucket(), Some(2));
        assert!(run.host.remove_bucket(1));
        assert_eq!(run.host.add_bucket(), Some(2));
        for k in ["b1", "b2"] {
            run.host.set(&format!("{k}_hue"), 120.0);
            run.host.set(&format!("{k}_vivid"), 1.0);
            run.host.set(&format!("{k}_dye"), 100.0);
        }
        run.go(&device, &queue, 1.0 / 60.0, |_| None);
        let left = shown(&run);
        assert!(left.iter().all(|&c| c < 100), "clear water: {left:?}");
    }

    #[test]
    fn a_pour_of_the_base_liquid_itself_cannot_be_seen() {
        // Olex 2026-12-14: a liquid poured into the same liquid must mix seamlessly. Poured and
        // stirred in, the base liquid poured into itself leaves the water as it was: every open
        // cell the same colour and dye.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[]);
        run.go(&device, &queue, 0.1, |_| None);
        let body = run.host.body();
        run.ink = Some(engine::host::argb(body, 1.0));
        run.go(&device, &queue, 1.0, sweep);
        let ink = opened(&run, &device, &queue, 1);
        for k in 0..4 {
            let (lo, hi) = (
                ink.iter().map(|t| t[k]).min().unwrap(),
                ink.iter().map(|t| t[k]).max().unwrap(),
            );
            assert!(hi - lo <= 3, "channel {k} runs {lo}..{hi}: the pour shows");
        }
    }

    #[test]
    fn liquids_alike_but_for_their_colour_move_the_water_as_one_liquid_does() {
        // Olex 2026-12-14: with every bucket setting as the base's, where they met the water kept
        // "boiling", even long after it settled. A liquid as heavy, as thick and with the same
        // surface tension as the base pushes the water not at all: stirred in and left, the water
        // flows and stands exactly as it does with nothing poured, to the bit (a heavy, thick
        // pair, so each of what pushes is there to differ).
        let (device, queue, _turn) = device();
        let alike = [("nu", 0.5), ("b1_hue", 20.0), ("b1_dye", 100.0)];
        let run = |pour: bool| {
            let mut run = clear_and_bucket(&device, &alike);
            run.go(&device, &queue, 0.1, |_| None);
            if pour {
                pour_bucket(&mut run, 1, (0.0, 0.0));
            }
            run.go(&device, &queue, 1.0, sweep);
            run.host.pour(&SHAPE, (0.0, 0.0), 0);
            run.go(&device, &queue, 1.5, |_| None);
            let (flow, height) = (run.map(&device, &queue, 0), run.map(&device, &queue, 2));
            let ink = dyed(&run, &device, &queue, 40);
            (flow, height, ink)
        };
        let (flow, height, _) = run(false);
        let (poured_flow, poured_height, ink) = run(true);
        assert!(ink > 100, "the pour doesn't show: {ink} cells dyed");
        let mut apart = 0;
        for (a, b) in flow.iter().flatten().zip(poured_flow.iter().flatten()) {
            if a[0] != b[0] || a[1] != b[1] {
                apart += 1;
            }
        }
        assert_eq!(apart, 0, "the pour moved the water at {apart} cells");
        assert_eq!(height, poured_height, "the pour moved the surface");
    }

    #[test]
    fn clear_water_poured_into_ink_dilutes_it_and_keeps_its_colour() {
        // Dye 0 is clear water, 100 full ink: clear water poured into an inked liquid thins its
        // dye where it goes, and what dye is left there is still the ink's own colour.
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("liquid_dye", 100.0), ("b1_dye", 0.0)]);
        run.go(&device, &queue, 0.1, |_| None);
        let full = opened(&run, &device, &queue, 1)[0];
        pour_bucket(&mut run, 1, (0.0, 0.0));
        run.go(&device, &queue, 1.0, |_| None);
        let ink = opened(&run, &device, &queue, 1);
        let thinnest = ink.iter().min_by_key(|t| t[3]).unwrap();
        assert!(
            thinnest[3] < full[3] / 3,
            "clear water poured in left {thinnest:?} of {full:?}"
        );
        for t in ink.iter().filter(|t| t[3] > 60) {
            for k in 0..3 {
                let (own, here) = (
                    f32::from(full[k]) / f32::from(full[3]),
                    f32::from(t[k]) / f32::from(t[3]),
                );
                assert!(
                    (own - here).abs() < 0.08,
                    "diluted ink {t:?} is not the ink {full:?}"
                );
            }
        }
    }

    #[test]
    fn a_stream_poured_over_other_liquids_carries_only_its_own() {
        // Olex 2026-12-14: "when i pour one bucket and then other one, first one does not
        // change". A stream rushes the water round the pour through it: until 2026-12-14 the pour
        // took its place only at Pour's rate, and a quarter of what the stream carried off was
        // what was there before. Blue base liquid, then red bucket 1 and green bucket 2 poured
        // by the same stream: along the stream only green.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(
            &device,
            &[
                ("liquid_dye", 100.0),
                ("liquid_hue", 240.0),
                ("liquid_saturation", 1.0),
                ("b1_hue", 0.0),
                ("b1_vivid", 1.0),
                ("b2_hue", 120.0),
                ("b2_vivid", 1.0),
                ("b2_dye", 100.0),
                ("b2_glow", 0.0),
                ("ink_pour", 2.0),
                ("ink_spread", 0.44),
                ("gravity", 1.0),
                ("depth", 1.0),
                ("nu", 0.005),
            ],
        );
        run.jet = (0.26 * 25.0 * 3.0 * run.host.ripple(&SHAPE), 0.0);
        run.go(&device, &queue, 0.1, |_| None);
        let stream = |_| {
            Some(Finger {
                x: -60.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
            })
        };
        for (k, secs) in [(1, 0.5), (2, 1.0)] {
            for _ in 0..(secs * 60.0) as usize {
                pour_bucket(&mut run, k, (-60.0, 0.0));
                run.go(&device, &queue, 1.0 / 60.0, stream);
            }
        }
        // Along the stream just past the pour (further on it blends with the water by its sides).
        let ink = run.map(&device, &queue, 1);
        let (rows, cols) = (ink.len(), ink[0].len());
        let along: Vec<[u8; 4]> = (cols * 35 / 100..cols * 45 / 100)
            .map(|i| ink[rows / 2][i])
            .collect();
        let other = along
            .iter()
            .map(|t| f64::from(t[0].max(t[2])) / f64::from(t[1]).max(1.0))
            .fold(0.0, f64::max);
        eprintln!("along the stream {along:?}: the most of other liquids {other:.3} of its green");
        assert!(
            other < 0.15,
            "the stream carries other liquids: {other:.3} of its own"
        );
    }

    /// Bucket 1 and bucket 2 poured side by side into the base (each as `one` and `two` make it,
    /// past `clear_and_bucket`'s), stirred together and left: how fast the water still runs at
    /// rest (the flow map's most, of 127), the sharpest step in colour between two cells next to
    /// each other (of 255), and the share of dyed cells unlike all four round them (specks).
    fn met(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        one: &[(&str, f32)],
        two: &[(&str, f32)],
    ) -> (u8, u8, f64) {
        let mut set: Vec<(&str, f32)> = vec![
            ("liquid_dye", 60.0),
            ("liquid_hue", 240.0),
            ("b1_hue", 0.0),
            ("b2_hue", 120.0),
            ("b2_dye", 100.0),
            ("b2_glow", 0.0),
            ("gravity", 1.0),
        ];
        set.extend(one.iter().map(|&(k, v)| (k, v)));
        set.extend(two.iter().map(|&(k, v)| (k, v)));
        let mut run = clear_and_bucket(device, &set);
        run.go(device, queue, 0.1, |_| None);
        for (k, x) in [(1, -40.0), (2, 40.0)] {
            for _ in 0..20 {
                pour_bucket(&mut run, k, (x, 0.0));
                run.go(device, queue, 1.0 / 60.0, |_| None);
            }
        }
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        run.go(device, queue, 1.0, sweep);
        run.go(device, queue, 3.0, |_| None);
        let open = run.open(device, queue);
        let flow = run.map(device, queue, 0);
        let ink = run.map(device, queue, 1);
        let (rows, cols) = (ink.len(), ink[0].len());
        let inside = |j: usize, i: usize| open[j][i][3] > 0;
        let (mut fastest, mut step, mut specks, mut dyed) = (0u8, 0u8, 0usize, 0usize);
        for j in 1..rows - 1 {
            for i in 1..cols - 1 {
                if !inside(j, i) {
                    continue;
                }
                let f = flow[j][i];
                fastest = fastest.max(f[0].abs_diff(128)).max(f[1].abs_diff(128));
                let here = ink[j][i];
                let near = [(j - 1, i), (j + 1, i), (j, i - 1), (j, i + 1)];
                for &(y, x) in &near[1..] {
                    if inside(y, x) {
                        for k in 0..4 {
                            step = step.max(here[k].abs_diff(ink[y][x][k]));
                        }
                    }
                }
                if here[3] > 32 {
                    dyed += 1;
                    let unlike =
                        |t: [u8; 4]| (0..3).map(|k| t[k].abs_diff(here[k])).max().unwrap() > 48;
                    if near.iter().all(|&(y, x)| unlike(ink[y][x])) {
                        specks += 1;
                    }
                }
            }
        }
        (fastest, step, specks as f64 / dyed.max(1) as f64)
    }

    #[test]
    fn any_two_liquids_meet_without_a_seam_and_come_to_rest() {
        // Olex 2026-12-14: "your goal now, come to set of parameters that mix well", "proven to
        // interact smoothly and with no problem"; "bucket liquids should also mix with each
        // other". Two buckets and the base, poured side by side, stirred and left, for each way
        // a liquid may differ from another: they blend into each other without a seam or specks,
        // and the water comes to rest as still as with liquids that differ only in colour.
        let (device, queue, _turn) = device();
        let alike = met(&device, &queue, &[], &[]);
        eprintln!(
            "alike: at rest {}, sharpest step {}, specks {:.4}",
            alike.0, alike.1, alike.2
        );
        type Set<'a> = &'a [(&'a str, f32)];
        let ways: [(&str, Set, Set); 2] = [
            ("dyes", &[("b1_dye", 20.0)], &[("b2_dye", 100.0)]),
            ("glows", &[("b1_glow", 3.0)], &[("b2_glow", 0.0)]),
        ];
        for (name, one, two) in ways {
            let (rest, step, specks) = met(&device, &queue, one, two);
            eprintln!("{name}: at rest {rest}, sharpest step {step}, specks {specks:.4}");
            assert!(
                rest <= alike.0 + 2,
                "{name}: the water doesn't come to rest: {rest} (alike {})",
                alike.0
            );
            assert!(
                step < 48,
                "{name}: a seam where they meet: a step of {step}"
            );
            assert!(specks < 0.002, "{name}: specks: {specks:.4}");
        }
    }

    #[test]
    fn a_little_poured_stays_a_little_however_long_it_mixes() {
        // Olex 2026-12-14: "poured liquied eventually wins over base one even if i poured a
        // little"; "we want so that poured liquid jsut mixes". A short pour into clear water,
        // stirred and spread for seconds on end (Goo lab's own thin water, stream and Spread):
        // there is as much of it at the end as was poured, never more.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(
            &device,
            &[
                ("ink_spread", 3.96),
                ("nu", 0.005),
                ("detail", 2.0),
                ("gravity", 1.0),
                ("depth", 1.0),
            ],
        );
        run.go(&device, &queue, 0.1, |_| None);
        for _ in 0..6 {
            pour_bucket(&mut run, 1, (-40.0, 0.0));
            run.go(&device, &queue, 1.0 / 60.0, |_| None);
        }
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        // The poured liquid's own amount, cell by cell, as the liquid holds it.
        let all = |run: &Run| -> f64 {
            let tex = run.liquid.fields().unwrap();
            layer_texels(&device, &queue, tex, 1)
                .iter()
                .flatten()
                .map(|t| f64::from(t[3]))
                .sum()
        };
        run.go(&device, &queue, 0.2, |_| None);
        let poured = all(&run);
        let mut most: f64 = poured;
        for _ in 0..4 {
            run.go(&device, &queue, 1.0, sweep);
            run.go(&device, &queue, 1.0, |_| None);
            most = most.max(all(&run));
        }
        let left = all(&run);
        eprintln!("poured {poured:.2}, most since {most:.2}, at the end {left:.2}");
        assert!(poured > 1.0, "too little poured: {poured}");
        assert!(
            most < 1.05 * poured && left > 0.9 * poured,
            "what was poured grew or shrank: {poured:.2}, most {most:.2}, at the end {left:.2}"
        );
    }

    #[test]
    fn buckets_poured_into_thin_stirred_water_stay_within_the_water() {
        // Olex 2026-12-14, Goo lab with his settings (thin water, strong Spread, a fine grid):
        // "grainy glitch", a lattice of dots over the liquid. The carry moved a cell's water out
        // across both its sides at once, up to two cells a substep: where the flow pulled apart,
        // a cell gave all its water and was left with a crumb, its liquids' shares (what each
        // holds over that crumb) ran to millions, and spread from there. Three buckets poured
        // in turn by a stream: in every cell each liquid's share stays between
        // none and all, and all of them together never more than the water.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(
            &device,
            &[
                ("buckets", 3.0),
                ("b2_dye", 100.0),
                ("b3_dye", 100.0),
                ("ink_pour", 2.0),
                ("ink_spread", 3.96),
                ("nu", 0.005),
                ("flow", 1.51),
                ("stirred_px", 30.0),
                ("detail", 2.0),
                ("gravity", 1.0),
                ("depth", 1.0),
            ],
        );
        run.go(&device, &queue, 0.1, |_| None);
        // Goo lab's stream (Stream 3), its nozzle drawn round the shape as Olex's mouse went,
        // pouring each bucket in turn for a second.
        let jet = 75.0 * 30.0;
        let at = |t: f32| {
            let (w, rx, ry) = (1.3, 70.0, 30.0);
            let v = (-rx * w * (w * t).sin(), ry * 1.7 * w * (1.7 * w * t).cos());
            let n = (v.0 * v.0 + v.1 * v.1).sqrt().max(1e-3);
            Finger {
                x: rx * (w * t).cos(),
                y: ry * (1.7 * w * t).sin(),
                vx: v.0 + jet * v.0 / n,
                vy: v.1 + jet * v.1 / n,
            }
        };
        for f in 0..180 {
            let t = f as f32 / 60.0;
            let p = at(t);
            pour_bucket(&mut run, 1 + f / 60, (p.x, p.y));
            run.go(&device, &queue, 1.0 / 60.0, |_| Some(at(t)));
        }
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        run.go(&device, &queue, 1.0, sweep);
        let tex = run.liquid.fields().unwrap();
        let water = layer_texels(&device, &queue, run.liquid.water().unwrap(), 0);
        let layers: Vec<_> = (0..4)
            .map(|k| layer_texels(&device, &queue, tex, k))
            .collect();
        let open = run.open(&device, &queue);
        let (mut most, mut all_most, mut bad) = (0.0f32, 0.0f32, 0usize);
        for (j, row) in water.iter().enumerate() {
            for (i, w) in row.iter().enumerate() {
                if open[j][i][3] == 0 {
                    continue;
                }
                let mut all = 0.0;
                for l in &layers {
                    let a = l[j][i][3];
                    if !a.is_finite() || a < -1e-4 {
                        bad += 1;
                    }
                    most = most.max(a / w[0].max(1e-6));
                    all += a;
                }
                all_most = all_most.max(all / w[0].max(1e-6));
            }
        }
        eprintln!(
            "most share {most:.4}, all liquids at most {all_most:.4} of the water, bad {bad}"
        );
        assert_eq!(bad, 0, "cells with liquid below none or no number");
        assert!(
            most < 1.01 && all_most < 1.01,
            "a share past all the water: {most}, {all_most}"
        );
    }

    #[test]
    fn fade_turns_every_pour_back_into_the_base_liquid() {
        // Pouring › Fade: what's poured turns back into the base liquid, whatever it was.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(&device, &[]);
        run.go(&device, &queue, 0.1, |_| None);
        pour_bucket(&mut run, 1, (0.0, 0.0));
        run.go(&device, &queue, 0.5, sweep);
        let poured = all_ink(&run.map(&device, &queue, 1));
        assert!(run.host.set("ink_fade", 0.3));
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        run.go(&device, &queue, 4.0, |_| None);
        let faded = all_ink(&run.map(&device, &queue, 1));
        eprintln!("poured {poured:.0}, after 4 s fading over 0.3 s {faded:.0}");
        assert!(
            faded < 0.05 * poured,
            "Fade left the pour: {faded:.0} of {poured:.0}"
        );
    }

    #[test]
    fn a_pour_keeps_all_of_itself_however_the_water_moves() {
        // Olex 2026-12-14: what's poured stays in the water: it moves, mixes and changes shape,
        // and only Fade takes it away. A pour (not spread, so none of it hides in a haze too
        // faint for the map) stirred and left: until 2026-12-14 the ink was carried by tracing
        // back in half floats and a pour drained, about 5 % a second.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(&device, &[("ink_spread", 0.0), ("gravity", 1.0)]);
        run.go(&device, &queue, 0.1, |_| None);
        for k in 0..90 {
            let a = k as f32 * 0.7;
            let r = 10.0 * (k as f32 / 90.0).sqrt();
            pour_bucket(&mut run, 1, (r * a.cos(), r * a.sin()));
            run.go(&device, &queue, 1.0 / 60.0, |_| None);
        }
        run.host.pour(&SHAPE, (0.0, 0.0), 0);
        let all = |run: &Run| -> f64 {
            opened(run, &device, &queue, 1)
                .iter()
                .map(|t| f64::from(t[3]))
                .sum()
        };
        run.go(&device, &queue, 0.2, |_| None);
        let poured = all(&run);
        run.go(&device, &queue, 1.0, sweep);
        run.go(&device, &queue, 2.0, |_| None);
        let left = all(&run);
        eprintln!("poured {poured:.0}, after stirring and 2 s at rest {left:.0}");
        assert!(poured > 1000.0, "too little poured: {poured}");
        assert!(
            left > 0.97 * poured,
            "the pour drained: {poured:.0} -> {left:.0}"
        );
    }

    #[test]
    fn once_all_poured_has_faded_none_is_left_and_the_next_pour_shows() {
        // With nothing poured in the water its ink isn't carried (most of a step's cost): what
        // is left of a pour must be gone by then, and the next one start from none.
        let (device, queue, _turn) = device();
        let mut run = clear_and_bucket(&device, &[("ink_fade", 0.2)]);
        let all = |run: &Run| -> f64 {
            opened(run, &device, &queue, 1)
                .iter()
                .map(|t| f64::from(t[3]))
                .sum()
        };
        let mut poured = [0.0; 2];
        for p in &mut poured {
            for _ in 0..12 {
                pour_bucket(&mut run, 1, (0.0, 0.0));
                run.go(&device, &queue, 1.0 / 60.0, |_| None);
            }
            *p = all(&run);
            run.host.pour(&SHAPE, (0.0, 0.0), 0);
            run.go(&device, &queue, 2.0, |_| None);
            assert_eq!(all(&run), 0.0, "of {p:.0} poured some is left");
        }
        eprintln!("poured {poured:?}");
        assert!(poured[0] > 100.0);
        assert!((poured[1] / poured[0] - 1.0).abs() < 0.05, "{poured:?}");
    }

    #[test]
    fn ultra_draws_the_same_liquid_on_more_cells() {
        let (device, queue, _turn) = device();
        let [smooth, ultra] = [3.0, 5.0].map(|power| {
            let mut run = run_as(&device, "oryx-win", &[("power", power)]);
            run.go(&device, &queue, 0.3, sweep);
            let maps = run.liquid.fields().unwrap();
            let cells = maps.width() * maps.height();
            let speed = flow_and_ink(&device, &queue, &run.liquid, (0.0, 0.0, 1.0)).0;
            (cells, speed)
        });
        eprintln!("cells and flow: Smooth {smooth:?}, Ultra {ultra:?}");
        assert!(ultra.0 > smooth.0);
        assert!((ultra.1 / smooth.1 - 1.0).abs() < 0.25);
    }

    /// The liquid with `app`'s profile (Goo lab's tab of that name), but for `set`.
    fn run_as(device: &wgpu::Device, app: &str, set: &[(&str, f32)]) -> Run {
        let mut run = Run::new(device, &[]);
        run.host.vals = engine::host::profile::values(app).unwrap();
        set_all(&mut run.host, set);
        run
    }

    #[test]
    fn a_liquid_left_alone_settles_with_every_apps_settings() {
        // Olex 2026-12-18 (Goo lab, Oryx's tab): "the liquid starts to wobble uncontrollably and
        // it does not stop". The old rules' Temperature drove a hidden drift, at its most, into
        // every liquid: thin as Oryx's and Swipely's (Viscosity 0.012) nothing damped it, and
        // the liquid, never touched, ran faster and faster (0.9 to 3.2 in 12 s). Drift is a
        // setting now (Moving › Drift, a cheat, 0): with it off, a liquid stirred then left
        // alone calms, and one never touched stays still.
        let (device, queue, _turn) = device();
        // (Goo lab's own liquid is Oryx's.)
        for app in ["oryx-win", "swipely"] {
            let mut run = run_as(&device, app, &[]);
            run.go(&device, &queue, 6.0, |_| None);
            let still = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            run.go(&device, &queue, 1.0, sweep);
            let stirred = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            run.go(&device, &queue, 3.0, |_| None);
            let soon = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            run.go(&device, &queue, 6.0, |_| None);
            let later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
            eprintln!("{app}: untouched {still:.2}, stirred {stirred:.2}, 3 s on {soon:.2}, 9 s on {later:.2}");
            assert!(
                still < 1.2,
                "{app}: untouched, it moved by itself: {still:.2}"
            );
            assert!(
                later <= soon + 0.1,
                "{app}: left alone it sped up: {soon:.2} to {later:.2}"
            );
            assert!(
                later < stirred,
                "{app}: it never calmed: {stirred:.2} to {later:.2}"
            );
        }
        // Drift on, it keeps moving, as a cheat should.
        let mut run = run_as(&device, "oryx-win", &[("drift", 4.0)]);
        run.go(&device, &queue, 6.0, |_| None);
        let drifting = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        eprintln!("oryx-win with Drift 4: {drifting:.2}");
        assert!(drifting > 1.2, "Drift moves nothing: {drifting:.2}");
    }

    /// A thin liquid pulled by `rise` at Wave speed `wave` comes to rest.
    ///
    /// Olex 2026-12-18: "get rid of breaking parameters or uncontrollable behaviors". Rise
    /// (the glass tilting) never let a liquid settle. The pull went into the flow cell by
    /// cell and the pressure's slope across the cells' sides never quite cancelled it along
    /// the curved wall: a thin liquid (Viscosity 0.012) kept streaming round the wall, faster
    /// and faster (18 after 24 s, the still floor about 0.9). And a pull the layer can't hold
    /// (Rise 250 at Wave speed 6.64) drained the top of the shape, whose empty cells then fell
    /// at full speed forever. Now the pull tilts the level, in the pressure's own push, and a
    /// cell run dry holds no flow.
    fn comes_to_rest(rise: f32, wave: f32) {
        let (device, queue, _turn) = device();
        let mut run = Run::new(&device, &[("rise", rise), ("wave", wave), ("nu", 0.012)]);
        run.go(&device, &queue, 24.0, |_| None);
        let left = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
        eprintln!("Rise {rise}, Wave speed {wave}: {left:.2} after 24 s");
        assert!(
            left < 1.5,
            "Rise {rise}, Wave speed {wave}: still streaming, {left:.2}"
        );
    }

    #[test]
    fn a_liquid_pulled_along_the_screen_comes_to_rest() {
        comes_to_rest(40.0, 99.0);
    }

    #[test]
    fn a_liquid_pulled_harder_than_its_layer_holds_comes_to_rest() {
        comes_to_rest(250.0, 6.64);
    }

    /// The settings that keep the liquid moving on purpose: Drift and Kept stirred are cheats, and
    /// Spin turns the shape.
    const MOVING: [&str; 3] = ["drift", "stirred", "spin"];
    /// The settings that do nothing to how a liquid flows that is only stirred, in a shape that
    /// stays where it is: they gave the same speeds at either end, to the last digit (2026-12-24).
    /// `every_setting_that_needs_more_than_a_stir_holds_too` gives them what they need.
    const NEEDS_MORE: [&str; 15] = [
        "buckets",
        "ink_bucket",
        "ink_pour",
        "pour_width",
        "ink_spread",
        "ink_fade",
        "rise_x",
        "rise_y",
        "carry",
        "move_swirls",
        "shake",
        "snap_swirl",
        "stream",
        "swirl_size",
        "swirl_energy",
    ];

    /// Stirs `run` (its ink poured) for a second and leaves it alone for four: how fast it ran
    /// after each.
    fn stirred_and_left(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        run: &mut Run,
        name: &str,
    ) -> [f64; 2] {
        run.ink = Some(0xFF20_C0E0_u32 as i32);
        run.go(device, queue, 1.0, sweep);
        run.ink = None;
        run.shake = 0.0;
        let stirred = speed(&run.map(device, queue, 0), &run.open(device, queue));
        run.go(device, queue, 4.0, |_| None);
        let later = speed(&run.map(device, queue, 0), &run.open(device, queue));
        eprintln!("{name}: stirred {stirred:.2}, 4 s on {later:.2}");
        [stirred, later]
    }

    /// No setting of `groups` breaks the liquid at these `ends` of its slider (a test for each few,
    /// so CI runs them side by side).
    ///
    /// Olex 2026-12-18: "get rid of breaking parameters or uncontrollable behaviors". Every
    /// setting a liquid app shows, at its slider's least and most, the rest at Oryx's: the liquid
    /// stirred, then left alone, stays finite, never runs away, and slows but for the settings
    /// that keep it moving on purpose. (Rise at either end ran it at full speed forever:
    /// `a_liquid_pulled_along_the_screen_comes_to_rest`.) An end that is Oryx's own value is the
    /// liquid `a_liquid_left_alone_settles_with_every_apps_settings` runs.
    fn holds_at(ends: &[fn(&Setting) -> f32], groups: &[&str]) {
        let (device, queue, _turn) = device();
        let oryx = run_as(&device, "oryx-win", &[]).host.vals;
        let mut broken = Vec::new();
        let tried = |s: &&Setting| {
            groups.contains(&s.group) && liquid_uses(s.name) && !NEEDS_MORE.contains(&s.name)
        };
        for s in SETTINGS.iter().filter(tried) {
            for v in ends.iter().map(|end| end(s)) {
                let mut run = run_as(&device, "oryx-win", &[(s.name, v)]);
                if run.host.vals == oryx {
                    continue;
                }
                // Its speed by the push's own width: at 40 cells a sweep is five times as wide.
                if s.name == "finger_width" {
                    run.flow_px = v * run.host.budget().detail;
                }
                let name = format!("{} {v}", s.name);
                let [stirred, mut later] = stirred_and_left(&device, &queue, &mut run, &name);
                // The slowest waves take seconds to cross: 4 s on, the heaps the stir left are
                // still falling back into flow, and it calms once they are down.
                if s.name == "wave" && v == s.min {
                    run.go(&device, &queue, 14.0, |_| None);
                    later = speed(&run.map(&device, &queue, 0), &run.open(&device, &queue));
                    eprintln!("{name}: 18 s on {later:.2}");
                }
                // Thin as Oryx's (Viscosity 0.012), a liquid calms slowly: it must not speed up.
                let calms = MOVING.contains(&s.name) || later < stirred.max(1.5);
                // Spin turns the liquid with its vessel, a turn a second at its ends: as fast as
                // the flow map holds, steadily.
                let bounded = s.name == "spin" || (stirred < 40.0 && later < 40.0);
                if !(stirred.is_finite() && later.is_finite() && bounded && calms) {
                    broken.push(format!("{name}: {stirred:.2} -> {later:.2}"));
                }
            }
        }
        assert!(broken.is_empty(), "broken: {broken:#?}");
    }

    #[test]
    fn no_liquid_setting_at_its_least_breaks_the_liquid() {
        holds_at(&[|s| s.min], &["Liquid"]);
    }

    #[test]
    fn no_liquid_setting_at_its_most_breaks_the_liquid() {
        holds_at(&[|s| s.max], &["Liquid"]);
    }

    #[test]
    fn no_rise_or_solid_setting_at_its_least_breaks_the_liquid() {
        holds_at(&[|s| s.min], &["Rise", "Solid"]);
    }

    #[test]
    fn no_rise_or_solid_setting_at_its_most_breaks_the_liquid() {
        holds_at(&[|s| s.max], &["Rise", "Solid"]);
    }

    #[test]
    fn no_moving_or_pouring_setting_at_either_end_breaks_the_liquid() {
        holds_at(&[|s| s.min, |s| s.max], &["Moving", "Pouring"]);
    }

    #[test]
    fn every_setting_that_needs_more_than_a_stir_holds_too() {
        let (device, queue, _turn) = device();
        // A shape shaken and thrown, a stream in it.
        let mut moved = run_as(
            &device,
            "oryx-win",
            &[
                ("carry", 3.0),
                ("move_swirls", 3.0),
                ("shake", 3.0),
                ("snap_swirl", 40.0),
                ("stream", 3.0),
            ],
        );
        moved.shake = 20.0;
        // Shaken this hard it fills the flow map as made, where fast and faster read alike.
        moved.flow_px *= 8.0;
        moved.host.switched(true);
        // (Goo lab turns Stream strength into the push itself.)
        moved.jet = (3.0 * 25.0 * moved.host.ripple(&SHAPE), 0.0);
        // Swirl on, the liquid pulled across the screen, and a wide pour that spreads and fades.
        let mut swirled = run_as(
            &device,
            "oryx-win",
            &[
                ("swirl", 8.0),
                ("swirl_size", 20.0),
                ("swirl_energy", 0.0),
                ("rise", 40.0),
                ("rise_x", 1.0),
                ("rise_y", -1.0),
                ("buckets", 8.0),
                ("ink_bucket", 8.0),
                ("ink_pour", 2.0),
                ("pour_width", 40.0),
                ("ink_spread", 5.0),
                ("ink_fade", 60.0),
            ],
        );
        // Driven this hard it runs fast, and left alone it must calm to less than half of that.
        for (run, name) in [(&mut moved, "moved"), (&mut swirled, "swirled")] {
            let [stirred, later] = stirred_and_left(&device, &queue, run, name);
            assert!(
                stirred.is_finite() && later < 0.5 * stirred,
                "{name}: it never calmed, {stirred:.2} to {later:.2}"
            );
        }
    }
}

/// What the engine counts of its own work ([`engine::work`]), for an app's battery readout.
mod counted {
    use super::device;
    use engine::gpu::liquid::Liquid;
    use engine::host::gas::{GasPlace, Gases};
    use engine::host::{Chip, Host, Shape};
    use engine::work::{self, Count, Work, TIMED_EVERY};

    /// Frames enough for two steps' turn to be timed.
    const FRAMES: u64 = 2 * TIMED_EVERY;

    fn sound(w: &Work, steps: u64) {
        assert_eq!(w.get(Count::Steps), steps);
        assert!(w.get(Count::StepNs) > 0);
        assert_eq!(w.get(Count::Timed), steps / TIMED_EVERY);
        let ms = w.gpu_ms_a_step().expect("timed");
        assert!((1e-3..10_000.0).contains(&ms), "{ms} ms a step");
        assert_eq!(w.gpu_s(), Some(ms * steps as f64 / 1e3));
    }

    fn wait(device: &wgpu::Device) {
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }

    #[test]
    fn a_liquid_counts_and_times_its_steps_and_the_ones_it_rests() {
        let (device, queue, _turn) = device();
        let mut host = Host::default();
        host.attach_chip(Chip::new(&device));
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 60.0,
            hy: 30.0,
            rc: 15.0,
        };
        let before = work::now();
        let frame = |host: &mut Host| {
            host.stir(0.2);
            host.step(1.0 / 60.0, &shape, None);
            host.run_chip(&queue);
            wait(&device);
        };
        for _ in 0..FRAMES {
            frame(&mut host);
        }
        let w = work::now().since(&before);
        let liquid: &Liquid = host.chip().expect("the chip").liquid();
        assert!(!liquid.rests());
        sound(&w, FRAMES);
        let grid = liquid.read().expect("a grid").size();
        let a_step = u64::from(grid.width) * u64::from(grid.height);
        assert!(w.get(Count::Cells) >= FRAMES * a_step);
        assert_eq!(w.get(Count::Rests), 0);
    }

    #[test]
    fn a_gas_counts_the_steps_it_takes_not_the_frames_that_ask() {
        const STILL: &str = "fn gas_source(p: vec2<f32>) -> vec4<f32> { return vec4(0.0); }";
        let (device, queue, _turn) = device();
        let mut gases = Gases::new(&device);
        let at = GasPlace {
            uniforms: vec![0; 304],
            rect: [0.0, 0.0, 100.0, 100.0],
            ring: None,
            cells: 48,
            body: None,
            mm: 0.05,
            colour: false,
        };
        let before = work::now();
        for k in 1..=FRAMES {
            for _ in 0..2 {
                let t = k as f64 / 60.0;
                gases.step(&device, &queue, "k", STILL, &at, t).unwrap();
                wait(&device);
            }
        }
        let w = work::now().since(&before);
        sound(&w, FRAMES);
        assert_eq!(w.get(Count::Cells), FRAMES * 48 * 48);
    }
}

/// The host runs the liquid on the chip it is handed (`Host::attach_chip`, `Host::run_chip`),
/// as every app now has it run: each step taken goes to the chip, and the look's uniforms read
/// the chip's own grid once it has drawn its maps.
mod host_chip {
    use super::device;
    use engine::host::{Chip, Host, Shape, Shown};

    #[test]
    fn the_host_runs_its_liquid_on_the_chip_it_is_handed_and_the_look_reads_its_grid() {
        let (device, queue, _turn) = device();
        let mut host = Host::default();
        let mut chip = Chip::new(&device);
        chip.warm(&queue).expect("the liquid compiles");
        host.attach_chip(chip);
        assert!(host.gpu, "a host with a chip steps for it");
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 120.0,
            hy: 60.0,
            rc: 30.0,
        };
        let mut ran = 0;
        for _ in 0..10 {
            for _ in 0..host.due(1.0 / 60.0) {
                host.step(host.step_len(), &shape, None);
            }
            ran += host.run_chip(&queue);
        }
        assert_eq!(ran as u64, host.steps, "every step ran on the chip");
        let chip = host.chip().expect("the chip");
        assert!(chip.error().is_none(), "{:?}", chip.error());
        assert!(chip.liquid().maps().is_some(), "the chip drew its maps");
        let names = engine::look::wgsl_uniforms();
        let mut u = Vec::new();
        host.uniforms(
            &names,
            &shape,
            &Shown {
                x: 0.0,
                y: 0.0,
                pointer: None,
            },
            &mut u,
        );
        let d = names.len() * 4;
        assert_eq!(
            u[d + 4..d + 8],
            chip.liquid().grid(),
            "the look's grid is the chip's"
        );
        let [cols, rows, _] = chip.liquid().glint_grid();
        assert!(
            cols > 1.0 && rows > 1.0,
            "the sparkles' own grid: {cols} by {rows}"
        );
        assert_eq!(
            [u[d + 8], u[d + 9], u[d + 11]],
            [cols, rows, 1.0],
            "the look reads the sparkles' grid, on"
        );
        assert!(host.detach_chip().is_some() && host.chip().is_none());
    }

    #[test]
    fn a_chip_run_on_another_thread_reads_back_into_its_host_as_the_hosts_own_does() {
        // Oryx: the host on the goo's thread, the chip on the frame's (#25 Single entry point).
        use engine::host::Chip;
        use engine::pushes::Finger;
        let (device, queue, _turn) = device();
        let (mut own, mut apart) = (Host::default(), Host::default());
        own.use_device(&device);
        own.read_back(true);
        apart.gpu = true;
        let mut chip = Chip::new(&device);
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 120.0,
            hy: 60.0,
            rc: 30.0,
        };
        let mut stirred = 0.0f32;
        for k in 0..30 {
            let a = k as f32 * 0.3;
            let finger = Finger {
                x: 40.0 * a.cos(),
                y: 20.0 * a.sin(),
                vx: -1200.0 * a.sin(),
                vy: 600.0 * a.cos(),
            };
            for h in [&mut own, &mut apart] {
                for _ in 0..h.due(1.0 / 60.0) {
                    h.step(h.step_len(), &shape, Some((finger, (0.0, 0.0))));
                }
            }
            // Each reads back what the chip gave last (its read-back is waited for): both the
            // same step's. (Not waited for, one could read a step later than the other, as the
            // card happened to finish: the PC's full checks failed on it 1 run in 7, 2026-12-18.)
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            own.run_chip(&queue);
            stirred = stirred.max(own.out().kinetic);
            let fed = apart.take_fed();
            let layer = apart.layer();
            let mut out = apart.out().clone();
            if chip.run(&queue, &fed, &layer, Some(&mut out)) > 0 {
                apart.take_out(out);
            }
        }
        assert!(chip.error().is_none());
        assert!(own.chip().unwrap().error().is_none());
        assert!(apart.out().cells_x > 0, "the grid read back");
        assert!(
            stirred > 0.0,
            "a stirred liquid reads back moving: {stirred}"
        );
        assert_eq!(apart.out().kinetic, own.out().kinetic);
        assert_eq!(apart.out().curl, own.out().curl);
        assert_eq!(apart.out().liquid, own.out().liquid);
    }

    #[test]
    fn a_host_moves_to_another_device_only_when_handed_one() {
        let (device, _queue, _turn) = device();
        let mut host = Host::default();
        host.use_device(&device);
        let made = host.chip().map(|c| c.liquid() as *const _);
        host.use_device(&device);
        assert_eq!(
            made,
            host.chip().map(|c| c.liquid() as *const _),
            "the same device keeps its liquid"
        );
    }

    #[test]
    fn a_host_with_its_chip_can_be_handed_between_threads() {
        fn sendable<T: Send>() {}
        sendable::<Host>();
    }
}

/// The jets from a gas's body's rim (`host::jets`), blown by the solver whatever the app's source.
mod jets {
    use super::{densities, device, most_and_all};
    use engine::host::gas::{GasPlace, Gases};
    use engine::host::settings::{S, SETTINGS};

    const SIDE: f32 = 100.0;
    const RADIUS: f32 = 25.0;
    /// Millimetres a design unit that make the disc as big as Vinyl's record on the phone's second page:
    /// jets are as strong on the screen round any body, so round a tiny one they'd be a storm.
    const MM: f32 = 29.39 / RADIUS;
    /// A source that pours nothing round a solid disc.
    const ONLY_A_DISC: &str = "fn gas_source(p: vec2<f32>) -> vec4<f32> {
        return vec4(0.0, 0.0, 0.0, 1.0 - smoothstep(24.0, 25.0, length(p - vec2(50.0))));
    }";

    /// The gas in each cell after half a second with settings `set`.
    fn gas(set: &[(&str, f32)]) -> Vec<Vec<f32>> {
        gas_at(60, 100, set)
    }

    /// The same in `fps` steps a second, on a grid of `cells` across.
    fn gas_at(fps: u32, cells: u32, set: &[(&str, f32)]) -> Vec<Vec<f32>> {
        let (device, queue, _turn) = device();
        let mut gases = Gases::new(&device);
        for (name, v) in set {
            assert!(gases.set("k", name, *v), "{name}");
        }
        let at = GasPlace {
            uniforms: vec![0; 16],
            rect: [0.0, 0.0, SIDE, SIDE],
            ring: None,
            cells,
            body: Some([SIDE / 2.0, SIDE / 2.0, RADIUS]),
            mm: MM,
            colour: false,
        };
        let speed = f64::from(gases.get("k", "flow_speed").unwrap()) / 100.0;
        for k in 1..=fps / 2 {
            // (Slower, as many steps of our time that much longer: as much of its own.)
            let t = f64::from(k) / f64::from(fps) / speed;
            gases
                .step(&device, &queue, "k", ONLY_A_DISC, &at, t)
                .unwrap();
        }
        densities(&device, &queue, gases.read("k").expect("a grid"))
    }

    /// The gas after a second of hats and a bass at 30 steps a second, with settings `set`.
    fn gas_of_music(cells: u32, set: &[(&str, f32)]) -> Vec<Vec<f32>> {
        gas_of_music_on(MM, (30, 30), cells, set)
    }

    /// The same after `steps` steps, `fps` a second, on a screen of `mm` millimetres a design unit.
    fn gas_of_music_on(
        mm: f32,
        (fps, steps): (usize, usize),
        cells: u32,
        set: &[(&str, f32)],
    ) -> Vec<Vec<f32>> {
        const RATE: usize = 48_000;
        let (device, queue, _turn) = device();
        let mut gases = Gases::new(&device);
        for (name, v) in set {
            assert!(gases.set("k", name, *v), "{name}");
        }
        let at = GasPlace {
            uniforms: vec![0; 16],
            rect: [0.0, 0.0, SIDE, SIDE],
            ring: None,
            cells,
            body: Some([SIDE / 2.0, SIDE / 2.0, RADIUS]),
            mm,
            colour: false,
        };
        let mut noise = 1u32;
        let mut sound = |i: usize| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let t = i as f32 / RATE as f32;
            let hat = 0.2 * (-(t % 0.125) / 0.03).exp() * (noise as f32 / u32::MAX as f32 - 0.5);
            0.4 * (std::f32::consts::TAU * 60.0 * t).sin() + hat
        };
        for k in 1..=steps {
            let piece: Vec<f32> = (0..RATE / fps)
                .map(|i| sound((k - 1) * RATE / fps + i))
                .collect();
            gases.hear("k", RATE as f32, &piece);
            let t = k as f64 / fps as f64;
            gases
                .step(&device, &queue, "k", ONLY_A_DISC, &at, t)
                .unwrap();
        }
        densities(&device, &queue, gases.read("k").expect("a grid"))
    }

    /// How rough the gas is: how far each cell is from its neighbours' mean, of all the gas.
    fn rough(gas: &[Vec<f32>]) -> f32 {
        let (mut off, mut all) = (0.0, 0.0);
        for j in 1..gas.len() - 1 {
            for i in 1..gas[0].len() - 1 {
                let round = gas[j - 1][i] + gas[j + 1][i] + gas[j][i - 1] + gas[j][i + 1];
                off += (gas[j][i] - 0.25 * round).abs();
                all += gas[j][i];
            }
        }
        off / all
    }

    /// Olex 2027-01-01: "A lot of tiny swirls that look like it's tearing". A sealed gas took one step a
    /// frame however hard its jets blew, and they burst into black holes and specks.
    #[test]
    fn hard_jets_never_tear_a_sealed_gas_on_a_slow_screen() {
        let set = [
            ("wave", SETTINGS[S::WAVE as usize].max),
            ("nu", 0.5),
            ("jet_haze", 0.0),
            ("jet_power", 400.0),
            ("jet_width", 9.0),
            ("note_lows", 1000.0),
            ("note_lows_width", 300.0),
            ("note_lows_jets", 3.0),
        ];
        let after = |fps: usize| gas_of_music_on(MM, (fps, fps * 2 / 5), 300, &set);
        let (slow, fast) = (rough(&after(30)), rough(&after(240)));
        eprintln!("rough: {slow} at 30 fps, {fast} at 240");
        assert!(slow < 1.5 * fast, "torn: {slow}, at 240 fps {fast}");
    }

    /// Olex 2027-01-01: "And it lags". A frame that took long asked for more steps, and took longer still.
    #[test]
    fn a_slow_screen_never_asks_a_sealed_gas_for_ever_more_steps() {
        let (device, queue, _turn) = device();
        let mut gases = Gases::new(&device);
        for (name, v) in [
            ("wave", SETTINGS[S::WAVE as usize].max),
            ("jet_count", 6.0),
            ("jet_power", 400.0),
            ("jet_width", 9.0),
        ] {
            assert!(gases.set("k", name, v), "{name}");
        }
        let at = GasPlace {
            uniforms: vec![0; 16],
            rect: [0.0, 0.0, SIDE, SIDE],
            ring: None,
            cells: 900,
            body: Some([SIDE / 2.0, SIDE / 2.0, RADIUS]),
            mm: 0.1,
            colour: false,
        };
        // "Gas k: 900×900 cells, 12 steps of ..."
        let taken = |g: &Gases| -> usize {
            let status = g.status();
            let before = status.split(" steps of").next().unwrap();
            before.rsplit(' ').next().unwrap().parse().unwrap()
        };
        let (mut most, mut before) = (0, 0);
        for k in 1..=20 {
            gases
                .step(&device, &queue, "k", ONLY_A_DISC, &at, k as f64 / 20.0)
                .unwrap();
            let now = taken(&gases);
            most = most.max(now - before);
            before = now;
        }
        assert_eq!(most, 3);
    }

    #[test]
    fn a_setting_that_follows_the_lows_moves_with_them_and_only_with_music() {
        let all = |g: &[Vec<f32>]| g.iter().flatten().sum::<f32>();
        let jets = [("jet_count", 6.0), ("jet_haze", 0.0), ("jet_gas", 20.0)];
        let with = |by: f32| {
            let follows = [("jet_gas_follows", 2.0), ("jet_gas_by", by)];
            all(&gas_of_music(100, &[&jets[..], &follows].concat()))
        };
        let alone = all(&gas_of_music(100, &jets));
        assert!(with(2.0) > 1.3 * alone && with(-2.0) < 0.8 * alone);
        let silent = |by: f32| {
            all(&gas(&[
                ("jet_count", 6.0),
                ("jet_gas_follows", 2.0),
                ("jet_gas_by", by),
            ]))
        };
        assert_eq!(silent(2.0), silent(0.0));
    }

    #[test]
    fn music_blows_jets_only_when_asked_and_its_thinnest_and_fastest_hold() {
        let all = |g: &[Vec<f32>]| g.iter().flatten().sum::<f32>();
        assert_eq!(all(&gas_of_music(100, &[("jet_haze", 0.0)])), 0.0);
        let calm = gas_of_music(100, &[("note_lows", 100.0), ("note_highs", 100.0)]);
        assert!(all(&calm) > 0.0);
        // All the way up: thrown far, and nowhere torn, piled up or no number.
        for cells in [50, 200] {
            let set = [
                ("jet_power", 400.0),
                ("jet_thin_faster", 100.0),
                ("note_lows", 1000.0),
                ("note_highs", 1000.0),
                ("note_lows_jets", 12.0),
                ("note_highs_jets", 12.0),
                ("swirl", 4.0),
            ];
            let gas = gas_of_music(cells, &set);
            let most = gas.iter().flatten().copied().fold(0.0, f32::max);
            assert!(gas.iter().flatten().all(|g| g.is_finite() && *g >= 0.0));
            eprintln!(
                "{cells}: most {most} all {}",
                all(&gas) / (cells * cells) as f32
            );
            assert!(most < 10.0, "{most} at {cells} cells");
        }
    }

    /// The gas above, right of, below and left of the middle, by which it lies most towards.
    fn sides(gas: &[Vec<f32>]) -> [f32; 4] {
        let middle = gas.len() as f32 / 2.0;
        let mut sums = [0.0; 4];
        for (y, row) in gas.iter().enumerate() {
            for (x, g) in row.iter().enumerate() {
                let (x, y) = (x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
                let side = match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
                    (false, _, false) => 0,
                    (true, true, _) => 1,
                    (false, _, true) => 2,
                    (true, false, _) => 3,
                };
                sums[side] += g;
            }
        }
        sums
    }

    #[test]
    fn a_body_blows_the_jets_its_settings_ask_for_and_none_by_default() {
        let none: f32 = sides(&gas(&[])).iter().sum();
        assert_eq!(none, 0.0, "no jets were asked for");
        let still = [
            ("jet_life", 20.0),
            ("jet_haze", 0.0),
            ("jet_sway", 0.0),
            ("jet_width", 20.0),
        ];
        let with = |more: &[(&str, f32)]| sides(&gas(&[&still[..], more].concat()));
        // Four of them, alike: as much on every side.
        let four = with(&[("jet_count", 4.0)]);
        let (least, most) = (
            four.iter().copied().fold(f32::MAX, f32::min),
            four.iter().copied().fold(0.0, f32::max),
        );
        assert!(least > 1.0 && most < 1.2 * least, "uneven: {four:?}");
        // One: all on its own side. Twice the gas is twice as much there.
        let one = with(&[("jet_count", 1.0)]);
        let all: f32 = one.iter().sum();
        let most = one.iter().copied().fold(0.0, f32::max);
        assert!(most > 0.8 * all, "one jet went every way: {one:?}");
        let twice: f32 = with(&[("jet_count", 1.0), ("jet_gas", 100.0)]).iter().sum();
        assert!((1.6..2.4).contains(&(twice / all)), "{twice} of {all}");
    }

    /// How much of the way the gas's thickness goes up and down from cell to cell is teeth: up, down and
    /// up again (or the other way) in three cells running, averaged over seconds of Vinyl's jets on
    /// `cell` px cells with `set`, but for the cells beside the record.
    fn teeth(cell: f32, set: &[(&str, f32)]) -> f32 {
        let (device, queue, _turn) = device();
        let mut gases = Gases::new(&device);
        let look = &engine::host::gas::looks()[0].vals;
        for s in engine::host::gas::all() {
            assert!(gases.set("k", SETTINGS[s as usize].name, look[s as usize]));
        }
        let (side, radius, mm) = (428.0, 120.0, 0.16);
        // (The jets are for a record as big as Vinyl's: as strong for this smaller one's size.)
        let power = look[S::JET_POWER as usize] * radius * mm / (RADIUS * MM);
        assert!(gases.set("k", "jet_power", power));
        for (name, v) in set {
            assert!(gases.set("k", name, *v), "{name}");
        }
        let source = ONLY_A_DISC
            .replace("24.0, 25.0", "116.0, 119.0")
            .replace("vec2(50.0)", "vec2(214.0)");
        let at = GasPlace {
            uniforms: vec![0; 16],
            rect: [0.0, 0.0, side, side],
            ring: None,
            cells: (side / cell) as u32,
            body: Some([side / 2.0, side / 2.0, radius]),
            mm,
            colour: false,
        };
        let (mut torn, mut all) = (0.0, 0.0);
        for k in 1..=360 {
            let t = f64::from(k) / 60.0;
            gases.step(&device, &queue, "k", &source, &at, t).unwrap();
            if k < 60 || k % 20 != 0 {
                continue;
            }
            let g = densities(&device, &queue, gases.read("k").expect("a grid"));
            let n = g.len();
            let round = radius / side * n as f32 + 3.0;
            let far = |x: usize, y: usize| {
                let mid = n as f32 / 2.0 - 0.5;
                (x as f32 - mid).hypot(y as f32 - mid) > round
            };
            for y in 0..n {
                for x in 0..n - 3 {
                    for four in [
                        [0, 1, 2, 3].map(|i| (x + i, y)),
                        [0, 1, 2, 3].map(|i| (y, x + i)),
                    ] {
                        if !four.iter().all(|&(x, y)| far(x, y)) {
                            continue;
                        }
                        let v = four.map(|(x, y)| g[y][x]);
                        let d = [v[1] - v[0], v[2] - v[1], v[3] - v[2]];
                        all += d[1].abs();
                        if d[0] * d[1] < 0.0 && d[1] * d[2] < 0.0 {
                            torn += d.iter().fold(f32::MAX, |a, b| a.min(b.abs()));
                        }
                    }
                }
            }
        }
        assert!(all > 1.0, "there is gas: {all}");
        torn / all
    }

    #[test]
    fn swirl_never_tears_the_gas_into_teeth_on_coarse_cells() {
        // Olex 2026-12-31: "there's still some tearing occasionally on edges of swirls", in Wall. Swirl's
        // push turned about from one cell to the next.
        // (Summed over three lives of the jets: one alone goes anywhere from 1.3 to 1.7 times as torn as
        // without Swirl. With its push turning about, twice to 2.7 times.)
        let life = engine::host::gas::looks()[0].vals[S::JET_LIFE as usize];
        let [with, without] = [8.0, 0.0].map(|swirl| {
            let torn = |by: f32| teeth(4.0, &[("swirl", swirl), ("jet_life", by * life)]);
            torn(0.8) + torn(1.0) + torn(1.25)
        });
        eprintln!("teeth: {with:.5} with Swirl, {without:.5} without");
        assert!(with < 1.9 * without, "{with} torn, {without} without Swirl");
    }

    #[test]
    fn a_strong_jet_is_as_thick_in_few_long_steps_as_in_many() {
        // Olex 2026-12-28: "why swirl strands become jagged when it's low" (the steps a second).
        // Its whole push went in before the gas was carried, so the longer the step, the more gas
        // ran together at the jet's foot.
        let thickest = |fps| {
            let set = [
                ("jet_count", 4.0),
                ("jet_life", 20.0),
                ("jet_sway", 0.0),
                ("jet_power", 150.0),
                ("ink_spread", 0.0),
                ("turbulence", 0.0),
                ("nu", 0.005),
                ("wave", 500.0),
            ];
            let g = gas_at(fps, 200, &set);
            most_and_all(&g).0
        };
        let [few, many] = [30, 240].map(thickest);
        eprintln!("30 steps a second: {few:.2}; 240: {many:.2}");
        assert!(few < 1.25 * many, "{few} thick, {many} in short steps");
    }

    #[test]
    fn slower_flow_is_the_same_gas_in_slow_motion() {
        // Olex 2026-12-31: "How could we also make gas slower without increasing viscosity? Kinda like
        // a slowly propagating smoke from sigarette". At half speed it takes twice as long to come to
        // the same picture, and in the same time it has gone less far.
        let jets = [("jet_count", 6.0), ("jet_power", 100.0), ("swirl", 4.0)];
        let full = gas(&jets);
        let slow = gas(&[&jets[..], &[("flow_speed", 50.0)]].concat());
        let (mut off, mut most) = (0.0f32, 0.0f32);
        for (a, b) in full.iter().flatten().zip(slow.iter().flatten()) {
            off = off.max((a - b).abs());
            most = most.max(*a);
        }
        assert!(most > 0.05, "there is gas: {most}");
        assert!(off < 0.02 * most, "another picture: {off} of {most}");
    }

    #[test]
    fn a_stronger_jet_reaches_further_and_carries_as_much() {
        // How far from the middle there is gas worth seeing, and how much there is in all.
        let far = |power: f32| {
            let g = gas(&[
                ("jet_count", 6.0),
                ("jet_life", 20.0),
                ("jet_power", power),
                ("wave", 500.0),
                ("turbulence", 0.0),
            ]);
            let (middle, mut reach, mut all) = (g.len() as f32 / 2.0, 0.0f32, 0.0);
            for (y, row) in g.iter().enumerate() {
                for (x, v) in row.iter().enumerate() {
                    if *v > 0.05 {
                        reach = reach.max((x as f32 + 0.5 - middle).hypot(y as f32 + 0.5 - middle));
                    }
                    all += v;
                }
            }
            (reach, all)
        };
        let ((near, soft), (further, hard)) = (far(20.0), far(150.0));
        let past_the_rim = (further - RADIUS) / (near - RADIUS);
        assert!(past_the_rim > 1.3, "{near} to {further}");
        assert!((0.7..1.4).contains(&(hard / soft)), "{soft} and {hard}");
    }
}
