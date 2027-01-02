// The light of a gas (`gpu/light.rs`): a lamp's behind its solid, which leaves all round the solid's
// rim, and the gas's own glow. Straight light (`cs_beams`) is followed ray by ray, thinned by what gas
// it met. What the gas scatters of it (`cs_fill`) is passed on through the gas by holographic radiance
// cascades (Freeman, Sannikov, Margel 2025, arXiv 2505.02041), on a grid of its own, much coarser than
// the gas's: in each of four quarter turns rays are doubled in length level by level (`cs_trace`,
// `cs_extend`), and the light that comes down them merged from the longest to the cell (`cs_top`,
// `cs_merge`, `cs_gather`). Scattered light scatters again, a time a frame, from what the last frame left
// (`t_glow`). `cs_shown` puts all of it together, and is all that runs for the glow alone.
struct Lamp {
    // the gas's grid in design units
    rect: vec4<f32>,
    // the solid's centre and radius (0: none), the furthest the light is followed (design units)
    body: vec4<f32>,
    // the lamp's light (linear; black: off), how much of the light the gas stops goes on inside it
    light: vec4<f32>,
    // the gas's own colours (OKLab); the first's fourth number: how much a design unit of gas as thick as
    // 1 takes off
    colours: array<vec4<f32>, 4>,
    // how far the gas's colours lie apart in it; one over a colour's patch; how often they turned
    // into others; how many colours there are
    variety: vec4<f32>,
    // the coarse grid's cells across and down, a cell's sizes (design units)
    grid: vec4<f32>,
    // how thick the dust in the air is, everywhere; one over how far from the rim the light is half; how
    // wide the lamp itself shows past the edge, and how deep the gas looks (design units)
    air: vec4<f32>,
    // how unlike the light is round the rim; one over a patch's size; how often they turned into others
    patches: vec4<f32>,
    // the gas's own glow: its strength (0: off), how much it goes by depth, by speed, one over what
    // speed is fast (design units a second)
    glow: vec4<f32>,
    // the bloom: how much of the light it spreads, how far (coarse cells)
    bloom: vec4<f32>,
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
// How fast a swirl turns where the glow From speed is half way up, a second.
const FAST_SPIN: f32 = 20.0;
// (`RAYS` round the lamp and `PLACES` along each: gpu/light.rs writes them in.)

// The nearest place to `p` that reads only open cells: under the solid and right at its edge, that as
// far round it, a cell and a half out. The cells under it hold no gas, and read as if they were air they
// drew dark and bright lines round it.
fn outside(p: vec2<f32>) -> vec2<f32> {
    let q = p - u.body.xy;
    let r = length(q);
    let cell = u.rect.zw / vec2<f32>(textureDimensions(t_gas));
    let least = u.body.z + 1.5 * max(cell.x, cell.y);
    if (u.body.z <= 0.0 || r >= least) {
        return p;
    }
    return u.body.xy + select(vec2<f32>(1.0, 0.0), q / max(r, 1e-6), r > 1e-3) * least;
}
fn uv_of(p: vec2<f32>) -> vec2<f32> {
    return (p - u.rect.xy) / u.rect.zw;
}
// The gas at `p` (design units), as its nearest open place has it.
fn gas_near(p: vec2<f32>) -> f32 {
    return max(textureSampleLevel(t_gas, s, uv_of(outside(p)), 0.0).x, 0.0);
}
// How thick the gas that light meets at `p` is; under the solid and off the grid there is none.
fn gas_at(p: vec2<f32>) -> f32 {
    let uv = uv_of(p);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || distance(p, u.body.xy) < u.body.z) {
        return 0.0;
    }
    return gas_near(p);
}

// OKLab (Ottosson 2020), from and to linear sRGB: colours mixed in it meet through even in-betweens.
fn oklab(c: vec3<f32>) -> vec3<f32> {
    let cone = mat3x3<f32>(
        0.4122214708, 0.2119034982, 0.0883024619,
        0.5363325363, 0.6806995451, 0.2817188376,
        0.0514459929, 0.1073969566, 0.6299787005) * c;
    return mat3x3<f32>(
        0.2104542553, 1.9779984951, 0.0259040371,
        0.7936177850, -2.4285922050, 0.7827717662,
        -0.0040720468, 0.4505937099, -0.8086757660) * pow(max(cone, vec3<f32>(0.0)), vec3<f32>(1.0 / 3.0));
}
fn from_oklab(c: vec3<f32>) -> vec3<f32> {
    let q = mat3x3<f32>(
        1.0, 1.0, 1.0,
        0.3963377774, -0.1055613458, -0.0894841775,
        0.2158037573, -0.0638541728, -1.2914855480) * c;
    return clamp(mat3x3<f32>(
        4.0767416621, -1.2684380046, -0.0041960863,
        -3.3077115913, 2.6097574011, -0.7034186147,
        0.2309699292, -0.3413193965, 1.7076998714) * (q * q * q), vec3<f32>(0.0), vec3<f32>(1.0));
}

