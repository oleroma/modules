#![cfg(feature = "gpu-test")]
//! The menu's golden pictures (engine/spec/menu): each menu in scenes.txt drawn by `engine::menu` on
//! this computer's graphics chip, against what Swipely's own drawing made of it.
//! `MENU_BLESS=1` writes the pictures anew.

mod png;

use engine::look::golden::{self, Map};
use engine::menu::draw::{Dip, Menu, Water};
use engine::menu::goo::Skin;
use engine::menu::list::{op, Frame};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SIZE: usize = 360;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The liquid's cells across, and its reach, radii.
const CELLS: usize = 40;
const REACH: f32 = 2.6;
/// The dip's spots each way, and where its picture of a round hollow lies and how wide it is.
const DIP: usize = 128;
const HOLLOW: (f32, f32) = (35.0, 25.0);

fn spec(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../spec")
        .join(name)
}

fn text(name: &str) -> String {
    std::fs::read_to_string(spec(name)).unwrap()
}

struct Scene {
    name: String,
    look: HashMap<String, Vec<f32>>,
    words: Vec<u32>,
}

fn word(w: &str) -> u32 {
    if let Some(colour) = w.strip_prefix('#') {
        return u32::from_str_radix(colour, 16).unwrap();
    }
    match w.strip_prefix('i') {
        Some(n) => n.parse::<i32>().unwrap() as u32,
        None => w.parse::<f32>().unwrap().to_bits(),
    }
}

fn scenes() -> Vec<Scene> {
    let base = golden::scenes(&text("look/scenes.txt")).remove(0).vals;
    let mut out: Vec<Scene> = Vec::new();
    for line in text("menu/scenes.txt").lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            out.push(Scene {
                name: name.trim_end_matches(']').into(),
                look: base.clone(),
                words: Vec::new(),
            });
            continue;
        }
        let scene = out.last_mut().unwrap();
        if let Some(entry) = line.strip_prefix(':') {
            scene.words.extend(entry.split_whitespace().map(word));
            continue;
        }
        let (name, values) = line.split_once(' ').unwrap();
        let values: Vec<f32> = values.split(' ').map(|v| v.parse().unwrap()).collect();
        if name == "bloom" {
            scene.look.get_mut("fxA").unwrap()[1] = values[0];
        } else {
            scene.look.insert(name.into(), values);
        }
    }
    out
}

impl Scene {
    fn bloom(&self) -> bool {
        self.four("fxA")[1] > 0.0
    }
    fn four(&self, name: &str) -> [f32; 4] {
        let v = self.look.get(name).map_or(&[][..], |v| v);
        std::array::from_fn(|k| v.get(k).copied().unwrap_or(0.0))
    }
    fn uniforms(&self) -> Vec<f32> {
        let names = engine::look::wgsl_uniforms();
        names.iter().flat_map(|n| self.four(n)).collect()
    }
    fn dip(&self) -> Dip {
        let [x, y, spots, _] = self.four("dip");
        let hollow = |k: usize| {
            let (dx, dy) = ((k % DIP) as f32 - HOLLOW.0, (k / DIP) as f32 - HOLLOW.0);
            let v = (1.2 - dx.hypot(dy) / HOLLOW.1).clamp(0.0, 1.0);
            (v * 255.0).floor() / 255.0
        };
        Dip {
            version: 1,
            at: [x, y],
            step: if spots > 0.0 { 1.0 / spots } else { 0.0 },
            cols: DIP,
            rows: DIP,
            cover: (0..DIP * DIP).map(hollow).collect(),
        }
    }
    fn surface(&self) -> [f32; 14] {
        let (m, k) = (self.four("surfM"), self.four("surfK"));
        let (d, w) = (self.four("surfD"), self.four("surfW"));
        let mut s = [0.0; 14];
        s[0] = self.four("surf")[3];
        s[1..4].copy_from_slice(&m[..3]);
        s[4..6].copy_from_slice(&k[..2]);
        s[6..10].copy_from_slice(&d);
        s[10..].copy_from_slice(&w);
        s
    }
}

/// A device, the menu drawn on it, and the liquid's maps.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    menu: Menu,
    maps: Vec<wgpu::Texture>,
}

fn block<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// A byte's share of 255 as a half float: the software graphics chip blends bytes in bytes.
fn half(b: u8) -> [u8; 2] {
    if b == 0 {
        return [0; 2];
    }
    let bits = (b as f32 / 255.0).to_bits();
    ((((bits + 0x1000) >> 13) - (112 << 10)) as u16).to_le_bytes()
}

fn icon_mask() -> Vec<[f32; 2]> {
    let corner = |k: i32| {
        let (s, c) = (k as f32 * std::f32::consts::TAU / 720.0).sin_cos();
        let r = (c.abs().powi(5) + s.abs().powi(5)).powf(-0.2);
        [c * r, s * r]
    };
    (0..720).map(corner).collect()
}

