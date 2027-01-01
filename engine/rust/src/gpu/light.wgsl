// The light behind a gas's solid (`gpu/light.rs`): beams that leave its rim and run through the gas.
// Straight light (`cs_beams`) is followed ray by ray, thinned by what gas it met. What the gas
// scatters of it (`cs_fill`) is passed on through the gas by holographic radiance cascades (Freeman,
// Sannikov, Margel 2025, arXiv 2505.02041), on a grid of its own, much coarser than the gas's: in each
// of four quarter turns rays are doubled in length level by level (`cs_trace`, `cs_extend`), and the
// light that comes down them merged from the longest to the cell (`cs_top`, `cs_merge`, `cs_gather`).
// Scattered light scatters again, a time a frame, from what the last frame left (`t_glow`).
struct Lamp {
    // the gas's grid in design units
    rect: vec4<f32>,
    // the solid's centre and radius, the furthest a beam is followed (design units)
    body: vec4<f32>,
    // the lamp's light (linear), how much of the light the gas stops goes on inside it
    light: vec4<f32>,
    // the gas's own colour (linear), how much a design unit of gas as thick as 1 takes off
    gas: vec4<f32>,
    // the coarse grid's cells across and down, a cell's sizes (design units)
    grid: vec4<f32>,
    // how thick the dust in the air is, everywhere; one over how far from the rim the light is half; how
    // much finer bumps ride on the big ones; which bumps they are
    air: vec4<f32>,
    // the rim light's edge: how far it bulges and dents, a share of Falloff, one over a bulge's size, how often they changed;
    // how deep the gas looks (design units)
    edge: vec4<f32>,
};
// A level of the cascades: which quarter turn, its number (rays 2^n cells long), the grid's cells along
// and across that way, a cell's size.
struct Level { turn: u32, n: u32, along: i32, across: i32, cell: f32, a: f32, b: f32, c: f32 };

@group(0) @binding(0) var<uniform> u: Lamp;
@group(0) @binding(1) var<uniform> l: Level;
@group(0) @binding(2) var s: sampler;
@group(0) @binding(3) var t_gas: texture_2d<f32>;
@group(0) @binding(4) var t_tint: texture_2d<f32>;
@group(0) @binding(5) var t_medium: texture_2d<f32>;
@group(0) @binding(6) var t_glow: texture_2d<f32>;
@group(0) @binding(7) var<storage, read> rim: array<vec2<f32>>;
@group(0) @binding(8) var<storage, read> beams: array<f32>;
@group(0) @binding(9) var<storage, read_write> o_beams: array<f32>;
@group(0) @binding(10) var<storage, read> near: array<vec2<u32>>;
@group(0) @binding(11) var<storage, read> next: array<vec2<u32>>;
@group(0) @binding(12) var<storage, read> far: array<vec2<u32>>;
@group(0) @binding(13) var<storage, read_write> o_rays: array<vec2<u32>>;
@group(0) @binding(14) var<storage, read_write> o_sum: array<vec4<f32>>;
@group(0) @binding(15) var<storage, read> sum: array<vec4<f32>>;
@group(0) @binding(16) var o_picture: texture_storage_2d<rgba16float, write>;

const TURN: f32 = 6.2831853;
// (`RAYS` round the lamp and `PLACES` along each: gpu/light.rs writes them in.)

// How thick what light meets at `p` is (design units), gas and dust; behind the solid there is none.
fn gas_at(p: vec2<f32>) -> f32 {
    let uv = (p - u.rect.xy) / u.rect.zw;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || distance(p, u.body.xy) < u.body.z) {
        return 0.0;
    }
    return max(textureSampleLevel(t_gas, s, uv, 0.0).x, 0.0) + u.air.x;
}

// The gas's colour at `uv`: its own, and as far as it carries one, that one.
fn colour_at(uv: vec2<f32>) -> vec3<f32> {
    let had = textureSampleLevel(t_tint, s, uv, 0.0);
    let full = had.rgb / max(max(had.r, max(had.g, had.b)), 0.05);
    return mix(u.gas.rgb, full, clamp(had.a, 0.0, 1.0));
}

// How much of the light is left `far` times as far as where half of it is: a glow that has an edge, but
// a soft one.
fn left(far: f32) -> f32 {
    return exp2(-far * sqrt(far));
}

