//! A gas in an engine file, on the app's own Vulkan device ([`engine::link::gas`]): what the app
//! reads must be just what the built-in engine draws, step after step and through a new grid size,
//! and a swap back must go on. Needs Vulkan (Mesa's lavapipe will do):
//! `cargo test --features gpu-test,share-vulkan --test same_device`, with `ENGINE_FILE` for a built
//! library instead of this engine's own table.
#![cfg(all(feature = "gpu-test", feature = "share-vulkan"))]

use engine::host::gas::GasPlace;
use engine::link::{self, gas::Gas, tools, Link};
use engine::work::Count;
use std::future::Future;
use std::sync::{Arc, Mutex};

const SOURCE: &str = "
fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let near = 1.0 - smoothstep(10.0, 20.0, length(p - vec2(50.0, 80.0)));
    return vec4(near * 4.0, near * 30.0, near * -80.0, near);
}
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    return vec4(sim_picture(p / 100.0).rgb, 1.0);
}";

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

struct App {
    device: wgpu::Device,
    queue: wgpu::Queue,
    wrong: Arc<Mutex<Vec<String>>>,
}

fn app() -> Option<App> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let adapter = wait(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = wait(adapter.request_device(&Default::default())).ok()?;
    let wrong = Arc::new(Mutex::new(Vec::new()));
    let said = wrong.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
        said.lock().unwrap().push(e.to_string());
    }));
    Some(App {
        device,
        queue,
        wrong,
    })
}

fn place(cells: u32) -> GasPlace {
    GasPlace {
        uniforms: vec![0; 304],
        rect: [0.0, 0.0, 100.0, 100.0],
        ring: None,
        cells,
        body: Some([50.0, 50.0, 8.0]),
        mm: 0.05,
        colour: true,
    }
}

impl App {
    /// `t` through a pass that samples it, as an app's shader reads it.
    fn seen(&self, t: &wgpu::Texture) -> Vec<u8> {
        let size = t.size();
        let to = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(
                    "@group(0) @binding(0) var t: texture_2d<f32>;
                @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                    return vec4(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
                }
                @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
                    return textureLoad(t, vec2<i32>(p.xy), 0);
                }"
                    .into(),
                ),
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(to.format().into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&t.create_view(&Default::default())),
            }],
        });
        let mut e = self.device.create_command_encoder(&Default::default());
        {
            let view = to.create_view(&Default::default());
            let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([e.finish()]);
        self.back(&to)
    }

    /// `to` read back, row after row.
    fn back(&self, to: &wgpu::Texture) -> Vec<u8> {
        let size = to.size();
        let row = (8 * size.width).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            to.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([e.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        bytes
            .chunks(row as usize)
            .flat_map(|r| &r[..8 * size.width as usize])
            .copied()
            .collect()
    }

    /// Steps `gas` once a frame from `from`, `n` times, and gives what the app sees of it.
    fn run(&self, gas: &mut Gas, cells: u32, from: f64, n: u32) -> (Vec<u8>, Vec<u8>) {
        let mut t = from;
        for _ in 0..n {
            t += 1.0 / 60.0;
            gas.step(&self.device, &self.queue, "k", SOURCE, &place(cells), t)
                .expect("a step");
            // A frame of the app's own reads it each time, not waited for.
            self.queue.submit([]);
        }
        (
            self.seen(gas.read("k").expect("a grid")),
            self.seen(gas.colour("k").expect("its colour")),
        )
    }
}

fn set_up(app: &App) -> Gas {
    let mut gas = Gas::new(&app.device);
    gas.set("k", "swirl", 3.0);
    gas.set("k", "turbulence", 0.6);
    let red_blue = [255, 0, 0, 255, 0, 0, 255, 255];
    gas.picture(&app.device, &app.queue, "k", Some(([2, 1], &red_blue)));
    gas
}

#[test]
fn a_files_gas_on_the_apps_device_is_the_built_in_one() {
    let Some(app) = app() else {
        eprintln!("no Vulkan here: nothing to share");
        return;
    };
    link::install(None, "");
    let mut own = set_up(&app);
    let small = app.run(&mut own, 48, 0.0, 12);
    let big = app.run(&mut own, 96, 1.0, 12);
    assert!(small.0.iter().any(|b| *b != 0) && small.1.iter().any(|b| *b != 0));

    let mut gas = set_up(&app);
    app.run(&mut gas, 48, 0.0, 3);
    // ENGINE_FILE: a real one (engine/android's library), with a `wgpu` of its own. Else this
    // engine's table, handed over as a file's.
    let path = std::env::var_os("ENGINE_FILE");
    // SAFETY: this repo's own engine; its table lives as long as the program.
    let file = || match &path {
        Some(p) => unsafe { Link::load(p.as_ref(), "test") }.expect("an engine file"),
        None => unsafe { Link::new(link::api(), "test") }.expect("a table"),
    };
    link::install(Some(file()), "");
    let before = tools::work();
    // From calm in the file, set and shown as it was; a new grid size lets the old grids go.
    assert!(app.run(&mut gas, 48, 0.0, 12) == small, "the same gas");
    assert!(app.run(&mut gas, 96, 1.0, 12) == big, "at a new size too");
    assert!(link::in_file(), "{}", link::status());
    // The app's device was opened with no times asked for; the engine's own on it has them.
    let w = tools::work().since(&before);
    assert_eq!(w.get(Count::Steps), 24);
    assert!(w.get(Count::Timed) > 0, "timed on the app's device");
    assert!(gas.status().contains("96×96"), "{}", gas.status());
    // The file says what it needs too: a frame's worth more steps, and the music once something hears it.
    let needs = gas.needs("k", SOURCE, &place(96));
    assert!(needs.step && !needs.music);
    gas.set("k", "swirl_follows", 1.0);
    assert!(gas.needs("k", SOURCE, &place(96)).music);
    gas.set("k", "swirl_follows", 0.0);
    // Another file, then back to the built-in engine.
    link::install(Some(file()), "");
    assert!(
        app.run(&mut gas, 48, 0.0, 12) == small,
        "after another swap"
    );
    link::restart();
    assert!(app.run(&mut gas, 48, 0.0, 12) == small, "after a restart");
    assert!(link::in_file(), "{}", link::status());
    link::install(None, "");
    assert!(app.run(&mut gas, 48, 0.0, 12) == small, "back again");
    link::restart();
    assert!(app.run(&mut gas, 48, 0.0, 12) == small, "the built-in one");
    // A source that doesn't compile fails the file, and the built-in engine says why.
    link::install(Some(file()), "");
    let bad = gas.step(&app.device, &app.queue, "bad", "fn no", &place(48), 0.1);
    assert!(bad.is_err() && !link::in_file(), "{}", link::status());
    drop(gas);
    assert_eq!(*app.wrong.lock().unwrap(), Vec::<String>::new());
}
