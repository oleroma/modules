//! Every grid of the liquid's flow after each step, on fresh chips one after another: where the
//! first number that isn't one shows.
use super::{Sim, AUX, D, MASS, NONE, P, REACH, READ, TAKEN, THICK, V, WHIRL};
use crate::host::{profile, Chip, Host, Shape};

fn half(h: u16) -> f32 {
    let (s, e, m) = (h >> 15, (h >> 10) & 31, f32::from(h & 1023) / 1024.0);
    let v = match e {
        0 => m * 2f32.powi(-14),
        31 if m > 0.0 => f32::NAN,
        31 => f32::INFINITY,
        _ => (1.0 + m) * 2f32.powi(i32::from(e) - 15),
    };
    if s == 1 {
        -v
    } else {
        v
    }
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> (usize, Vec<f32>) {
    let texel = t.format().block_copy_size(None).unwrap();
    let row = (texel * t.width()).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * t.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: None,
    };
    encoder.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout,
        },
        t.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    let rows = bytes
        .chunks(row as usize)
        .flat_map(|r| r[..(texel * t.width()) as usize].to_vec())
        .collect::<Vec<u8>>();
    let values = if t.format() == wgpu::TextureFormat::Rgba16Float {
        let two = |c: &[u8]| half(u16::from_le_bytes([c[0], c[1]]));
        rows.chunks(2).map(two).collect::<Vec<_>>()
    } else {
        let four = |c: &[u8]| f32::from_le_bytes(c.try_into().unwrap());
        rows.chunks(4).map(four).collect()
    };
    (values.len() / (t.width() * t.height()) as usize, values)
}

fn name(i: usize) -> String {
    for (n, g) in [
        ("V", V),
        ("D", D),
        ("P", P),
        ("WHIRL", WHIRL),
        ("MASS", MASS),
        ("THICK", THICK),
    ] {
        if let Some(k) = g.iter().position(|&x| x == i) {
            return format!("{n}{k}");
        }
    }
    let one = [
        (AUX, "AUX"),
        (READ, "READ"),
        (REACH, "REACH"),
        (NONE, "NONE"),
        (TAKEN, "TAKEN"),
    ];
    let known = one
        .iter()
        .find(|(k, _)| *k == i)
        .map(|(_, n)| (*n).to_string());
    known.unwrap_or_else(|| format!("grid {i}"))
}

/// The solver with its pressure push changed as `PROBE_VARIANT` says.
pub(super) fn vary(code: String) -> String {
    let variant = std::env::var("PROBE_VARIANT").unwrap_or_default();
    let push = "select(vec2<f32>(0.0), crossed / carried, carried > vec2<f32>(0.0))";
    let safe = "crossed / max(carried, vec2<f32>(1e-6))";
    let v = "    var v = here.xy + pushed.x * at.ex + pushed.y * at.ey;";
    let (from, to) = match variant.as_str() {
        "safe" => (push, safe.to_string()),
        "carried" => (v, format!("    return vec4<f32>(carried, crossed);\n{v}")),
        "place" => (
            v,
            format!("    return vec4<f32>(at.size, u_sim.grid.z, at.ex.x, at.ey.y);\n{v}"),
        ),
        "pushed" => (v, format!("    return vec4<f32>(here.xy, pushed);\n{v}")),
        "moved" => (v, format!("    return moved;\n{v}")),
        "solid" => (
            v,
            format!("    return vec4<f32>(sim_solid_v(pos.xy), here.z, here.w);\n{v}"),
        ),
        _ => return code,
    };
    assert!(code.contains(from));
    code.replacen(from, &to, 1)
}

fn say(device: &wgpu::Device, queue: &wgpu::Queue, sim: &Sim) {
    for (i, t) in sim.grids.iter().enumerate() {
        if i > 6 {
            continue;
        }
        let (channels, v) = read(device, queue, t);
        if i < 2 {
            let w = t.width() as usize;
            for c in [0, 5 * w + 60, 12 * w + 90] {
                println!("    cell {c}: {:?}", &v[c * channels..(c + 1) * channels]);
            }
        }
        let w = t.width() as usize;
        let bad: Vec<usize> = (0..v.len()).filter(|&k| !v[k].is_finite()).collect();
        let sum: f64 = v
            .iter()
            .filter(|x| x.is_finite())
            .map(|x| f64::from(x.abs()))
            .sum();
        let mut hash = 0u64;
        for x in &v {
            hash = hash.wrapping_mul(0x100_0000_01b3) ^ u64::from(x.to_bits());
        }
        let firsts: Vec<String> = bad
            .iter()
            .take(4)
            .map(|k| {
                let (c, ch) = (k / channels, k % channels);
                format!("({},{}).{ch}", c % w, c / w)
            })
            .collect();
        println!(
            "    {:8} {:?} sum {sum:.6e} hash {hash:016x} bad {} {firsts:?}",
            name(i),
            t.size().width,
            bad.len()
        );
    }
}

#[test]
fn probe() {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(desc);
    let options = wgpu::RequestAdapterOptions {
        force_fallback_adapter: std::env::var_os("WGPU_FORCE_FALLBACK_ADAPTER").is_some(),
        ..Default::default()
    };
    let adapter = super::pollster_block_on(instance.request_adapter(&options)).unwrap();
    let (device, queue) =
        super::pollster_block_on(adapter.request_device(&Default::default())).unwrap();
    for run in 0..10 {
        let mut host = Host::default();
        host.set_vals(&profile::values("oryx-win").unwrap());
        host.read_back(true);
        let mut chip = Chip::new(&device);
        chip.warm(&queue).unwrap();
        host.attach_chip(chip);
        let shape = Shape {
            cx: 150.0,
            cy: 20.0,
            hx: 150.0,
            hy: 20.0,
            rc: 18.0,
        };
        for k in 0..1 {
            for _ in 0..host.due(1.0 / 60.0) {
                host.step(host.step_len(), &shape, None);
            }
            host.run_chip(&queue);
            println!("run {run} step {k}");
            let fluid = &host.chip().unwrap().liquid().fluid;
            for sim in fluid.sims.values().flatten() {
                println!(
                    "  steps {} v {} p {} m {} feed bad {}",
                    sim.steps,
                    sim.v,
                    sim.p,
                    sim.m,
                    read(&device, &queue, &sim.feed)
                        .1
                        .iter()
                        .filter(|x| !x.is_finite())
                        .count()
                );
                say(&device, &queue, sim);
            }
        }
    }
}