impl Card {
    fn new() -> Card {
        let adapter = block(wgpu::Instance::default().request_adapter(&Default::default()))
            .expect("a graphics chip (on Linux: Mesa's lavapipe)");
        let (device, queue) = block(adapter.request_device(&Default::default())).unwrap();
        let mut menu = Menu::new(&device, &queue, FORMAT);
        menu.outline(&icon_mask());
        for (id, name) in [(1, "icon"), (2, "letter")] {
            let file = std::fs::read(spec(&format!("menu/picture-{name}.png"))).unwrap();
            let (w, px) = png::decode(&file);
            menu.picture(id, w as u32, &px);
        }
        let maps = golden::maps(CELLS, 1);
        let maps = (0..4)
            .map(|k| map(&device, &queue, &maps[k], k < 3))
            .collect();
        Card {
            device,
            queue,
            menu,
            maps,
        }
    }

    fn draw(&mut self, scene: &Scene) -> Vec<u8> {
        let mut frame = Frame::default();
        frame.read(
            &scene.words,
            [SIZE as f32; 2],
            scene.bloom(),
            &Skin::default(),
        );
        self.show(&frame, scene)
    }

    fn show(&mut self, frame: &Frame, scene: &Scene) -> Vec<u8> {
        let size = wgpu::Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        };
        let to = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (SIZE * 4).next_multiple_of(256);
        let back = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * SIZE) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let dip = scene.dip();
        let water = Water {
            maps: [&self.maps[0], &self.maps[1], &self.maps[2], &self.maps[3]],
            made: 1,
            age: 0.0,
            cells: CELLS as f32,
            reach: REACH,
            surface: scene.surface(),
            dip: &dip,
            shoal: scene.four("shoal")[0],
        };
        let view = to.create_view(&Default::default());
        let px = [SIZE as u32; 2];
        let look = scene.uniforms();
        let drawn = self
            .menu
            .draw(&view, px, FORMAT, frame, &look, Some(&water));
        let mut copy = self.device.create_command_encoder(&Default::default());
        copy.copy_texture_to_buffer(
            to.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &back,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row as u32),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([drawn, copy.finish()]);
        back.slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let read = back.slice(..).get_mapped_range().unwrap();
        (0..SIZE)
            .flat_map(|y| read[y * row..][..SIZE * 4].to_vec())
            .collect()
    }
}

fn map(device: &wgpu::Device, queue: &wgpu::Queue, m: &Map, blended: bool) -> wgpu::Texture {
    let bytes = m.px.iter().flatten();
    let (format, data): (_, Vec<u8>) = if blended {
        (
            wgpu::TextureFormat::Rgba16Float,
            bytes.flat_map(|b| half(*b)).collect(),
        )
    } else {
        (FORMAT, bytes.copied().collect())
    };
    let size = wgpu::Extent3d {
        width: m.w as u32,
        height: m.h as u32,
        depth_or_array_layers: 1,
    };
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some((data.len() / m.h) as u32),
        rows_per_image: None,
    };
    queue.write_texture(t.as_image_copy(), &data, layout, size);
    t
}

/// How many pixels may differ by more than this in any channel, of all of them (SPEC.md).
const MAY_DIFFER: [(u8, f32); 4] = [(2, 0.03), (8, 0.005), (24, 0.001), (64, 0.0)];

/// How `got` differs from `want`, when it is by more than a picture may.
fn off(got: &[u8], want: &[u8]) -> Option<String> {
    let far: Vec<u8> = got
        .chunks(4)
        .zip(want.chunks(4))
        .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap())
        .collect();
    let past = |least: u8| far.iter().filter(|d| **d > least).count();
    let bad = |(least, share): &(u8, f32)| past(*least) as f32 > share * far.len() as f32;
    MAY_DIFFER.iter().any(bad).then(|| {
        let worst = far.iter().enumerate().max_by_key(|(_, d)| **d).unwrap();
        let counts = MAY_DIFFER.map(|(least, _)| past(least));
        format!(
            "{counts:?} pixels off by more than 2, 8, 24, 64; worst {} at {}, {}",
            worst.1,
            worst.0 % SIZE,
            worst.0 / SIZE
        )
    })
}

