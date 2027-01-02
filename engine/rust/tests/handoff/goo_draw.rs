//! The liquid drawn in an app's shape by the engine ([`engine::link::goo`]): one call in the app's
//! shader must give just what an app got that worked out the shape's distances and the look's many
//! numbers itself, follow the settings and the text, and leave the outside clear.

use super::app as app_device;
use engine::gpu::handoff::On;
use engine::host::hsv;
use engine::link::goo::{self, Frame, Goo};
use engine::link::liquid::Liquid;
use engine::link::tools::{self, Look, Values};

const APP: &str = "oryx-win";
/// The shape's box, px, its corners round all the way.
const SIZE: (f32, f32) = (160.0, 40.0);
const HALF: f32 = 20.0;
/// The picture, and where the box's top left lies in it.
const PICTURE: (u32, u32) = (192, 64);
const AT: (f32, f32) = (16.0, 12.0);

/// The shape's outline from its box's top left: round ends, finely cut.
fn outline() -> Vec<(f32, f32)> {
    let n = 256;
    (0..n)
        .map(|k| {
            let (s, c) = (((k as f32 + 0.5) / n as f32) * std::f32::consts::TAU).sin_cos();
            let middle = if c > 0.0 { SIZE.0 - HALF } else { HALF };
            (middle + HALF * c, HALF + HALF * s)
        })
        .collect()
}

fn liquid(device: &wgpu::Device, vals: &Values, text: bool) -> Liquid {
    let mut l = Liquid::default();
    l.set(vals);
    l.on(Some(On::of(device)));
    let from_middle: Vec<_> = outline()
        .iter()
        .map(|&(x, y)| (x - SIZE.0 / 2.0, y - SIZE.1 / 2.0))
        .collect();
    l.set_shape(SIZE, &from_middle);
    let (w, h) = (SIZE.0 as u32, SIZE.1 as u32);
    let lies = |k: u32| text && (60..100).contains(&(k % w)) && (12..28).contains(&(k / w));
    let cover: Vec<u8> = (0..w * h).map(|k| 255 * u8::from(lies(k))).collect();
    l.set_text(w, h, &cover, 1.0, &[]);
    l.pour((40.0, 0.0), [0.1, 0.5, 0.9]);
    for k in 0..40 {
        if k == 5 {
            l.moved((40.0, 0.0));
        }
        l.advance(Some(1.0 / 60.0));
        assert_eq!(l.shot().error, None);
    }
    l
}

/// An app's shader: a pass over the whole picture, each pixel `body` for p from the box's top left.
fn app(body: &str) -> String {
    format!(
        "// @look
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {{
            return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
        }}
        @fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {{
            let p = pos.xy - vec2f({:.1}, {:.1});
            {body}
        }}",
        AT.0, AT.1
    )
}

/// Draws `code` with its groups' layouts and what `bind` sets, and reads it back: RGBA floats.
fn draw(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    code: String,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    mut encoder: wgpu::CommandEncoder,
    bind: impl Fn(&mut wgpu::RenderPass),
) -> Vec<[f32; 4]> {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba32Float;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let to = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: PICTURE.0,
            height: PICTURE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = to.create_view(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: Default::default(),
        })],
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    bind(&mut pass);
    pass.draw(0..3, 0..1);
    drop(pass);
    let row = 16 * PICTURE.0;
    assert_eq!(row % 256, 0, "a picture as wide as a copy takes");
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * PICTURE.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        to.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        to.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    let floats: Vec<f32> = bytes
        .chunks(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    floats.as_chunks::<4>().0.to_vec()
}

/// What `body` gives with the liquid `l` bound by the engine.
fn whole(on: (&wgpu::Device, &wgpu::Queue), look: &Look, l: &Liquid, body: &str) -> Vec<[f32; 4]> {
    let mut goo = Goo::new(on.0, on.1, look).expect("a goo");
    let mut encoder = on.0.create_command_encoder(&Default::default());
    let shape = outline();
    let frame = Frame {
        size: SIZE,
        half: HALF,
        outline: &shape,
    };
    goo.show(on.1, &mut encoder, l.shot(), &frame)
        .expect("shown");
    let [maps, rest] = goo.layouts();
    let layouts = [None, Some(maps), Some(rest)];
    assert_eq!(goo::GROUPS, [1, 2]);
    let code = look.splice_liquid(&app(body));
    draw(on, code, &layouts, encoder, |pass| goo.bind(pass))
}

