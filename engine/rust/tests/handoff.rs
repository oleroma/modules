//! The liquid on a graphics device of the engine's own, its maps handed to an app that draws on
//! another ([`engine::link::maps`]): the app's shader must read just what the engine's own host
//! draws, step after step, whether the maps are shared on the card (Direct3D 12) or cross as
//! bytes. Needs a graphics device: `cargo test --features share,gpu-test --test handoff` (on
//! Windows without a card, Microsoft's software one: `WGPU_FORCE_FALLBACK_ADAPTER=1`).
#![cfg(feature = "gpu-test")]

use engine::gpu::handoff::{Graphics, On};
use engine::host::{profile, Chip, Host, Shape};
use engine::link;
use engine::link::liquid::Liquid;
use engine::link::maps::{Bound, Freed, Maps};
use engine::link::tools::{self, Values};
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[path = "handoff/goo_draw.rs"]
mod goo_draw;

const APP: &str = "oryx-win";
const DT: f32 = 1.0 / 60.0;

fn wait<F: Future>(f: F) -> F::Output {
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

/// The app's device; the graphics card and the installed engine are the whole run's.
fn app() -> (wgpu::Device, wgpu::Queue, MutexGuard<'static, ()>) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    link::install(None, "");
    // (Its shaders compiled as the engine's: `wgpu` left to itself takes any compiler on the PATH,
    // and with GitHub's the software card draws another liquid.)
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(desc);
    let options = wgpu::RequestAdapterOptions {
        force_fallback_adapter: std::env::var_os("WGPU_FORCE_FALLBACK_ADAPTER").is_some(),
        ..Default::default()
    };
    let adapter = wait(instance.request_adapter(&options)).expect("a graphics device");
    let (device, queue) = wait(adapter.request_device(&Default::default())).expect("a device");
    (device, queue, turn)
}

/// A rounded frame round its middle, `w` by `h`.
fn outline(w: f32, h: f32) -> Vec<(f32, f32)> {
    let n = 32;
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let (x, y) = (a.cos(), a.sin());
            let round = 0.9 * h / 2.0;
            (
                x.signum() * (w / 2.0 - round) + round * x,
                y.signum() * (h / 2.0 - round) + round * y,
            )
        })
        .collect()
}

/// `t` read back: its rows, texel after texel.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    let texel = t.format().block_copy_size(None).unwrap();
    let row = (texel * t.width()).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * t.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        t.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    bytes
        .chunks(row as usize)
        .flat_map(|r| &r[..(texel * t.width()) as usize])
        .copied()
        .collect()
}

/// The engine's own host, its liquid on a chip of the app's device.
struct Direct {
    host: Host,
    shape: Shape,
}

impl Direct {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Direct {
        let mut host = Host::default();
        host.set_vals(&profile::values(APP).unwrap());
        host.read_back(true);
        let mut chip = Chip::new(device);
        let at = std::time::Instant::now();
        chip.warm(queue).unwrap();
        eprintln!("TRIAL warm {:?}", at.elapsed());
        host.attach_chip(chip);
        let shape = Shape {
            cx: 0.0,
            cy: 0.0,
            hx: 0.0,
            hy: 0.0,
            rc: 0.0,
        };
        Direct { host, shape }
    }

    fn set_shape(&mut self, w: f32, h: f32) {
        let (hx, hy) = (w / 2.0, h / 2.0);
        self.shape = Shape {
            cx: hx,
            cy: hy,
            hx,
            hy,
            rc: 0.0,
        };
        self.host.set_outline(Some(&outline(w, h)));
    }

    fn advance(&mut self, queue: &wgpu::Queue) {
        for _ in 0..self.host.due(DT) {
            self.host.step(self.host.step_len(), &self.shape, None);
        }
        self.host.run_chip(queue);
    }
}

/// Draws the look's maps as they are, one a target, with the app's shader's own group of them.
struct Painter {
    bound: Bound,
    draws: Vec<wgpu::RenderPipeline>,
    nothing: wgpu::BindGroup,
}

const MAPS: [&str; 4] = ["liqMap", "inkMap", "hgtMap", "glintMap"];

