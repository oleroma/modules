// The gas scene's picture: the gas's light and its glare, as the engine makes and reads them
// (`Gases::light`, `Gases::bloom`, `gas::WGSL`), and the record between the two.
struct Show {
    // the record's centre and diameter (CSS px)
    disc: vec4<f32>,
    // the stage in CSS px, device px a CSS px, how far the record has turned (radians)
    stage: vec4<f32>,
};
@group(0) @binding(0) var<uniform> show: Show;
@group(0) @binding(1) var light: texture_2d<f32>;
@group(0) @binding(2) var bloom: texture_2d<f32>;
@group(0) @binding(3) var smooth_read: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

// The record at `q` (its radii from its middle): grooves with a sheen that stays put while it
// turns, a label, the hole.
fn record(q: vec2<f32>, r: f32) -> vec3<f32> {
    if (r < 0.022) {
        return vec3<f32>(0.0);
    }
    let a = atan2(q.y, q.x);
    if (r < 0.34) {
        return label_colour(a - show.stage.w) * 0.55;
    }
    let sheen = pow(abs(cos(a - 0.75)), 24.0) * 0.05;
    return vec3<f32>(0.006 + sheen * (0.7 + 0.3 * sin(r * 520.0)));
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy / show.stage.z;
    let radius = max(show.disc.z * 0.5, 1.0);
    let q = (p - show.disc.xy) / radius;
    let r = length(q);
    let px = 1.0 / (show.stage.z * radius);
    let uv = p / show.stage.xy;
    let over = 1.0 - smoothstep(1.0 - px, 1.0 + px, r);
    // (One black cell stands in for a light that is off.)
    var shown = vec3<f32>(0.0);
    if (over < 1.0 && textureDimensions(light).x > 1u) {
        shown = gas_light(light, smooth_read, uv);
    }
    shown = mix(shown, record(q, r), over);
    if (textureDimensions(bloom).x > 1u) {
        shown += gas_light(bloom, smooth_read, uv);
    }
    return vec4<f32>(gas_screen(shown, pos.xy), 1.0);
}
