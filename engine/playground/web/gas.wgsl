// The gas scene's picture: the gas's grid read smoothly between its cells and lit as Vinyl's corona
// lights it with the simulation alone (the gas itself is the light), what it scatters of the lamp
// behind the record (the engine's own light, `Gases::light`), and the record over it.
struct Show {
    // the record's centre and diameter (CSS px), how bright the gas glows
    disc: vec4<f32>,
    // the stage in CSS px, device px a CSS px, how far the record has turned (radians)
    stage: vec4<f32>,
    // the gas's light where it isn't coloured (linear), live 0..1
    tint: vec4<f32>,
};
@group(0) @binding(0) var<uniform> show: Show;
@group(0) @binding(1) var gas: texture_2d<f32>;
@group(0) @binding(2) var gas_tint: texture_2d<f32>;
@group(0) @binding(3) var gas_light: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

// Grid `t` at `uv` through a cubic B-spline over the sixteen cells round it, so a coarse grid
// shows no creases. `tinted`: each cell's colour counts by how coloured it is (its alpha).
fn spline(t: texture_2d<f32>, uv: vec2<f32>, tinted: bool) -> vec4<f32> {
    let n = vec2<i32>(textureDimensions(t));
    let c = uv * vec2<f32>(n) - 0.5;
    let i = vec2<i32>(floor(c));
    let f = c - floor(c);
    let f2 = f * f;
    let f3 = f2 * f;
    var w = array<vec2<f32>, 4>(
        (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0,
        (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0,
        (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0,
        f3 / 6.0,
    );
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            var cell = textureLoad(t, clamp(i + vec2<i32>(x - 1, y - 1), vec2<i32>(0), n - 1), 0);
            if (tinted) {
                cell = vec4<f32>(cell.rgb * cell.a, cell.a);
            }
            sum += cell * w[x].x * w[y].y;
        }
    }
    if (tinted) {
        return vec4<f32>(sum.rgb / max(sum.a, 1e-6), clamp(sum.a, 0.0, 1.0));
    }
    return sum;
}

fn encoded(c: vec3<f32>) -> vec3<f32> {
    let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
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
    let made = 1.0 - exp(-max(spline(gas, uv, false).x, 0.0));
    let light = (1.5 * made * made + 0.3 * made) * mix(0.5, 1.0, show.tint.w);
    var tint = show.tint.rgb;
    if (textureDimensions(gas_tint).x > 1u) {
        let own = spline(gas_tint, uv, true);
        let full = own.rgb / max(max(own.r, max(own.g, own.b)), 0.05);
        tint = mix(tint, full, own.a);
    }
    let hot = smoothstep(0.5, 1.4, light) * 0.92;
    var glow = mix(tint, vec3<f32>(1.0), hot) * clamp(light * show.disc.w, 0.0, 1.0);
    if (textureDimensions(gas_light).x > 1u) {
        glow += spline(gas_light, uv, false).rgb;
    }
    let over = 1.0 - smoothstep(1.0 - px, 1.0 + px, r);
    let shown = encoded(mix(glow, record(q, r), over));
    // Dithered by under one 8-bit step, so a dim glow fades without bands.
    let grain = fract(52.9829189 * fract(dot(pos.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let lift = smoothstep(0.0, 2.0 / 255.0, max(shown.r, max(shown.g, shown.b)));
    return vec4<f32>(shown + grain * lift / 255.0, 1.0);
}