impl Painter {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Painter {
        let look = tools::look();
        let bound = Bound::new(device, queue, &look);
        let mut code = look.maps.clone();
        code += "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
            return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
        }\n";
        for m in MAPS {
            code += &format!(
                "@fragment fn fs_{m}(@builtin(position) p: vec4f) -> @location(0) vec4f {{
                    return textureLoad({m}, vec2i(p.xy), 0);
                }}\n"
            );
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let none = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&none), Some(bound.layout())],
            immediate_size: 0,
        });
        let draws = MAPS
            .iter()
            .map(|m| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: None,
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(&format!("fs_{m}")),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .collect();
        let nothing = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &none,
            entries: &[],
        });
        Painter {
            bound,
            draws,
            nothing,
        }
    }

    /// `maps` drawn as big as `like`, and read back.
    fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        maps: &Arc<Maps>,
        like: [wgpu::Extent3d; 4],
    ) -> Vec<Vec<u8>> {
        let mut encoder = device.create_command_encoder(&Default::default());
        self.bound.show(queue, &encoder, maps).expect("shown");
        let targets: Vec<_> = like
            .iter()
            .zip(&self.draws)
            .map(|(&size, draw)| {
                let t = device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = t.create_view(&Default::default());
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Default::default(),
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(draw);
                pass.set_bind_group(0, &self.nothing, &[]);
                pass.set_bind_group(1, self.bound.group(), &[]);
                pass.draw(0..3, 0..1);
                drop(pass);
                t
            })
            .collect();
        queue.submit([encoder.finish()]);
        targets.iter().map(|t| read(device, queue, t)).collect()
    }
}

/// How far apart two pictures are: the most at any byte, and how many bytes are more than 1 off.
#[derive(Debug)]
#[allow(dead_code)]
struct Apart {
    most: u8,
    bytes: usize,
    of: usize,
}

impl Apart {
    fn of(a: &[u8], b: &[u8]) -> Apart {
        let off = || a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
        Apart {
            most: off().max().unwrap_or(0),
            bytes: off().filter(|&x| x > 1).count(),
            of: b.len(),
        }
    }
}

