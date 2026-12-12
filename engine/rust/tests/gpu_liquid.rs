//! The liquid on the graphics card (`engine::gpu::liquid`) on a real device, fed by the host as Goo
//! lab feeds it: it fills its shape and rests, a finger stirs it, ink pours where it's poured, and
//! squeezed it piles up. Run with `--features gpu-test` (Linux without a card: Mesa's lavapipe).
#![cfg(feature = "gpu-test")]

use engine::gpu::liquid::Liquid;
use engine::host::{Host, Shape};
use engine::pushes::Finger;

/// One test on the graphics card at a time (each makes its own device).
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
    let adapter = pollster(instance.request_adapter(&Default::default()))
        .expect("a graphics device (on Linux without one, Mesa's lavapipe)");
    let (device, queue) = pollster(adapter.request_device(&Default::default())).expect("a device");
    (device, queue, turn)
}

fn pollster<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(out) = f.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

/// A map's texels (RGBA, 0..255), row by row.
fn texels(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<Vec<[u8; 4]>> {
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

/// A pill 240 × 120 px.
const SHAPE: Shape = Shape {
    cx: 200.0,
    cy: 200.0,
    hx: 120.0,
    hy: 60.0,
    rc: 60.0,
};

/// The host and the liquid, stepped `secs` at 60 a second, the finger as `finger` has it at each
/// time.
struct Run {
    host: Host,
    liquid: Liquid,
}

impl Run {
    fn new(device: &wgpu::Device, compress: f32) -> Run {
        let mut host = Host::default();
        host.gpu = true;
        host.set("compress", compress);
        Run {
            host,
            liquid: Liquid::new(device),
        }
    }

    fn go(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        secs: f32,
        finger: impl Fn(f32) -> Option<Finger>,
    ) {
        let n = (secs * 60.0) as usize;
        for k in 0..n {
            let f = finger(k as f32 / 60.0).map(|f| (f, (0.0, 0.0)));
            self.host.step(1.0 / 60.0, &SHAPE, f);
            for i in self.host.take_fed() {
                self.liquid.step(device, queue, &i).unwrap();
            }
        }
    }

    fn map(&self, device: &wgpu::Device, queue: &wgpu::Queue, k: usize) -> Vec<Vec<[u8; 4]>> {
        texels(device, queue, self.liquid.maps().unwrap()[k])
    }
}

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

#[test]
fn the_liquid_fills_its_shape_and_rests_when_nothing_moves_it() {
    let (device, queue, _turn) = device();
    let mut run = Run::new(&device, 1.0);
    run.go(&device, &queue, 1.0, |_| None);
    let [_, _, nx, ny] = run.liquid.grid();
    let flow = run.map(&device, &queue, 0);
    assert_eq!(flow.len(), ny as usize + 2);
    assert_eq!(flow[0].len(), nx as usize + 2);
    for row in &flow {
        for t in row {
            assert!(
                t[0].abs_diff(128) <= 1 && t[1].abs_diff(128) <= 1,
                "still: {t:?}"
            );
        }
    }
}

#[test]
fn a_finger_stirs_the_flow() {
    let (device, queue, _turn) = device();
    let mut run = Run::new(&device, 1.0);
    run.go(&device, &queue, 1.0, sweep);
    let flow = run.map(&device, &queue, 0);
    let most = flow
        .iter()
        .flatten()
        .map(|t| t[0].abs_diff(128).max(t[1].abs_diff(128)))
        .max()
        .unwrap();
    assert!(most > 10, "stirred: {most}");
}

#[test]
fn ink_pours_where_it_is_poured() {
    let (device, queue, _turn) = device();
    let mut run = Run::new(&device, 1.0);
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
    let spread = |compress: f32| {
        let mut run = Run::new(&device, compress);
        run.go(&device, &queue, 1.0, sweep);
        let height = run.map(&device, &queue, 2);
        let deep: Vec<u8> = height
            .iter()
            .flatten()
            .map(|t| t[2])
            .filter(|b| *b > 0)
            .collect();
        deep.iter().max().unwrap() - deep.iter().min().unwrap()
    };
    let stiff = spread(0.0);
    let soft = spread(1.0);
    assert!(stiff <= 1, "unsqueezable stays level: {stiff}");
    assert!(soft >= 4, "squeezed piles up: {soft}");
}