/// How far inside the shape each pixel's middle truly is.
fn truly() -> Vec<f32> {
    let (w, h) = PICTURE;
    (0..w * h)
        .map(|k| {
            let x = (k % w) as f32 + 0.5 - AT.0;
            let y = (k / w) as f32 + 0.5 - AT.1;
            HALF - (x - x.clamp(HALF, SIZE.0 - HALF)).hypot(y - HALF)
        })
        .collect()
}

#[test]
fn the_edge_is_where_the_outline_is() {
    let (device, queue, _turn) = app_device();
    let look = tools::look();
    let l = liquid(&device, &Values::of(APP), false);
    let body = "return vec4f(edgeAt(p), depthAt(p, 0.0), depthAt(p, 4.0), stirAt(p));";
    let drawn = whole((&device, &queue), &look, &l, body);
    for (k, (px, d)) in drawn.iter().zip(truly()).enumerate() {
        assert!((px[0] - d).abs() < 0.05, "pixel {k}: {} for {d}", px[0]);
        assert_eq!(px[1], px[0].max(0.0));
        assert!(px[2] <= px[1] && px[1] - px[2] < 4.0, "{px:?}");
        assert!(px[3] >= 0.0);
    }
    // Rounded along the ridge, true by the straight edge.
    let at = |x: f32, y: f32| drawn[((AT.1 + y) as u32 * PICTURE.0 + (AT.0 + x) as u32) as usize];
    let ridge = at(80.0, HALF);
    assert!(ridge[1] - ridge[2] > 0.5, "{ridge:?}");
    let near = at(80.0, 8.0);
    assert!(near[1] - near[2] < 0.05, "{near:?}");
    assert!(
        drawn.iter().any(|px| px[3] > 0.05),
        "stirred where it flows"
    );
}

/// The shader an app had before: the shape's distances and the look's 17 numbers its own.
fn by_hand(on: (&wgpu::Device, &wgpu::Queue), look: &Look, l: &Liquid) -> Vec<[f32; 4]> {
    let (device, queue) = on;
    let [sa, ia, pa, melt, r, g, b, dye, e, ..] = l.shot().liquid[..] else {
        panic!("the liquid's numbers");
    };
    let (w, h) = SIZE;
    let code = app(&format!(
        "let da = fieldAt(p);
        let ce = clamp(p, vec2f({HALF:?}), vec2f({:?}, {:?}));
        let o = look(p, vec4f(0.0), da, vec4f({r:?}, {g:?}, {b:?}, {dye:?}), {pa:?}, 1.0, {ia:?}, {sa:?},
            vec4f({e:?}, {e:?}, {e:?}, 1.0), ce, {HALF:?}, {HALF:?}, 1.0, cover(da, 0.0), {melt:?}, U.flowK.xy, false);
        if (o.a <= 0.0) {{ return vec4f(0.0); }}
        let a = clamp(o.a, 0.0, 1.0);
        return vec4f(clamp(o.rgb / o.a, vec3f(0.0), vec3f(1.0)) * a, a);",
        w - HALF,
        h - HALF
    ));
    let host = format!(
        "fn mapsOn() -> bool {{ return true; }}
        fn shoalAt(p: vec2f) -> f32 {{ return 0.0; }}
        fn fieldAt(p: vec2f) -> f32 {{ return distance(p, clamp(p, vec2f({HALF:?}), vec2f({:?}, {:?}))) - {HALF:?}; }}
        fn accentTaps(p: vec2f, e: f32, r: f32) -> vec4f {{
            return vec4f(fieldAt(p + vec2f(e, 0.0)), fieldAt(p - vec2f(e, 0.0)), fieldAt(p + vec2f(0.0, e)), fieldAt(p - vec2f(0.0, e)));
        }}\n",
        w - HALF,
        h - HALF
    );
    let mut bound = engine::link::maps::Bound::new(device, queue, look);
    let encoder = device.create_command_encoder(&Default::default());
    bound
        .show(queue, &encoder, l.shot().maps.as_ref().unwrap())
        .unwrap();
    let bytes: Vec<u8> = l.shot().look.iter().flat_map(|f| f.to_le_bytes()).collect();
    let block = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&block, 0, &bytes);
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: block.as_entire_binding(),
        }],
    });
    let code = look.splice(&(host + &code));
    let layouts = [Some(&layout), Some(bound.layout())];
    draw(on, code, &layouts, encoder, |pass| {
        pass.set_bind_group(0, &group, &[]);
        pass.set_bind_group(1, bound.group(), &[]);
    })
}