// Three chance numbers -1 to 1 for a corner of the bumps' lattice (PCG3D: Jarzynski, Olano 2020).
fn chance(at: vec3<i32>) -> vec3<f32> {
    var v = vec3<u32>(at) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) / 8388608.0 - 1.0;
}
// Smooth chance in the plane and in time (gradient noise), about -1 to 1; it comes again after `again`.
fn smooth_chance(p: vec3<f32>, again: i32, salt: i32) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var k = 0; k < 8; k++) {
        let corner = vec3<i32>(k & 1, (k >> 1u) & 1, k >> 2u);
        let c = vec3<f32>(corner);
        let at = i + corner;
        let slope = chance(vec3<i32>(at.x, at.y, at.z % again + salt));
        let share = mix(1.0 - w, w, c);
        sum += share.x * share.y * share.z * dot(slope, f - c);
    }
    return 1.6 * sum;
}
// How many times as far as Falloff the rim light goes toward `way`, `out` from the solid's middle: bumps
// in the plane, drawn out a little, so that the edge is a wavering line and not rays.
fn bulge(way: vec2<f32>, out: f32) -> f32 {
    if (u.edge.x <= 0.0) {
        return 1.0;
    }
    let q = way * (u.body.z + 0.5 * (out - u.body.z)) * u.edge.y;
    let salt = i32(u.air.w) * 4096;
    var n = smooth_chance(vec3<f32>(q, u.edge.z), AGAIN, salt);
    if (u.air.z > 0.0) {
        n += u.air.z * 0.5 * smooth_chance(vec3<f32>(2.1 * q + 7.3, 2.0 * u.edge.z), 2 * AGAIN, salt + 1024);
        n += u.air.z * 0.25 * smooth_chance(vec3<f32>(4.3 * q + 3.1, 4.0 * u.edge.z), 4 * AGAIN, salt + 2048);
    }
    return 1.0 + u.edge.x * tanh(1.5 * n);
}

// Each beam from the rim out: its light at every place along it, spread the wider the further, faded
// with Falloff, and thinned by the gas on the way.
@compute @workgroup_size(32)
fn cs_beams(@builtin(global_invocation_id) id: vec3<u32>) {
    let ray = i32(id.x);
    if (ray >= RAYS) {
        return;
    }
    let turn = (f32(ray) / f32(RAYS) - 0.5) * TURN;
    let way = vec2<f32>(cos(turn), sin(turn));
    let step = (u.body.w - u.body.z) / f32(PLACES - 1);
    let given = rim[ray];
    var met = 0.0;
    for (var k = 0; k < PLACES; k++) {
        let r = u.body.z + f32(k) * step;
        let far = (r - u.body.z) * u.air.y;
        let light = given.x * left(far) + given.y * left(far / bulge(way, r));
        o_beams[ray * PLACES + k] = light * u.body.z / max(r, 1e-3) * exp(-met * u.gas.w);
        met += gas_at(u.body.xy + way * (r + 0.5 * step)) * step;
    }
}

// The straight light at `p` (design units).
fn beam_at(p: vec2<f32>) -> f32 {
    let q = p - u.body.xy;
    let r = length(q);
    if (r < u.body.z) {
        return 0.0;
    }
    let along = clamp((r - u.body.z) / (u.body.w - u.body.z) * f32(PLACES - 1), 0.0, f32(PLACES) - 1.001);
    let round = (atan2(q.y, q.x) / TURN + 0.5) * f32(RAYS);
    let i = i32(floor(round));
    let k = i32(along);
    let a = ((i % RAYS) + RAYS) % RAYS * PLACES + k;
    let b = (((i + 1) % RAYS) + RAYS) % RAYS * PLACES + k;
    let f = fract(along);
    return mix(mix(beams[a], beams[a + 1], f), mix(beams[b], beams[b + 1], f), fract(round));
}

// What fills the coarse grid: how much light a cell takes a design unit, and the share of the light it
// meets, straight and scattered, that it sends on, evenly round, in the gas's colour.
@compute @workgroup_size(8, 8)
fn cs_fill(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(vec2<f32>(id.xy) >= u.grid.xy)) {
        return;
    }
    var gas = 0.0;
    var lit = 0.0;
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let at = vec2<f32>(id.xy) + (vec2<f32>(f32(i), f32(j)) + 0.5) / 4.0;
            let p = u.rect.xy + at * u.grid.zw;
            let g = gas_at(p) / 16.0;
            gas += g;
            lit += g * beam_at(p);
        }
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / u.grid.xy;
    let met = lit * u.light.rgb + gas * max(textureLoad(t_glow, vec2<i32>(id.xy), 0).rgb, vec3<f32>(0.0));
    let sent = met * u.gas.w * u.light.w / TURN * colour_at(uv);
    textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(sent, gas * u.gas.w));
}

