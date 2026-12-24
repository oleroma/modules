//! The liquid on a graphics device of the engine's own, its maps handed to an app that draws on
//! another ([`engine::link::maps`]): the app's shader must read just what the engine's own host
//! draws, step after step, whether the maps are shared on the card (Direct3D 12) or cross as
//! bytes. Needs a graphics device: `cargo test --features share,gpu-test --test handoff` (on
//! Windows without a card, Microsoft's software one: `WGPU_FORCE_FALLBACK_ADAPTER=1`).
#![cfg(feature = "gpu-test")]

use engine::gpu::handoff::On;
use engine::host::{profile, Chip, Host, Shape};
use engine::link::liquid::Liquid;
use engine::link::maps::{Bound, Pictures};
use engine::link::tools::{self, Values};
use engine::link::{self, Link};
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

/// `t` read back: RGBA rows.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    let row = (4 * t.width()).next_multiple_of(256);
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
        .flat_map(|r| &r[..4 * t.width() as usize])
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
        chip.warm(queue).unwrap();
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

    /// The maps `liquid` last gave, drawn as big as `like`, and read back.
    fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        liquid: &Liquid,
        like: [wgpu::Extent3d; 4],
    ) -> Vec<Vec<u8>> {
        let mut encoder = device.create_command_encoder(&Default::default());
        if let Some(m) = &liquid.shot().maps {
            self.bound.show(queue, &encoder, m).expect("shown");
        }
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

#[test]
fn the_app_reads_the_maps_the_engine_draws() {
    let (device, queue, _turn) = app();
    let file = unsafe { Link::new(link::api(), "test") }.unwrap();
    link::install(Some(file), "");
    let mut painter = Painter::new(&device, &queue);
    let mut l = Liquid::default();
    l.set(&Values::of(APP));
    l.on(Some(On::of(&device)));
    let mut d = Direct::new(&device, &queue);
    // Another just like it: how far two runs of the same steps are apart on this card.
    let mut twin = Direct::new(&device, &queue);
    // And its maps handed over as bytes: what the engine draws on a device of its own.
    let mut told = Liquid::default();
    told.set(&Values::of(APP));
    told.on(Some(On::Other));
    let mut wrong = String::new();
    // Each size its own grid: the sets of maps are made anew, those before still being drawn.
    for (w, h) in [(300.0, 40.0), (420.0, 56.0)] {
        l.set_shape((w, h), &outline(w, h));
        told.set_shape((w, h), &outline(w, h));
        d.set_shape(w, h);
        twin.set_shape(w, h);
        for k in 0..12 {
            if k == 3 {
                for l in [&mut l, &mut told] {
                    l.burst();
                    l.pour((60.0, 0.0), [0.1, 0.5, 0.9]);
                }
                let ink = engine::host::argb([0.1, 0.5, 0.9], 1.0);
                for d in [&mut d, &mut twin] {
                    d.host.burst();
                    d.host.pour(&d.shape, (60.0, 0.0), ink);
                }
            }
            l.advance(Some(DT));
            told.advance(Some(DT));
            d.advance(&queue);
            twin.advance(&queue);
            assert_eq!(l.shot().error, None);
            assert!(link::in_file(), "{}", link::status());
            let chip = d.host.chip().unwrap();
            assert_eq!(chip.error(), None);
            let maps = chip.liquid().maps().unwrap();
            let theirs = painter.paint(&device, &queue, &l, maps.map(|t| t.size()));
            let again = painter.paint(&device, &queue, &l, maps.map(|t| t.size()));
            let bytes = &told.shot().maps.as_ref().unwrap().pictures;
            #[allow(irrefutable_let_patterns)]
            let Pictures::Bytes(bytes) = bytes
            else {
                panic!("not bytes");
            };
            for (n, (a, t)) in theirs.iter().zip(maps).enumerate() {
                let b = read(&device, &queue, t);
                if n == 3 {
                    // (Which of two flakes in a cell shows is the card's to pick, run by run.)
                    let lit = |m: &[u8]| m.iter().filter(|&&x| x > 0).count() as f32;
                    let (a, b) = (lit(a), lit(&b));
                    assert!(
                        (a - b).abs() <= 0.05 * b,
                        "glints at step {k}: {a} lit, not {b}"
                    );
                    continue;
                }
                let own = twin.host.chip().unwrap().liquid().maps().unwrap()[n];
                let own = Apart::of(&read(&device, &queue, own), &b);
                let off = Apart::of(a, &b);
                if off.most > 1 {
                    let at = a
                        .iter()
                        .zip(&b)
                        .position(|(a, b)| a.abs_diff(*b) > 1)
                        .unwrap();
                    wrong += &format!(
                        "{} at step {k} of {w}: {off:?} from byte {at} ({} not {}), read again {:?}, \
                         as bytes {:?}, the host's own twin {own:?}\n",
                        MAPS[n],
                        a[at],
                        b[at],
                        Apart::of(&again[n], &b),
                        Apart::of(&bytes[n].rgba, &b),
                    );
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
    #[cfg(all(feature = "share", windows))]
    assert!(
        matches!(
            l.shot().maps.as_ref().unwrap().pictures,
            engine::link::maps::Pictures::Shared(_)
        ),
        "the maps stay on the card"
    );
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
    let before = painter.paint(&device, &queue, &l, [one; 4]);
    let kept = l.shot().maps.clone();
    for _ in 0..12 {
        l.burst();
        l.advance(Some(DT));
    }
    let mut encoder = device.create_command_encoder(&Default::default());
    painter
        .bound
        .show(&queue, &encoder, kept.as_ref().unwrap())
        .unwrap();
    encoder.insert_debug_marker("shown");
    queue.submit([encoder.finish()]);
    let mut again = Liquid::default();
    again.advance(None);
    let after = painter.paint(&device, &queue, &again, [one; 4]);
    assert!(before == after, "the maps held changed");
    // Let go of the device, it still moves, on the processor.
    l.on(None);
    let steps = l.shot().steps;
    l.advance(Some(DT));
    assert!(l.shot().steps > steps && l.shot().maps.is_some());
}