#[test]
fn one_call_draws_what_the_app_drew_by_hand() {
    let (device, queue, _turn) = app_device();
    let on = (&device, &queue);
    let look = tools::look();
    let mut vals = Values::of(APP);
    vals.set("glow", 1.0);
    let l = liquid(&device, &vals, false);
    let one = whole(on, &look, &l, "return liquidAt(p);");
    let by_hand = by_hand(on, &look, &l);
    let off =
        |(a, b): (&[f32; 4], &[f32; 4])| (0..4).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max);
    let worst = one.iter().zip(&by_hand).map(off).fold(0.0, f32::max);
    assert!(worst < 3.0 / 255.0, "as much as {worst} apart");
    let bloom = vals.get("bloom").unwrap_or(0.0) > 0.0;
    for (px, d) in one.iter().zip(truly()) {
        assert!(
            d < 2.0 || px[3] > 0.05,
            "the liquid covers its shape: {px:?}"
        );
        assert!(d > -2.0 || bloom || px[3] == 0.0, "clear outside: {px:?}");
    }
}

#[test]
fn the_liquids_colour_and_the_texts_shallows_follow_the_settings() {
    let (device, queue, _turn) = app_device();
    let on = (&device, &queue);
    let look = tools::look();
    let mut vals = Values::of(APP);
    vals.set("liquid_hue", 120.0);
    let l = liquid(&device, &vals, true);
    let own = &l.shot().liquid[4..7];
    let bright = vals.get("liquid_brightness").unwrap();
    let green = hsv(1.0 / 3.0, vals.get("liquid_saturation").unwrap()).map(|c| c * bright);
    for (a, b) in own.iter().zip(green) {
        assert!((a - b).abs() < 1e-5, "{own:?} for {green:?}");
    }
    let drawn = whole(on, &look, &l, "return vec4f(liquidAt(p).rgb, shoalAt(p));");
    let at = |x: f32| drawn[((AT.1 + HALF) as u32 * PICTURE.0 + (AT.0 + x) as u32) as usize];
    assert!(at(80.0)[3] > 0.9, "shallow over the text: {:?}", at(80.0));
    assert!(at(20.0)[3] < 0.05, "and not beside it: {:?}", at(20.0));
}