/// The maps `d` drew last, read back on its own device once the card is done with them.
fn drawn(d: &Direct, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<Vec<u8>> {
    let maps = d.host.chip().unwrap().liquid().maps().unwrap();
    maps.iter().map(|t| read(device, queue, t)).collect()
}

/// What the app reads of the maps handed to it is, to the bit, what that very liquid drew on the
/// engine's own device, each step's and at each size.
#[test]
fn the_app_reads_the_maps_the_engine_draws() {
    let (device, queue, _turn) = app();
    let mut painter = Painter::new(&device, &queue);
    let mut graphics = Graphics::new(&On::of(&device)).unwrap();
    let (own, own_queue) = (graphics.device().clone(), graphics.queue().clone());
    let mut d = Direct::new(&own, &own_queue);
    let freed: Freed = Arc::default();
    let uniform = tools::look().maps_uniform;
    // Each size its own grid: the sets of maps are made anew, those before still being drawn.
    for (w, h) in [(300.0, 40.0), (420.0, 56.0)] {
        d.set_shape(w, h);
        for k in 0..12 {
            if k == 3 {
                d.host.burst();
                let ink = engine::host::argb([0.1, 0.5, 0.9], 1.0);
                d.host.pour(&d.shape, (60.0, 0.0), ink);
            }
            d.advance(&own_queue);
            for slot in std::mem::take(&mut *freed.lock().unwrap()) {
                graphics.freed(slot);
            }
            let maps = d.host.chip().unwrap().liquid().maps().unwrap();
            let like = maps.map(|t| t.size());
            let handed = graphics.hand(maps).unwrap().expect("a set to draw into");
            let handed = Arc::new(Maps::handed(&handed, &uniform, &freed).unwrap());
            // (Read by the app first: nothing else has waited for the engine's queue.)
            let theirs = painter.paint(&device, &queue, &handed, like);
            for (n, (a, b)) in theirs.iter().zip(drawn(&d, &own, &own_queue)).enumerate() {
                assert!(
                    *a == b,
                    "{} at step {k} of {w}: {:?}",
                    MAPS[n],
                    Apart::of(a, &b)
                );
            }
            #[cfg(all(feature = "share", windows))]
            assert!(
                matches!(handed.pictures, engine::link::maps::Pictures::Shared(_)),
                "the maps stay on the card"
            );
        }
    }
    assert_eq!(graphics.error(), None);
}

/// A half float's number.
fn half(h: u16) -> f32 {
    let (e, m) = (i32::from((h >> 10) & 31), f32::from(h & 1023) / 1024.0);
    let v = match e {
        0 => m * 2f32.powi(-14),
        31 if m > 0.0 => f32::NAN,
        31 => f32::INFINITY,
        _ => (1.0 + m) * 2f32.powi(e - 15),
    };
    if h >> 15 == 1 {
        -v
    } else {
        v
    }
}

/// What a step left: its maps, and in words how its flow stands and what the host read back.
struct Left {
    maps: Vec<Vec<u8>>,
    flow: String,
}

fn left(d: &Direct, device: &wgpu::Device, queue: &wgpu::Queue) -> Left {
    let t = d.host.chip().unwrap().liquid().read().unwrap();
    let raw = read(device, queue, t);
    let cells: Vec<[f32; 3]> = raw
        .chunks(8)
        .map(|c| std::array::from_fn(|k| half(u16::from_le_bytes([c[2 * k], c[2 * k + 1]]))))
        .collect();
    let speed = |c: &[f32; 3]| c[1].hypot(c[2]);
    let fastest = (0..cells.len()).max_by(|&a, &b| speed(&cells[a]).total_cmp(&speed(&cells[b])));
    let at = fastest.unwrap();
    let broken = cells.iter().flatten().filter(|v| !v.is_finite()).count();
    let w = t.width() as usize;
    let o = d.host.out();
    let flow = format!(
        "fastest {:?} at {}, {} of {w}; {broken} not finite; read back flow {} {}, top {}, kinetic {}",
        cells[at],
        at % w,
        at / w,
        o.flow_x,
        o.flow_y,
        o.top,
        o.kinetic
    );
    let maps = drawn(d, device, queue);
    Left { maps, flow }
}

/// The liquid runs on `a` as it does on `b`, a device and its queue each. The card is waited for
/// after each step: the liquid heeds what it last read back, and that comes when it comes.
/// (A test for each two devices: making the liquid's passes takes most of its time in CI, on
/// Microsoft's software card.)
fn the_same_on(a: (&wgpu::Device, &wgpu::Queue), b: (&wgpu::Device, &wgpu::Queue)) {
    let run = |(device, queue): (&wgpu::Device, &wgpu::Queue)| {
        let mut d = Direct::new(device, queue);
        d.set_shape(300.0, 40.0);
        (0..12)
            .map(|k| {
                if k == 3 {
                    d.host.burst();
                }
                d.advance(queue);
                assert_eq!(d.host.chip().unwrap().error(), None);
                left(&d, device, queue)
            })
            .collect::<Vec<_>>()
    };
    let mut wrong = String::new();
    for (k, (a, b)) in run(a).iter().zip(&run(b)).enumerate() {
        for (n, map) in MAPS.iter().enumerate().take(3) {
            let off = Apart::of(&a.maps[n], &b.maps[n]);
            if off.most > 1 {
                wrong += &format!("{map} at step {k}: {off:?}\n");
                wrong += &format!("    {}\n    not {}\n", a.flow, b.flow);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn the_liquid_is_the_same_each_time_on_the_apps_device() {
    let (device, queue, _turn) = app();
    the_same_on((&device, &queue), (&device, &queue));
}

#[test]
fn the_liquid_is_the_same_each_time_on_the_engines_own_device() {
    let (device, _queue, _turn) = app();
    let own = Graphics::new(&On::of(&device)).unwrap();
    the_same_on((own.device(), own.queue()), (own.device(), own.queue()));
}

#[test]
fn the_liquid_is_the_same_on_the_engines_own_device() {
    let (device, queue, _turn) = app();
    let own = Graphics::new(&On::of(&device)).unwrap();
    the_same_on((own.device(), own.queue()), (&device, &queue));
}

#[test]
fn the_liquid_is_the_same_where_its_maps_cross_as_bytes() {
    let (device, queue, _turn) = app();
    let own = Graphics::new(&On::Other).unwrap();
    the_same_on((own.device(), own.queue()), (&device, &queue));
}

#[test]
fn maps_held_by_the_app_are_never_drawn_over() {
    let (device, queue, _turn) = app();
    let mut painter = Painter::new(&device, &queue);
    let mut l = Liquid::default();
    l.set(&Values::of(APP));
    l.on(Some(On::of(&device)));
    l.set_shape((300.0, 40.0), &outline(300.0, 40.0));
    let mut held = Vec::new();
    for k in 0..12 {
        l.burst();
        l.advance(Some(DT));
        assert_eq!(l.shot().error, None, "at step {k}");
        held.push(l.shot().maps.clone().expect("maps"));
    }
    // Held all, it's given no more than there are; let go, the newest comes.
    let last = held.last().cloned().unwrap();
    held.clear();
    l.advance(Some(DT));
    l.advance(Some(DT));
    assert!(!Arc::ptr_eq(&last, l.shot().maps.as_ref().unwrap()));
    let one = wgpu::Extent3d {
        width: 16,
        height: 16,
        depth_or_array_layers: 1,
    };
    let kept = l.shot().maps.clone().unwrap();
    let before = painter.paint(&device, &queue, &kept, [one; 4]);
    for _ in 0..12 {
        l.burst();
        l.advance(Some(DT));
    }
    let after = painter.paint(&device, &queue, &kept, [one; 4]);
    assert!(before == after, "the maps held changed");
    // Let go of the device, it still moves, on the processor.
    l.on(None);
    let steps = l.shot().steps;
    l.advance(Some(DT));
    assert!(l.shot().steps > steps && l.shot().maps.is_some());
}