// The gas's own colour at `p`, in OKLab: all of its colours blended, and the more Colour variety the more
// of one of them here and of another there, in clouds that melt into each other.
fn own_colour(p: vec2<f32>) -> vec3<f32> {
    let n = clouds(vec3<f32>(p * u.variety.y, u.variety.z), AGAIN);
    let shares = exp(4.0 * u.variety.x * vec4<f32>(n.x, 1.0 - n.x, n.y, 1.0 - n.y));
    var sum = vec3<f32>(0.0);
    var all = 0.0;
    for (var k = 0; k < i32(u.variety.w); k++) {
        sum += shares[k] * u.colours[k].rgb;
        all += shares[k];
    }
    return sum / max(all, 1e-6);
}
// The gas's colour at `p`: its own, and as far as it carries one, that one, as bright as its hue gets.
fn colour_at(p: vec2<f32>) -> vec3<f32> {
    let had = textureSampleLevel(t_tint, s, uv_of(p), 0.0);
    let carried = clamp(had.a, 0.0, 1.0);
    var colour = u.colours[0].rgb;
    if (carried < 1.0 && u.variety.w > 1.0) {
        colour = own_colour(p);
    }
    if (carried > 0.0) {
        let full = had.rgb / max(max(had.r, max(had.g, had.b)), 0.05);
        colour = mix(colour, oklab(full), carried);
    }
    return from_oklab(colour);
}
// What light takes on from `gas` of that colour and the dust beside it, which has none of its own.
fn with_dust(colour: vec3<f32>, gas: f32) -> vec3<f32> {
    return mix(vec3<f32>(1.0), colour, gas / max(gas + u.air.x, 1e-6));
}

// How much of the light is left `far` times as far as where half of it is: a glow that has an edge, but
// a soft one.
fn left(far: f32) -> f32 {
    return exp2(-far * sqrt(far));
}

// Three chance numbers -1 to 1 for a corner of the patches' lattice (PCG3D: Jarzynski, Olano 2020).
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
fn smooth_chance(p: vec3<f32>, again: i32) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var k = 0; k < 8; k++) {
        let corner = vec3<i32>(k & 1, (k >> 1u) & 1, k >> 2u);
        let c = vec3<f32>(corner);
        let at = i + corner;
        let slope = chance(vec3<i32>(at.x, at.y, at.z % again));
        let share = mix(1.0 - w, w, c);
        sum += share.x * share.y * share.z * dot(slope, f - c);
    }
    return 1.6 * sum;
}
// Two smooth chance numbers, 0 to 1, from one lattice (value noise); they come again after `again`.
fn clouds(p: vec3<f32>, again: i32) -> vec2<f32> {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = vec2<f32>(0.0);
    for (var k = 0; k < 8; k++) {
        let corner = vec3<i32>(k & 1, (k >> 1u) & 1, k >> 2u);
        let at = i + corner;
        let share = mix(1.0 - w, w, vec3<f32>(corner));
        sum += share.x * share.y * share.z * chance(vec3<i32>(at.x, at.y, at.z % again)).xy;
    }
    return 0.5 + 0.5 * sum;
}
// The patches toward `way`, `out` from the solid's middle, -1 to 1: chance in the plane, drawn out a
// little, so that the light's edge is a wavering line and not rays.
fn patch_at(way: vec2<f32>, out: f32) -> f32 {
    let q = way * (u.body.z + 0.5 * (out - u.body.z)) * u.patches.y;
    return tanh(1.5 * smooth_chance(vec3<f32>(q, u.patches.z), AGAIN));
}

