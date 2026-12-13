// The liquid's ink and surface, stepped after its flow, and the maps the look reads, in the
// layout the liquid on the processor draws them (engine/rust/src/host: liquid, ink, height).
// Made with engine/rust/src/gpu/liquid.rs.
struct Maps {
    // cells across and down (the walls' ring too), a cell's size (radii), the step (seconds)
    grid: vec4<f32>,
    // where ink pours (radii from the middle), how fast (a share a second at its middle), its
    // reach squared (radii²)
    pour: vec4<f32>,
    // the ink poured and the liquid's own, as dye (absorbance of red, green, blue; amount)
    pour_dye: vec4<f32>,
    base_dye: vec4<f32>,
    // start afresh (1), how far the ink spreads a step (cells²), how softly limits ease in, ink
    // on (1)
    k: vec4<f32>,
    // the grid's reach (radii, open cells), how far the surface reads its tilt (cells), the
    // surface from the liquid (1) or flat
    k2: vec4<f32>,
    // the layer's depth at rest (radii), how long the water remembers the shear it went through
    // (seconds), how far the floor rises under the text where it covers a cell (of the rest
    // depth; 0 no text)
    k3: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Maps;
// The flow (depth, flow in radii a second, spin), what was fed (x: wall), the ink and surface
// (x: its height, y: the shear the water remembers, a second) as the last step left them (or, for the maps, as this one did).
@group(0) @binding(1) var t_read: texture_2d<f32>;
@group(0) @binding(2) var t_fed: texture_2d<f32>;
@group(0) @binding(3) var t_dye: texture_2d<f32>;
@group(0) @binding(4) var t_hgt: texture_2d<f32>;
@group(0) @binding(5) var o_dye: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var o_hgt: texture_storage_2d<rg32float, write>;
@group(0) @binding(7) var o_flow: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(8) var o_ink: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(9) var o_height: texture_storage_2d<rgba8unorm, write>;
// The ink carried forward this step (cs_step), which cs_ink corrects.
@group(0) @binding(10) var t_fwd: texture_2d<f32>;
// The fastest the liquid flows, cells a second, as its bits (cs_fastest).
@group(0) @binding(11) var<storage, read_write> fastest: atomic<u32>;

const VEL: f32 = 6.0;
const SLOPE: f32 = 2.0;
const H_REF: f32 = 0.13;
const SOLID: f32 = 6.0;
const DARKEST: f32 = 0.0005;
// The shear the flow map's alpha holds at its most (254), a second, read as its square root
// (the look's STIR_MOST).
const STIR_MOST: f32 = 80.0;

fn n() -> vec2<i32> {
    return vec2<i32>(u.grid.xy);
}
fn inside(c: vec2<i32>) -> bool {
    return all(c >= vec2<i32>(0)) && all(c < n());
}
fn open(c: vec2<i32>) -> bool {
    return inside(c) && textureLoad(t_fed, c, 0).x < 0.5;
}
// Where cell `c`'s middle is, radii from the shape's middle.
// How much of cell `c` the text's shallows cover (what was fed, w), and how high the floor
// stands there, of the rest depth.
// Where the floor stands this high (of the rest depth) the app made the cell a wall: an island
// (liquid.rs ISLAND).
const ISLAND: f32 = 0.9;
fn cover_at(c: vec2<i32>) -> f32 {
    return clamp(textureLoad(t_fed, c, 0).w, 0.0, 1.0);
}
fn floor_at(c: vec2<i32>) -> f32 {
    return cover_at(c) * u.k3.z;
}
fn place(c: vec2<i32>) -> vec2<f32> {
    return (vec2<f32>(c) + 0.5) * u.grid.z - u.k2.xy - u.grid.z;
}
// Eases `x` into ±`lim` (engine::jm::soft_limit): cut off at 0, bent in from half the limit at 1.
fn soft_limit(x: f32, lim: f32, soft: f32) -> f32 {
    if (soft <= 0.0) {
        return clamp(x, -lim, lim);
    }
    let knee = lim * (1.0 - 0.5 * min(soft, 1.0));
    let a = abs(x);
    if (a <= knee) {
        return x;
    }
    let room = lim - knee;
    let bent = knee + room * (1.0 - 2.0 / (exp(2.0 * (a - knee) / room) + 1.0));
    return sign(x) * bent;
}
// A grid between its cells, straight-line, reading only the liquid's (open) cells; none open:
// the cell `own`'s.
fn between(t: texture_2d<f32>, p: vec2<f32>, own: vec2<i32>) -> vec4<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    var sum = vec4<f32>(0.0);
    var wt = 0.0;
    for (var k = 0; k < 4; k++) {
        let d = vec2<i32>(k & 1, k >> 1u);
        let c = i + d;
        let w = select(1.0 - f.x, f.x, d.x == 1) * select(1.0 - f.y, f.y, d.y == 1);
        if (w > 0.0 && open(c)) {
            sum += w * textureLoad(t, c, 0);
            wt += w;
        }
    }
    if (wt <= 1e-6) {
        return textureLoad(t, own, 0);
    }
    return sum / wt;
}

