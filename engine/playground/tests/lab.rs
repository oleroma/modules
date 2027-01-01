//! The lab as the page runs it, on this computer's graphics device (Linux without one: Mesa's
//! lavapipe): each look steps, answers the pointer and draws. Pictures (PPM) go to
//! build/playground/check when LAB_PICTURES is set; LAB_SET ("nu=0.1,jet_count=12") changes settings and
//! LAB_SECONDS how long each runs.

use playground::goo::Stream;
use playground::looks::Look;
use playground::Lab;
use std::path::Path;

const SIDE: u32 = 480;
const FRAME: f32 = 1.0 / 60.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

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

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = wait(instance.request_adapter(&Default::default())).expect("a graphics device");
    wait(adapter.request_device(&engine::gpu::clock::timed(&adapter))).expect("a device")
}

/// The lab's picture, rgba bytes.
fn picture(lab: &mut Lab, device: &wgpu::Device) -> Vec<u8> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    lab.draw(&texture.create_view(&Default::default()));
    let row = (SIDE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let back = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    lab.copy(&texture, &back, row);
    back.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the picture back"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("drawn");
    let bytes = back.slice(..).get_mapped_range().expect("mapped");
    bytes
        .chunks(row as usize)
        .flat_map(|r| &r[..(SIDE * 4) as usize])
        .copied()
        .collect()
}

fn save(look: Look, name: &str, rgba: &[u8]) {
    if std::env::var_os("LAB_PICTURES").is_none() {
        return;
    }
    let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/playground/check");
    std::fs::create_dir_all(&to).expect("the folder");
    let mut ppm = format!("P6 {SIDE} {SIDE} 255\n").into_bytes();
    ppm.extend(rgba.chunks(4).flat_map(|p| &p[..3]));
    std::fs::write(to.join(format!("{look:?}-{name}.ppm")), ppm).expect("saved");
}

/// How many pixels differ by more than a few steps of 8-bit colour.
fn moved(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 12))
        .count()
}

#[test]
fn each_look_runs_answers_the_pointer_and_draws() {
    let (device, queue) = device();
    let mut lab = Lab::new(device.clone(), queue, FORMAT);
    lab.size(SIDE as f32, SIDE as f32, 1.0);
    let set = std::env::var("LAB_SET").unwrap_or_default();
    let seconds = std::env::var("LAB_SECONDS").map_or(0.5, |s| s.parse().expect("seconds"));
    let frames = (seconds / FRAME) as usize;
    let run = |lab: &mut Lab, n: usize| {
        for _ in 0..n {
            lab.step(FRAME);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("stepped");
        }
    };
    for look in Look::ALL {
        lab.start(look);
        for (name, v) in set.split(',').filter_map(|s| s.split_once('=')) {
            lab.set(name, v.parse().expect("a number"));
        }
        run(&mut lab, frames);
        let before = picture(&mut lab, &device);
        save(look, "still", &before);
        // Taken by its middle and thrown aside, then stirred.
        let middle = SIDE as f32 / 2.0;
        assert!(lab.grab(middle, middle), "{look:?}: nothing to take");
        for _ in 0..6 {
            lab.drag(6.0, 0.0);
            run(&mut lab, 1);
        }
        lab.release();
        lab.tap(middle, middle);
        for k in 0..12 {
            let x = 70.0 + 12.0 * k as f32;
            lab.stir(Some(Stream {
                x,
                y: middle,
                vx: 12.0 / FRAME,
                vy: 0.0,
            }));
            run(&mut lab, 1);
        }
        lab.stir(None);
        run(&mut lab, 6);
        let after = picture(&mut lab, &device);
        save(look, "stirred", &after);
        assert_eq!(lab.error(), None, "{look:?}");
        assert!(moved(&before, &after) > 500, "{look:?}: nothing moved");
        assert!(lab.stats()[0] > 8.0, "{look:?}: no grid");
    }
}