// The light from the rim out, ray by ray: how much there is at every place along each, weaker the wider
// it spreads, faded with Reach, and thinned by the gas on the way. A patch is brighter all along, as
// bright in all as an even light (from none to three times), and reaches further where it is.
@compute @workgroup_size(32)
fn cs_beams(@builtin(global_invocation_id) id: vec3<u32>) {
    let ray = i32(id.x);
    if (ray >= RAYS) {
        return;
    }
    let turn = (f32(ray) / f32(RAYS) - 0.5) * TURN;
    let way = vec2<f32>(cos(turn), sin(turn));
    let step = (u.body.w - u.body.z) / f32(PLACES - 1);
    let uneven = u.patches.x;
    var bright = 1.0;
    if (uneven > 0.0) {
        let g = 0.5 + 0.5 * patch_at(way, u.body.z);
        bright += uneven * (3.0 * g * g - 1.0);
    }
    var met = 0.0;
    for (var k = 0; k < PLACES; k++) {
        let r = u.body.z + f32(k) * step;
        var far = (r - u.body.z) * u.air.y;
        if (uneven > 0.0) {
            far *= exp2(-uneven * patch_at(way, r));
        }
        o_beams[ray * PLACES + k] = bright * left(far) * u.body.z / max(r, 1e-3) * exp(-met * u.colours[0].w);
        met += (gas_at(u.body.xy + way * (r + 0.5 * step)) + u.air.x) * step;
    }
}

// The straight light at `p` (design units); under the solid, as it leaves the rim there.
fn beam_at(p: vec2<f32>) -> f32 {
    let q = p - u.body.xy;
    let r = max(length(q), u.body.z);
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
    var open = 0.0;
    var lit = 0.0;
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let at = vec2<f32>(id.xy) + (vec2<f32>(f32(i), f32(j)) + 0.5) / 4.0;
            let p = u.rect.xy + at * u.grid.zw;
            if (distance(p, u.body.xy) < u.body.z) {
                continue;
            }
            let g = gas_at(p);
            gas += g / 16.0;
            open += 1.0 / 16.0;
            lit += (g + u.air.x) / 16.0 * beam_at(p);
        }
    }
    let middle = u.rect.xy + (vec2<f32>(id.xy) + 0.5) * u.grid.zw;
    let all = gas + open * u.air.x;
    let met = lit * u.light.rgb + all * max(textureLoad(t_glow, vec2<i32>(id.xy), 0).rgb, vec3<f32>(0.0));
    let sent = met * u.colours[0].w * u.light.w / TURN * with_dust(colour_at(middle), gas);
    textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(sent, all * u.colours[0].w));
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

// How much of the straight light at `p` the gas there catches: clouds are round, so the side that faces
// the lamp is lit and the one that faces away is dark. A cloud stands off the screen the more the thicker
// it is, up to `u.air.w`.
fn facing(p: vec2<f32>) -> f32 {
    if (u.air.w <= 0.0) {
        return 1.0;
    }
    let cell = u.rect.zw / vec2<f32>(textureDimensions(t_gas));
    // (Sobel's: smooth across the slope as well.)
    var slope = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let side = vec2<f32>(f32(x * (2 - abs(y))), f32(y * (2 - abs(x))));
            if (any(side != vec2<f32>(0.0))) {
                slope += side * (1.0 - exp(-gas_near(p + vec2<f32>(f32(x), f32(y)) * cell)));
            }
        }
    }
    slope *= u.air.w / (8.0 * cell);
    let away = normalize(p - u.body.xy + 1e-4);
    return 1.0 + dot(slope, away) / sqrt(1.0 + dot(slope, slope));
}