#[test]
fn a_menu_looks_as_swipely_drew_it() {
    let mut card = Card::new();
    let mut bad = Vec::new();
    for scene in scenes() {
        let got = card.draw(&scene);
        let file = spec(&format!("menu/{}.png", scene.name));
        if std::env::var("MENU_BLESS").is_ok() {
            std::fs::write(file, png::encode(SIZE, &got)).unwrap();
            continue;
        }
        let (_, want) = png::decode(&std::fs::read(file).unwrap());
        if let Some(how) = off(&got, &want) {
            bad.push(format!("{}: {how}", scene.name));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Each tile draws only the shapes it can meet: the picture is the one every tile makes with all of
/// them. (2026-12-28: an icon's background past the panel lost the panel's colour at a tile's edge.)
#[test]
fn a_tile_leaves_out_only_what_it_cannot_show() {
    let mut card = Card::new();
    for scene in scenes() {
        let mut frame = Frame::default();
        frame.read(
            &scene.words,
            [SIZE as f32; 2],
            scene.bloom(),
            &Skin::default(),
        );
        if frame.tiles.is_empty() {
            continue;
        }
        let few = card.show(&frame, &scene);
        let all = frame.passes[..frame.pass_n]
            .iter()
            .map(|p| p.count)
            .max()
            .unwrap();
        for t in &mut frame.tiles {
            let near = u64::MAX >> (64 - all);
            t.near = [near as u32, (near >> 32) as u32];
        }
        let whole = card.show(&frame, &scene);
        let most = few.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most <= Some(2), "{}: {most:?} of 255 off", scene.name);
    }
}

/// A list cut short, or with words of an engine to come, draws what came whole before it.
#[test]
fn a_broken_list_draws_what_came_before() {
    let scene = scenes().into_iter().find(|s| s.name == "menu").unwrap();
    let mut frame = Frame::default();
    for n in 0..scene.words.len() {
        frame.read(&scene.words[..n], [SIZE as f32; 2], true, &Skin::default());
    }
    frame.read(
        &[op::SHAPE as u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 999],
        [SIZE as f32; 2],
        false,
        &Skin::default(),
    );
    assert!(frame.steps.len() <= 1);
}

fn words(op: i32, colour: Option<u32>, numbers: &[f32]) -> Vec<u32> {
    let mut w = vec![op as u32];
    w.extend(colour);
    w.extend(numbers.iter().map(|v| v.to_bits()));
    w
}

const FINGER: [f32; 2] = [150.0, 190.0];

/// A strip down the middle that swells at the finger, under a pass's numbers.
fn strip() -> Vec<u32> {
    let mut list = words(op::MELT, None, &[12.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    let swell = [1.0, FINGER[0], FINGER[1], 1.8, 90.0, 24.0];
    let mut n = vec![120.0, 60.0, 120.0, 300.0, 20.0];
    n.extend(swell);
    n.extend([50.0, 0.0]);
    list.extend(words(op::STRIP, Some(0xFF40_80C0), &n));
    list.extend(words(op::GOO, None, &[0.0, 0.0]));
    list
}

/// The same as Swipely made it: round cones between many points of it, each grown by itself.
fn strip_of_cones() -> Vec<u32> {
    let at = |k: usize| {
        let y = 60.0 + 240.0 * k as f32 / 60.0;
        let t = ((y - FINGER[1]).abs() / 90.0).min(1.0);
        let grow = 0.8 * (1.0 + (std::f32::consts::PI * t).cos()) / 2.0;
        [120.0 + 50.0 * grow, y, 20.0 + 24.0 * grow]
    };
    let mut head = [0.0; 19];
    head[0] = 12.0;
    let mut list = words(op::PASS, None, &head);
    list.push(60);
    for k in 0..60 {
        let ([ax, ay, ar], [bx, by, br]) = (at(k), at(k + 1));
        let mut s = [0.0f32; 20];
        s[..6].copy_from_slice(&[ax, ay, ar, br, bx, by]);
        (s[8], s[9], s[11]) = (7.0, 4.0 + ar.max(br) + (bx - ax).abs(), 1.0);
        s[12..16].copy_from_slice(&[64.0 / 255.0, 128.0 / 255.0, 192.0 / 255.0, 1.0]);
        list.extend(s.map(f32::to_bits));
    }
    list.extend(words(op::GOO, None, &[0.0, 0.0]));
    list
}

/// Swipely made a panel's swelling strip out of up to 20 cones, and ran out of shapes.
#[test]
fn a_strip_swells_as_a_chain_of_cones_did() {
    let mut card = Card::new();
    let mut scene = scenes().remove(0);
    scene.words = strip();
    let one = card.draw(&scene);
    scene.words = strip_of_cones();
    let chain = card.draw(&scene);
    let at = |px: &[u8], x: usize, y: usize| px[(y * SIZE + x) * 4 + 3];
    assert_eq!(at(&one, 160, 190), 255, "moved out at the finger");
    assert_eq!(at(&one, 104, 190), 0, "and off where it was");
    let far = one.iter().zip(&chain).filter(|(a, b)| a.abs_diff(**b) > 40);
    let far = far.count();
    assert!(far < 60, "{far} bytes differ");
}

/// Its tiles are only those it shows in, and miss none.
#[test]
fn a_strips_tiles_hold_all_of_it() {
    let mut card = Card::new();
    let mut scene = scenes().remove(0);
    scene.words = strip();
    let mut frame = Frame::default();
    frame.read(&scene.words, [SIZE as f32; 2], false, &Skin::default());
    let some = card.show(&frame, &scene);
    let mut whole = frame.tiles[0];
    whole.rect = [0.0, 0.0, SIZE as f32, SIZE as f32];
    frame.tiles = vec![whole];
    let n = frame.steps.len();
    if let engine::menu::list::Step::Goo { from, to, .. } = &mut frame.steps[n - 1] {
        (*from, *to) = (0, 1);
    }
    let most = some
        .iter()
        .zip(card.show(&frame, &scene))
        .map(|(a, b)| a.abs_diff(b))
        .max();
    assert!(most <= Some(2), "{most:?} of 255 off");
}