#[test]
fn every_setting_on_the_page_is_one_the_look_takes() {
    use engine::host::settings::SETTINGS;
    let (device, queue) = device();
    let mut lab = Lab::new(device, queue, FORMAT);
    for look in Look::ALL {
        lab.start(look);
        for s in SETTINGS.iter().filter(|s| look.uses(s)) {
            assert!(lab.set(s.name, s.default), "{look:?}: {}", s.name);
        }
        assert!(!lab.set("no such setting", 1.0));
    }
}

/// The named values run and draw: those a look starts from (the engine's) and the page's own tests
/// (web/tests.json). Pictures go beside the others.
#[test]
fn every_named_start_and_test_runs_with_settings_its_look_has() {
    let tests: serde_json::Value =
        serde_json::from_str(include_str!("../web/tests.json")).expect("JSON");
    let seconds = std::env::var("LAB_SECONDS").map_or(0.5, |s| s.parse::<f32>().expect("seconds"));
    let (device, queue) = device();
    let mut lab = Lab::new(device.clone(), queue, FORMAT);
    lab.size(SIDE as f32, SIDE as f32, 1.0);
    let mut named = Vec::new();
    for look in Look::ALL {
        lab.start(look);
        let page: serde_json::Value = serde_json::from_str(&lab.settings()).expect("JSON");
        let starts = page["starts"].as_array().expect("a list").clone();
        named.extend(starts.into_iter().map(|t| (look, t)));
    }
    assert_eq!(named.len(), 5, "Vinyl's");
    for t in tests.as_array().expect("a list") {
        let look = match t["look"].as_str() {
            Some("Swipely") => Look::Swipely,
            Some("Oryx win") => Look::OryxWin,
            Some("Vinyl") => Look::Vinyl,
            other => panic!("{t}: no look {other:?}"),
        };
        named.push((look, t.clone()));
    }
    for (look, t) in &named {
        let (look, name) = (*look, t["name"].as_str().expect("a name"));
        lab.start(look);
        for (s, v) in t["set"].as_object().expect("settings") {
            let v = v.as_f64().expect("a number") as f32;
            assert!(lab.set(s, v), "{name}: no setting {s}");
        }
        for _ in 0..(seconds / FRAME) as usize {
            lab.step(FRAME);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("stepped");
        }
        assert_eq!(lab.error(), None, "{name}");
        let shown = picture(&mut lab, &device);
        save(look, &name.replace(' ', "-"), &shown);
        // (Swipely's liquid at rest is a dim purple, 94 of 255 in red.)
        assert!(
            shown.chunks(4).any(|p| p[..3].iter().any(|c| *c > 80)),
            "{name}: dark"
        );
    }
}

/// Every note and hit of the music blows a jet; without it the air stays clear. LAB_SOUND (32-bit floats,
/// 48,000 a second) plays another sound, LAB_PICTURES saves a picture every half second.
#[test]
fn music_blows_the_records_jets() {
    const RATE: usize = 48_000;
    let (device, queue) = device();
    let mut lab = Lab::new(device.clone(), queue, FORMAT);
    lab.size(SIDE as f32, SIDE as f32, 1.0);
    lab.start(Look::Vinyl);
    let set = std::env::var("LAB_SET").unwrap_or_default();
    let given = set.split(',').filter_map(|s| s.split_once('='));
    let given = given.map(|(name, v)| (name, v.parse().expect("a number")));
    let music = [
        ("jet_count", 0.0),
        ("jet_haze", 0.0),
        ("music_power", 60.0),
        ("record_size", 160.0),
    ];
    for (name, v) in music.into_iter().chain(given) {
        assert!(lab.set(name, v), "{name}");
    }
    let sound: Vec<f32> = match std::env::var_os("LAB_SOUND") {
        Some(file) => std::fs::read(file)
            .expect("the sound")
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        None => (0..RATE)
            .map(|i| 0.4 * (std::f32::consts::TAU * 60.0 * i as f32 / RATE as f32).sin())
            .collect(),
    };
    let seconds = std::env::var("LAB_SECONDS").map_or(0.5, |s| s.parse().expect("seconds"));
    let frames = (seconds / FRAME) as usize;
    let mut step = |lab: &mut Lab, n: usize| {
        for _ in 0..n {
            lab.step(FRAME);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("stepped");
        }
    };
    step(&mut lab, 6);
    let silent = picture(&mut lab, &device);
    let pieces: Vec<&[f32]> = sound.chunks((RATE as f32 * FRAME) as usize).collect();
    for k in 0..frames {
        lab.hear(RATE as f32, pieces[k % pieces.len()]);
        step(&mut lab, 1);
        if k % 30 == 29 {
            let now = picture(&mut lab, &device);
            save(Look::Vinyl, &format!("music-{:03}", k / 30), &now);
        }
    }
    assert_eq!(lab.error(), None);
    let loud = picture(&mut lab, &device);
    assert!(moved(&silent, &loud) > 500, "the bass blew no jet");
}