// Four half floats a ray: the light that comes down it, and the share of light that gets through.
fn packed(c: vec4<f32>) -> vec2<u32> {
    let d = min(c, vec4<f32>(6e4));
    return vec2<u32>(pack2x16float(d.xy), pack2x16float(d.zw));
}
fn unpacked(c: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(c.x), unpack2x16float(c.y));
}
fn probes(n: u32) -> i32 {
    return (l.along + (1 << n) - 1) >> n;
}
// How wide cone `i` of level `n` is, radians.
fn cone(n: u32, i: i32) -> f32 {
    let wide = f32(1 << n);
    return atan((2.0 * f32(i) + 2.0 - wide) / wide) - atan((2.0 * f32(i) - wide) / wide);
}
// Where `q`, along and across the quarter turn, is on the grid.
fn place(q: vec2<f32>) -> vec2<f32> {
    switch (l.turn) {
        case 0u: { return q; }
        case 1u: { return vec2<f32>(f32(l.along) - q.x, q.y); }
        case 2u: { return q.yx; }
        default: { return vec2<f32>(q.y, f32(l.along) - q.x); }
    }
}

// The shortest rays, straight through the medium.
@compute @workgroup_size(8, 8)
fn cs_trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = 1 << l.n;
    let row = probes(l.n) * (n + 1);
    let c = vec2<i32>(id.xy);
    if (c.x >= row || c.y >= l.across) {
        return;
    }
    let k = c.x % (n + 1);
    let p = vec2<f32>(f32((c.x / (n + 1)) * n), f32(c.y)) + 0.5;
    let v = vec2<f32>(f32(n), f32(2 * k - n));
    let steps = max(2, n);
    let long = length(v) / f32(steps) * l.cell;
    let size = vec2<f32>(textureDimensions(t_medium));
    var light = vec3<f32>(0.0);
    var through = 1.0;
    for (var i = 0; i < steps; i++) {
        let q = place(p + v * (f32(i) + 0.5) / f32(steps));
        if (any(q < vec2<f32>(0.0)) || any(q > size)) {
            break;
        }
        let m = textureSampleLevel(t_medium, s, q / size, 0.0);
        let t = exp(-m.a * long);
        light += through * m.rgb * select(long, (1.0 - t) / max(m.a, 1e-6), m.a > 1e-4);
        through *= t;
    }
    o_rays[c.y * row + c.x] = packed(vec4<f32>(light, through));
}

fn ray(x: i32, y: i32, k: i32) -> vec4<f32> {
    let p = probes(l.n);
    if (x >= p || y < 0 || y >= l.across) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return unpacked(near[(y * p + x) * ((1 << l.n) + 1) + k]);
}
fn joined(p: vec4<f32>, q: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(p.rgb + p.a * q.rgb, p.a * q.a);
}

// Rays twice as long, and twice as many: two short ones end to end, those between two of them the
// mean of both ways.
@compute @workgroup_size(8, 8)
fn cs_extend(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = 1 << l.n;
    let long = 2 * n + 1;
    let row = probes(l.n + 1u) * long;
    let c = vec2<i32>(id.xy);
    if (c.x >= row || c.y >= l.across) {
        return;
    }
    let x = 2 * (c.x / long);
    let between = c.x % long;
    let k = between / 2;
    let y = c.y;
    var r = joined(ray(x, y, k), ray(x + 1, y + 2 * k - n, k + (between & 1)));
    if ((between & 1) == 1) {
        r = 0.5 * (r + joined(ray(x, y, k + 1), ray(x + 1, y + 2 * k + 2 - n, k)));
    }
    o_rays[c.y * row + c.x] = packed(r);
}

// The longest rays' light, by cones.
@compute @workgroup_size(8, 8)
fn cs_top(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = 1 << l.n;
    let p = probes(l.n);
    let c = vec2<i32>(id.xy);
    if (c.x >= p * n || c.y >= l.across) {
        return;
    }
    let i = c.x % n;
    let at = (c.y * p + c.x / n) * (n + 1) + i;
    let light = 0.5 * (unpacked(near[at]).rgb + unpacked(near[at + 1]).rgb) * cone(l.n, i);
    o_rays[c.y * p * n + c.x] = packed(vec4<f32>(light, 0.0));
}

fn from_far(x: i32, y: i32, i: i32) -> vec3<f32> {
    let p = probes(l.n + 1u);
    if (x >= p || y < 0 || y >= l.across) {
        return vec3<f32>(0.0);
    }
    return unpacked(far[((y * p + x) << (l.n + 1u)) + i]).rgb;
}

// Each cone's light: what its own rays bring, and past their ends the two finer cones beyond.
@compute @workgroup_size(8, 8)
fn cs_merge(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = 1 << l.n;
    let p = probes(l.n);
    let c = vec2<i32>(id.xy);
    let y = c.y;
    if (c.x >= p * n || y >= l.across) {
        return;
    }
    let i = c.x % n;
    let x = c.x / n;
    var light = vec3<f32>(0.0);
    for (var j = 0; j < 2; j++) {
        let k = i + j;
        let q = 2 * i + j;
        let w = cone(l.n + 1u, q);
        if ((x & 1) == 1) {
            let t = unpacked(near[(y * p + x) * (n + 1) + k]);
            light += w * t.rgb + t.a * from_far((x + 1) / 2, y + 2 * k - n, q);
        } else {
            let t = unpacked(next[(y * probes(l.n + 1u) + x / 2) * (2 * n + 1) + 2 * k]);
            light += 0.5 * (w * t.rgb + t.a * from_far(x / 2 + 1, y + 4 * k - 2 * n, q) + from_far(x / 2, y, q));
        }
    }
    o_rays[c.y * p * n + c.x] = packed(vec4<f32>(light, 0.0));
}