// How fast the flow at cell `c` slides past and stretches itself (a second, radii a second per
// radius), read H_REF across whatever the grid, as the look reads it: its change less its plain
// turning, so a swirl that only turns stirs nothing.
fn shear_at(c: vec2<i32>) -> f32 {
    let at = vec2<f32>(c) + 0.5;
    let span = u.k2.z;
    let dx = (between(t_read, at + vec2<f32>(span, 0.0), c).yz - between(t_read, at - vec2<f32>(span, 0.0), c).yz) / (2.0 * span * u.grid.z);
    let dy = (between(t_read, at + vec2<f32>(0.0, span), c).yz - between(t_read, at - vec2<f32>(0.0, span), c).yz) / (2.0 * span * u.grid.z);
    let slide = dx.y + dy.x;
    return sqrt(2.0 * (dx.x * dx.x + dy.y * dy.y) + slide * slide);
}

// The ink carried by the flow, spread and poured in; the surface where the liquid stands: its
// depth over the layer's rest depth (radii), flat over the walls. Nothing else moves it: a swirl
// on a level layer leaves the surface level. And the shear the water remembers: carried with it,
// easing toward the shear where it is now over k3.y seconds, as ink stretched on its way still
// shows it. A swirl's water flows on through the spots where its own shear and a neighbour's
// cancel, so those spots remember the shear it came through.
@compute @workgroup_size(8, 8)
fn cs_step(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    let dt = u.grid.w;
    if (!open(c)) {
        textureStore(o_dye, c, select(textureLoad(t_dye, c, 0), u.base_dye, u.k.x > 0.5));
        textureStore(o_hgt, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        return;
    }
    // The surface, and the shear remembered. Over the text the floor stands higher by its share
    // of the rest depth: the surface is the floor and the water over it.
    let h = (textureLoad(t_read, c, 0).x - 1.0 + floor_at(c)) * u.k3.x;
    let flow = textureLoad(t_read, c, 0).yz;
    let trail = vec2<f32>(c) + 0.5 - flow * dt / u.grid.z;
    let was = between(t_hgt, trail, c).y;
    let kept = was + (shear_at(c) - was) * (1.0 - exp(-dt / max(u.k3.y, 1e-3)));
    textureStore(o_hgt, c, vec4<f32>(h, kept, 0.0, 1.0));
    // The ink.
    if (u.k.x > 0.5) {
        textureStore(o_dye, c, u.base_dye);
        return;
    }
    // Carried forward from where it came from; cs_ink corrects it.
    let v = textureLoad(t_read, c, 0).yz;
    let came = vec2<f32>(c) + 0.5 - v * dt / u.grid.z;
    textureStore(o_dye, c, between(t_dye, came, c));
}

// The open cells round `p` (as `between` reads them): the least and most of grid `t` there.
fn range_at(t: texture_2d<f32>, p: vec2<f32>, own: vec2<i32>) -> array<vec4<f32>, 2> {
    let i = vec2<i32>(floor(p - 0.5));
    var lo = vec4<f32>(1e30);
    var hi = vec4<f32>(-1e30);
    var found = false;
    for (var k = 0; k < 4; k++) {
        let q = i + vec2<i32>(k & 1, k >> 1u);
        if (open(q)) {
            let x = textureLoad(t, q, 0);
            lo = min(lo, x);
            hi = max(hi, x);
            found = true;
        }
    }
    if (!found) {
        let x = textureLoad(t, own, 0);
        return array<vec4<f32>, 2>(x, x);
    }
    return array<vec4<f32>, 2>(lo, hi);
}

// The ink, as the liquid on the processor carries it (FluidCore::carry_dye): carried forward,
// traced back again, corrected by half what the round trip lost and kept within what it was
// carried from, so its colours stay sharp instead of blurring into each other; then spread and
// poured in.
@compute @workgroup_size(8, 8)
fn cs_ink(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    if (!open(c) || u.k.x > 0.5) {
        textureStore(o_dye, c, textureLoad(t_fwd, c, 0));
        return;
    }
    let dt = u.grid.w;
    let sides = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
    let v = textureLoad(t_read, c, 0).yz * dt / u.grid.z;
    let came = vec2<f32>(c) + 0.5 - v;
    let fwd = textureLoad(t_fwd, c, 0);
    let back = between(t_fwd, vec2<f32>(c) + 0.5 + v, c);
    let own = textureLoad(t_dye, c, 0);
    let r = range_at(t_dye, came, c);
    var dye = clamp(fwd + 0.5 * (own - back), r[0], r[1]);
    // Spread: an explicit step kept within its stable reach, of the ink where this cell's ink
    // came from, not of the ink that was here: on a fine grid the flow moves the ink several
    // cells a step, and the spread of the ink that was here, added to ink carried in from
    // elsewhere, scattered it into specks of every colour.
    let mid = between(t_dye, came, c);
    var around = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let side = came + vec2<f32>(sides[k]);
        if (open(vec2<i32>(floor(side)))) {
            around += between(t_dye, side, c) - mid;
        }
    }
    dye += min(u.k.y, 0.24) * around;
    // Poured in round the pour's middle.
    let d = place(c) - u.pour.xy;
    let s = 1.0 - dot(d, d) / u.pour.w;
    if (s > 0.0) {
        dye += (u.pour_dye - dye) * (1.0 - exp(-u.pour.z * dt * s * s));
    }
    textureStore(o_dye, c, max(dye, vec4<f32>(0.0)));
}