/// Paused, the gas freezes: its swirls hang where they are, and moving the record moves only the gas
/// beside it. Going on thaws it. LAB_PICTURES saves each moment.
#[test]
fn a_paused_records_gas_freezes_and_a_push_stays_near_it() {
    let (device, queue) = device();
    let mut lab = Lab::new(device.clone(), queue, FORMAT);
    lab.size(SIDE as f32, SIDE as f32, 1.0);
    lab.start(Look::Vinyl);
    let set = std::env::var("LAB_SET").unwrap_or_default();
    let given = set.split(',').filter_map(|s| s.split_once('='));
    let given = given.map(|(name, v)| (name, v.parse().expect("a number")));
    for (name, v) in [("freeze", 1.0), ("record_size", 160.0)]
        .into_iter()
        .chain(given)
    {
        assert!(lab.set(name, v), "{name}");
    }
    let run = |lab: &mut Lab, seconds: f32, drag: f32| {
        for _ in 0..(seconds / FRAME).round() as usize {
            lab.drag(drag, 0.0);
            lab.step(FRAME);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("stepped");
        }
        assert_eq!(lab.error(), None);
        picture(lab, &device)
    };
    let middle = SIDE as f32 / 2.0;
    let playing = run(&mut lab, 2.5, 0.0);
    lab.tap(middle, middle);
    let frozen = run(&mut lab, 2.0, 0.0);
    let later = run(&mut lab, 2.0, 0.0);
    lab.grab(middle, middle);
    let pushed = run(&mut lab, 0.2, 8.0);
    lab.release();
    let left = run(&mut lab, 1.0, 0.0);
    lab.grab(middle + 96.0, middle);
    let back = run(&mut lab, 0.2, -8.0);
    lab.release();
    lab.tap(middle, middle);
    let thawed = run(&mut lab, 2.0, 0.0);
    for (name, p) in [
        ("0-playing", &playing),
        ("1-frozen", &frozen),
        ("2-later", &later),
        ("3-pushed", &pushed),
        ("4-left", &left),
        ("5-back", &back),
        ("6-thawed", &thawed),
    ] {
        save(Look::Vinyl, &format!("freeze-{name}"), p);
    }
    // (Dither and rounding aside.)
    let far = |p: &[u8]| -> Vec<u8> {
        let row = (SIDE * 4) as usize;
        p.chunks(row).flat_map(|r| &r[..row / 5]).copied().collect()
    };
    assert!(moved(&frozen, &later) < 500, "frozen, it hangs still");
    let (off, all) = (moved(&far(&later), &far(&pushed)), moved(&later, &pushed));
    assert!(
        all > 5000 && off < all / 10,
        "it moves near the record: {off} of {all}"
    );
    assert!(moved(&back, &thawed) > 5000, "it flows again");
}