// A quarter turn's light added to the others'. Odd and even cells were solved apart: a tent joins
// them, a cell ahead, as each quarter's rays reach about a cell past its two sides.
@compute @workgroup_size(8, 8)
fn cs_gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (c.x >= l.along || c.y >= l.across) {
        return;
    }
    var light = vec3<f32>(0.0);
    var all = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = c + vec2<i32>(x + 1, y);
            if (any(q < vec2<i32>(0)) || q.x >= l.along || q.y >= l.across) {
                continue;
            }
            let w = f32((2 - abs(x)) * (2 - abs(y)));
            light += w * unpacked(near[q.y * l.along + q.x]).rgb;
            all += w;
        }
    }
    let to = vec2<i32>(place(vec2<f32>(c) + 0.5));
    let wide = select(l.across, l.along, l.turn < 2u);
    let at = to.y * wide + to.x;
    let had = select(o_sum[at].rgb, vec3<f32>(0.0), l.turn == 0u);
    o_sum[at] = vec4<f32>(had + light / max(all, 1e-6), 1.0);
}

// The four quarters' light as a picture, to read smoothly.
@compute @workgroup_size(8, 8)
fn cs_glow(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(vec2<f32>(id.xy) >= u.grid.xy)) {
        return;
    }
    textureStore(o_picture, vec2<i32>(id.xy), sum[id.y * u32(u.grid.x) + id.x]);
}

// The scattered light at `uv`, through a cubic B-spline (four reads between cells) so the coarse
// grid shows no creases.
fn glow_at(uv: vec2<f32>) -> vec3<f32> {
    let at = uv * u.grid.xy - 0.5;
    let i = floor(at);
    let f = at - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let low = w0 + w1;
    let high = 1.0 - low;
    let a = (i - 0.5 + w1 / low) / u.grid.xy;
    let b = (i + 1.5 + w3 / high) / u.grid.xy;
    return low.y * (low.x * textureSampleLevel(t_glow, s, a, 0.0).rgb + high.x * textureSampleLevel(t_glow, s, vec2<f32>(b.x, a.y), 0.0).rgb)
        + high.y * (low.x * textureSampleLevel(t_glow, s, vec2<f32>(a.x, b.y), 0.0).rgb + high.x * textureSampleLevel(t_glow, s, b, 0.0).rgb);
}

// How much of the straight light at cell `c` the gas there catches: clouds are round, so the side that
// faces the lamp is lit and the one that faces away is dark. A cloud stands off the screen the more the
// thicker it is, up to `u.edge.w`.
fn facing(c: vec2<i32>, p: vec2<f32>) -> f32 {
    if (u.edge.w <= 0.0) {
        return 1.0;
    }
    let last = vec2<i32>(textureDimensions(t_gas)) - 1;
    let cell = u.rect.zw / vec2<f32>(last + 1);
    // (Sobel's: smooth across the slope as well.)
    var slope = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = max(textureLoad(t_gas, clamp(c + vec2<i32>(x, y), vec2<i32>(0), last), 0).x, 0.0);
            let side = vec2<f32>(f32(x * (2 - abs(y))), f32(y * (2 - abs(x))));
            slope += side * (1.0 - exp(-g));
        }
    }
    slope *= u.edge.w / (8.0 * cell);
    let away = normalize(p - u.body.xy + 1e-4);
    return 1.0 + dot(slope, away) / sqrt(1.0 + dot(slope, slope));
}

// The light the gas sends to the eye, a texel a cell of the gas's grid: the thicker, the more of the
// light it meets. Very bright light levels off, half keeping its colour and half going white, as it does
// to the eye.
@compute @workgroup_size(8, 8)
fn cs_shown(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = textureDimensions(o_picture);
    if (any(id.xy >= n)) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(n);
    let p = u.rect.xy + uv * u.rect.zw;
    let gas = max(textureLoad(t_gas, vec2<i32>(id.xy), 0).x, 0.0) + u.air.x;
    let met = beam_at(p) * facing(vec2<i32>(id.xy), p) * u.light.rgb + glow_at(uv);
    let sent = met * colour_at(uv) * (1.0 - exp(-gas));
    let most = max(sent.r, max(sent.g, sent.b));
    let level = select(1.0, (1.0 - exp(-most)) / most, most > 1e-4);
    let shown = mix(sent * level, 1.0 - exp(-sent), 0.5);
    textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(shown, 1.0));
}