#[test]
fn which() {
    let (device, queue, _turn) = app_device();
    let on = (&device, &queue);
    let look = tools::look();
    let l = liquid(&device, &Values::of(APP), false);
    let try_it = |name: &str, body: &str, swaps: &[(&str, &str)]| {
        let start = std::time::Instant::now();
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut goo = Goo::new(on.0, on.1, &look).expect("a goo");
            let mut encoder = on.0.create_command_encoder(&Default::default());
            let shape = outline();
            let frame = Frame {
                size: SIZE,
                half: HALF,
                outline: &shape,
            };
            goo.show(on.1, &mut encoder, l.shot(), &frame)
                .expect("shown");
            let [maps, rest] = goo.layouts();
            let mut code = look.splice_liquid(&app(body));
            for (a, b) in swaps {
                assert!(code.contains(a), "WHICH no {a}");
                code = code.replace(a, b);
            }
            draw(on, code, &[None, Some(maps), Some(rest)], encoder, |pass| {
                goo.bind(pass)
            });
        }));
        println!(
            "WHICH {name}: {} in {:.1} s",
            match &ran {
                Ok(_) => "ok".into(),
                Err(e) => format!("FAILS {:?}", e.downcast_ref::<String>()),
            },
            start.elapsed().as_secs_f32()
        );
    };
    let edge = ("fn edgeAt(p: vec2f) -> f32 {", "fn edgeAt(p: vec2f) -> f32 {\n if (true) { let c = clamp(p, vec2f(20.0), max(SHAPE.xy - 20.0, vec2f(20.0))); return 20.0 - distance(p, c); }\n return 0.0;\n}\nfn edgeOld(p: vec2f) -> f32 {");
    let whole = "return liquidAt(p);";
    try_it(
        "edge+stir",
        "return vec4f(edgeAt(p), stirAt(p), 0.0, 0.0);",
        &[],
    );
    try_it(
        "edge+depth4",
        "return vec4f(edgeAt(p), depthAt(p, 4.0), 0.0, 0.0);",
        &[],
    );
    try_it(
        "depth4+stir",
        "return vec4f(depthAt(p, 4.0), stirAt(p), 0.0, 0.0);",
        &[],
    );
    try_it(
        "depth0+depth4",
        "return vec4f(depthAt(p, 0.0), depthAt(p, 4.0), 0.0, 0.0);",
        &[],
    );
    try_it(
        "edge+shoal",
        "return vec4f(edgeAt(p), shoalAt(p), 0.0, 0.0);",
        &[],
    );
    try_it(
        "stir+shoal",
        "return vec4f(stirAt(p), shoalAt(p), 0.0, 0.0);",
        &[],
    );
    try_it("edge+glint", "return vec4f(edgeAt(p)) + glintAt(p);", &[]);
    try_it("edge+height", "return vec4f(edgeAt(p)) + hgtAt(p);", &[]);
    try_it("shoal+height", "return vec4f(shoalAt(p)) + hgtAt(p);", &[]);
    try_it("liquid, edge by sums", whole, &[edge]);
    try_it(
        "liquid, edge by sums, no shoal",
        whole,
        &[
            edge,
            (
                "    return mix(a, b, t.y);\n}\n\n// How stirred",
                "    return 0.0;\n}\n\n// How stirred",
            ),
        ],
    );
    try_it(
        "liquid, edge by sums, no maps",
        whole,
        &[edge, ("return LIQUID.on.x > 0.5;", "return false;")],
    );
    try_it(
        "liquid, no maps",
        whole,
        &[("return LIQUID.on.x > 0.5;", "return false;")],
    );
    try_it("liquid, edge sampled", whole, &[
        ("@group(2) @binding(3) var edgeMap: texture_2d<f32>;", "@group(2) @binding(3) var edgeMap: texture_2d<f32>;\nfn edgeTexel(i: vec2i) -> f32 { return textureLoad(edgeMap, i, 0).r; }"),
        ("textureLoad(edgeMap, i, 0).r, textureLoad(edgeMap, vec2i(j.x, i.y), 0).r", "edgeTexel(i), edgeTexel(vec2i(j.x, i.y))"),
        ("textureLoad(edgeMap, vec2i(i.x, j.y), 0).r, textureLoad(edgeMap, j, 0).r", "edgeTexel(vec2i(i.x, j.y)), edgeTexel(j)"),
    ]);
    try_it(
        "liquid, skin as numbers",
        whole,
        &[(
            "LIQUID.water, LIQUID.skin.z, 1.0, LIQUID.skin.y, LIQUID.skin.x, LIQUID.glow,",
            "vec4f(0.1, 0.5, 0.9, 0.5), 1.0, 1.0, 4.0, 0.5, vec4f(1.0),",
        )],
    );
    try_it(
        "liquid, middle as numbers",
        whole,
        &[(
            "let wide = SHAPE.z;\n    let mid = 0.5 * SHAPE.xy;",
            "let wide = 20.0;\n    let mid = vec2f(80.0, 20.0);",
        )],
    );
    try_it(
        "liquid, no glow",
        whole,
        &[("LIQUID.skin.x, LIQUID.glow", "0.0, vec4f(0.0)")],
    );
    let start = std::time::Instant::now();
    let hand = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| by_hand(on, &look, &l)));
    println!(
        "WHICH by hand: {} in {:.1} s",
        if hand.is_ok() { "ok" } else { "FAILS" },
        start.elapsed().as_secs_f32()
    );
    panic!("WHICH end");
}