// The fastest the liquid flows anywhere, cells a second: each open cell's speed, the most kept
// (a positive float's bits order as the float does).
@compute @workgroup_size(8, 8)
fn cs_fastest(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!open(c)) {
        return;
    }
    let speed = length(textureLoad(t_read, c, 0).yz) / u.grid.z;
    atomicMax(&fastest, bitcast<u32>(speed));
}

// The open cell nearest `c` (itself if open), within three cells; (-1, -1) none.
fn nearest(c: vec2<i32>) -> vec2<i32> {
    if (open(c)) {
        return c;
    }
    var best = vec2<i32>(-1);
    var far = 1e9;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let q = c + vec2<i32>(x, y);
            let d = f32(x * x + y * y);
            if (d < far && open(q)) {
                far = d;
                best = q;
            }
        }
    }
    return best;
}

// A colour channel shown by a dye's absorbance (sRGB, 0..1).
fn shade(absorb: f32) -> f32 {
    let top = -log(DARKEST);
    return pow(exp(-clamp(absorb, 0.0, top)), 1.0 / 2.2);
}

// The maps, each cell's texel: a wall shows its nearest open cell.
@compute @workgroup_size(8, 8)
fn cs_maps(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    let s = nearest(c);
    // An island, where the floor under the text stands out of the liquid: no water, no ink, and
    // the text's cover for the look.
    if (!open(c) && floor_at(c) >= ISLAND) {
        textureStore(o_flow, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, 1.0));
        textureStore(o_ink, c, vec4<f32>(0.0));
        textureStore(o_height, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 64.0 / 255.0, 1.0 - cover_at(c)));
        return;
    }
    if (s.x < 0) {
        textureStore(o_flow, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, 1.0));
        textureStore(o_ink, c, vec4<f32>(0.0));
        textureStore(o_height, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, 1.0));
        return;
    }
    let soft = u.k.z;
    let r = textureLoad(t_read, s, 0);
    // The flow: red across and green down, 128 still.
    var fl = r.yz * (127.0 / VEL);
    let m = length(fl);
    if (soft > 0.0 && m > 0.0) {
        fl *= soft_limit(m, 127.0, soft) / m;
    }
    let rg = clamp(floor(128.0 + fl), vec2<f32>(1.0), vec2<f32>(255.0)) / 255.0;
    // Its alpha: the shear the water remembers, square-rooted against STIR_MOST, 0 to 254 (255 is
    // the processor's liquid's: none remembered).
    let kept = floor(254.0 * sqrt(clamp(textureLoad(t_hgt, s, 0).y / STIR_MOST, 0.0, 1.0)) + 0.5) / 255.0;
    textureStore(o_flow, c, vec4<f32>(rg, 0.0, kept));
    // The ink: its colour and how solid it is, premultiplied.
    let dye = textureLoad(t_dye, s, 0);
    var ink = vec4<f32>(0.0);
    if (u.k.w > 0.5 && dye.w > 1e-5) {
        let a = clamp((1.0 - exp(-dye.w)) / (1.0 - exp(-SOLID)), 0.0, 1.0);
        let col = vec3<f32>(shade(dye.x / dye.w), shade(dye.y / dye.w), shade(dye.z / dye.w));
        ink = vec4<f32>(col * a, a);
    }
    textureStore(o_ink, c, ink);
    // The surface: its tilt (red, green), thickness (blue).
    let at = vec2<f32>(s) + 0.5;
    let span = u.k2.z;
    // The surface's slope, read over the dot's own spacing (H_REF) whatever the grid's cells.
    let k = 1.0 / (2.0 * H_REF);
    var hx = (between(t_hgt, at + vec2<f32>(span, 0.0), s).x - between(t_hgt, at - vec2<f32>(span, 0.0), s).x) * k;
    var hy = (between(t_hgt, at + vec2<f32>(0.0, span), s).x - between(t_hgt, at - vec2<f32>(0.0, span), s).x) * k;
    let e = 127.0 / SLOPE;
    let tm = length(vec2<f32>(hx, hy)) * e;
    if (soft > 0.0 && tm > 0.0) {
        let keep = soft_limit(tm, 127.0, soft) / tm;
        hx *= keep;
        hy *= keep;
    }
    var tilt = clamp(floor(128.0 + vec2<f32>(hx, hy) * e), vec2<f32>(1.0), vec2<f32>(255.0)) / 255.0;
    if (u.k2.w < 0.5) {
        tilt = vec2<f32>(128.0 / 255.0);
    }
    let thick = 0.5 + soft_limit((r.x - 1.0) * 0.8, 0.5, soft);
    let b = clamp(floor(64.0 + 191.0 * thick), 64.0, 255.0) / 255.0;
    // Alpha: what of the cell the text's shallows don't cover (1 with none), so the look can
    // swap it for the app's shapes' at each pixel (`shoal`).
    let a = select(1.0, floor(255.0 * (1.0 - cover_at(s)) + 0.5) / 255.0, u.k3.z > 0.0);
    textureStore(o_height, c, vec4<f32>(tilt, b, a));
}