// The light that a screen's colour `c` (sRGB) is. What is a look is worked out as the screen's numbers, which
// are even steps to the eye.
fn from_screen(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// The lamp's light that reaches the eye from `p`, where there is `gas` of `colour`: what the gas and the
// dust send on, the thicker the more, and the lamp itself at the solid's edge, seen through the gas that
// pours out there, in its colour. Very bright light levels
// off, half keeping its colour and half going white, as it does to the eye.
fn lamplight(p: vec2<f32>, uv: vec2<f32>, gas: f32, colour: vec3<f32>) -> vec3<f32> {
    let straight = beam_at(p);
    var met = straight * facing(p) * u.light.rgb;
    if (u.light.w > 0.0) {
        met += gas_light(t_glow, s, uv);
    }
    var sent = met * with_dust(colour, gas) * (1.0 - exp(-gas - u.air.x));
    if (u.air.z > 0.0) {
        // (A line thinner than a cell is drawn a cell wide and as much dimmer, or it would be a stair.)
        let cell = u.rect.z / f32(textureDimensions(t_gas).x);
        let wide = max(u.air.z, cell);
        let far = max(distance(p, u.body.xy) - u.body.z, 0.0) / wide;
        let seen = 0.8 + 0.4 * (1.0 - exp(-0.7 * gas));
        sent += u.air.z / wide * from_screen(exp(-far) * seen * colour) * straight * u.light.rgb;
    }
    let most = max(sent.r, max(sent.g, sent.b));
    let level = select(1.0, (1.0 - exp(-most)) / most, most > 1e-4);
    return mix(sent * level, 1.0 - exp(-sent), 0.5);
}

// The gas's own glow: the thicker it is the brighter, by From depth more than the gas there is, the
// faster it whirls and flows the brighter by From speed, and whiter where it is brightest. What the
// speed adds grows with its square, from nothing and into a ceiling: by the speed itself it fell in a
// sharp crease where the swirl turns the other way, and drew thin dark lines. All of it is worked out as
// a screen's numbers (`from_screen`).
fn own_glow(gas: f32, flow: vec2<f32>, spin: f32, colour: vec3<f32>) -> vec3<f32> {
    let made = 1.0 - exp(-0.7 * gas);
    let flowed = flow * u.glow.w;
    let whirled = spin / FAST_SPIN;
    let stir = dot(flowed, flowed) + whirled * whirled;
    let light = made * mix(1.0, 0.3 + 1.5 * made, u.glow.y) * (1.0 + u.glow.z * stir / (1.0 + stir));
    let white = 0.65 * smoothstep(0.9, 2.4, light);
    let c = mix(colour, vec3<f32>(1.0), white) * clamp(light * u.glow.x, 0.0, 1.0);
    return from_screen(c);
}

// All the light the gas sends to the eye, a texel a cell of its grid.
@compute @workgroup_size(8, 8)
fn cs_shown(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = textureDimensions(o_picture);
    if (any(id.xy >= n)) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(n);
    let p = u.rect.xy + uv * u.rect.zw;
    let at = outside(p);
    let here = textureSampleLevel(t_gas, s, uv_of(at), 0.0);
    let gas = max(here.x, 0.0);
    let colour = colour_at(at);
    var shown = vec3<f32>(0.0);
    if (any(u.light.rgb > vec3<f32>(0.0))) {
        shown += lamplight(p, uv, gas, colour);
    }
    if (u.glow.x > 0.0) {
        // (Joined so that two bright lights don't burn out to a flat white.)
        let glow = own_glow(gas, here.yz, here.w, colour);
        shown = glow + shown * (1.0 - glow);
    }
    textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(shown, 1.0));
}

// The bloom: the glare of bright light in the eye or a lens, which spills over what stands in front of
// it too. First the light the gas sends, on the coarse grid; what is under the solid isn't seen, and
// gives none.
@compute @workgroup_size(8, 8)
fn cs_seen(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(vec2<f32>(id.xy) >= u.grid.xy)) {
        return;
    }
    var light = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let at = vec2<f32>(id.xy) + (vec2<f32>(f32(i), f32(j)) + 0.5) / 4.0;
            if (distance(u.rect.xy + at * u.grid.zw, u.body.xy) >= u.body.z) {
                light += textureSampleLevel(t_medium, s, at / u.grid.xy, 0.0).rgb / 16.0;
            }
        }
    }
    textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(light, 1.0));
}
// It spread evenly round (a Gaussian, one way and then the other).
fn spread(c: vec2<i32>, way: vec2<i32>) -> vec3<f32> {
    let wide = max(u.bloom.y, 0.3);
    let last = vec2<i32>(u.grid.xy) - 1;
    let most = i32(ceil(3.0 * wide));
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var k = -most; k <= most; k++) {
        let w = exp(-0.5 * f32(k * k) / (wide * wide));
        let at = c + k * way;
        total += w;
        if (all(at >= vec2<i32>(0)) && all(at <= last)) {
            sum += w * textureLoad(t_medium, at, 0).rgb;
        }
    }
    return sum / total;
}
@compute @workgroup_size(8, 8)
fn cs_across(@builtin(global_invocation_id) id: vec3<u32>) {
    if (all(vec2<f32>(id.xy) < u.grid.xy)) {
        textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(spread(vec2<i32>(id.xy), vec2<i32>(1, 0)), 1.0));
    }
}
@compute @workgroup_size(8, 8)
fn cs_down(@builtin(global_invocation_id) id: vec3<u32>) {
    if (all(vec2<f32>(id.xy) < u.grid.xy)) {
        let light = u.bloom.x * spread(vec2<i32>(id.xy), vec2<i32>(0, 1));
        textureStore(o_picture, vec2<i32>(id.xy), vec4<f32>(light, 1.0));
    }
}
