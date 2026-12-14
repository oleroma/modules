// The liquid's ink and surface, stepped after its flow, and the maps the look reads, in the
// layout the liquid on the processor draws them (engine/rust/src/host: liquid, ink, height).
// Made with engine/rust/src/gpu/liquid.rs.
struct Maps {
    // cells across and down (the walls' ring too), a cell's size (radii), the step (seconds)
    grid: vec4<f32>,
    // where ink pours (radii from the middle), how fast (a share a second at its middle), its
    // reach squared (radii²)
    pour: vec4<f32>,
    // what the field this pass carries pours toward (below)
    pour_dye: vec4<f32>,
    // start afresh (1), how far the ink spreads a step (cells²), how softly limits ease in, ink
    // on (1)
    k: vec4<f32>,
    // the grid's reach (radii, open cells), how far the surface reads its tilt (cells), the
    // surface from the liquid (1) or flat
    k2: vec4<f32>,
    // the layer's depth at rest (radii), how long the water remembers the shear it went through
    // (seconds), how far the floor rises under the text where it covers a cell (of the rest
    // depth; 0 no text), how fast the inks fade (a share a second; 0 never)
    k3: vec4<f32>,
    // whether this pass steps the surface too (1: the first field's), which field it carries
    // (0 to 5, below), how far oily and watery liquids pull apart a part-step (Γ dt, cells; 0
    // none), whether any liquid is oily (1)
    k4: vec4<f32>,
    // how many liquids pour (the base liquid and the buckets: the fields' 0 to that less 1)
    k5: vec4<f32>,
    // The base liquid: its colour times its dye (sRGB); its weight (density less 1, g/cm³), how
    // far its surface tension is below clean water's (10 mN/m), how much of reagents 1 and 2 it
    // is.
    base_col: vec4<f32>,
    base_mix: vec4<f32>,
    // Each liquid, the base's first and then each poured one's (the fields' 0 on): its dye, dye
    // times glow, how oily (1) or watery (0).
    liq: array<vec4<f32>, 10>,
    // Each poured liquid (the fields' 0 on) less the base liquid: its weight, how far its surface
    // tension is below clean water's, its viscosity's log (mm²/s).
    dif: array<vec4<f32>, 9>,
    // What two reagents make: its colour times its dye (sRGB), its dye; how fast they react (a
    // second), how much the product glows, how fast its glow dies (a second), a part-step's
    // length (seconds)
    prod: vec4<f32>,
    react: vec4<f32>,
};
// The water's liquids, each cell: how much of the water each poured liquid is (its share), and
// nothing else of what it is: its dye, glow, weight, surface tension, viscosity and how oily are
// worked out from the shares where they are used, from what each liquid is now (u.liq, u.dif:
// read live, so changing a liquid changes all of it in the water). The rest of the water, 1 less
// what's poured, is the base liquid. So liquids that are the same are the same in the water
// whatever their shares, to the bit, and nothing carried apart from its share can drift from it.
// (Olex 2026-12-14: with every bucket set as the base, where they met the water "boiled": each
// liquid's surface tension was carried beside its share, each corrected on its own, and the two
// drifting apart pulled the surface a cell at a time.)
//   0: the base liquid poured in a colour of its own: its share times that colour (sRGB), its
//      share
//   1 to 8: each bucket there is (k5.x less 1 of them), alike
//   9: reagents 1 and 2 as poured (less what reacted: the base's own is read live, so these may
//      be below none), what they made (its share of the water), how much of it still glows
// Each field's a layer of one texture array, so a bucket more costs a layer, and any number of
// them mixes alike.
const LAYERS: i32 = 10;
const POURED: i32 = 9;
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
// What the water was made of last step (o_phys, for cs_ink: how oily, for the spread).
@group(0) @binding(12) var t_phys: texture_2d<f32>;
// What the water is made of, for the flow (engine::gpu::Fluid::mixture): weight (density less
// 1), surface tension (10 mN/m, against clean water's), how oily, how many times thicker than
// the base (its log). Full floats: it is worked out from the shares, and the flow reads its
// slopes.
@group(0) @binding(18) var o_phys: texture_storage_2d<rgba32float, write>;
// Every field, for cs_mix and cs_maps, as this step left them (a layer each); and where cs_mix
// puts them.
@group(0) @binding(20) var t_f: texture_2d_array<f32>;
@group(0) @binding(30) var o_m: texture_storage_2d_array<rgba16float, write>;

const VEL: f32 = 6.0;
const SLOPE: f32 = 2.0;
const H_REF: f32 = 0.13;
const SOLID: f32 = 6.0;
// The shear the flow map's alpha holds at its most (254), a second, read as its square root
// (the look's STIR_MOST).
const STIR_MOST: f32 = 80.0;
// How wide the edge where oily and watery liquids meet is, cells (cs_mix's phase field's ε).
const APART_EDGE: f32 = 0.5;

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
    let heights = u.k4.x > 0.5;
    if (!open(c)) {
        textureStore(o_dye, c, select(textureLoad(t_dye, c, 0), vec4<f32>(0.0), u.k.x > 0.5));
        if (heights) {
            textureStore(o_hgt, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        }
        return;
    }
    // The surface, and the shear remembered. Over the text the floor stands higher by its share
    // of the rest depth: the surface is the floor and the water over it.
    if (heights) {
        let h = (textureLoad(t_read, c, 0).x - 1.0 + floor_at(c)) * u.k3.x;
        let flow = textureLoad(t_read, c, 0).yz;
        let trail = vec2<f32>(c) + 0.5 - flow * dt / u.grid.z;
        let was = between(t_hgt, trail, c).y;
        let kept = was + (shear_at(c) - was) * (1.0 - exp(-dt / max(u.k3.y, 1e-3)));
        textureStore(o_hgt, c, vec4<f32>(h, kept, 0.0, 1.0));
    }
    // The ink.
    if (u.k.x > 0.5) {
        textureStore(o_dye, c, vec4<f32>(0.0));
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
    // Oily and watery liquids don't spread into each other: across where one meets the other the
    // spread is as much less as how oily the two sides differ.
    let mid = between(t_dye, came, c);
    let oil_mid = oily_between(came, c);
    var around = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let side = came + vec2<f32>(sides[k]);
        if (open(vec2<i32>(floor(side)))) {
            var w = 1.0;
            if (u.k4.w > 0.5) {
                w = 1.0 - clamp(2.0 * abs(oily_between(side, c) - oil_mid), 0.0, 1.0);
            }
            around += w * (between(t_dye, side, c) - mid);
        }
    }
    dye += min(u.k.y, 0.24) * around;
    // Faded: the poured fluid turns back into base liquid (its share shrinks; the base's is the rest).
    dye *= exp(-u.k3.w * dt);
    // Poured in round the pour's middle.
    let d = place(c) - u.pour.xy;
    let s = 1.0 - dot(d, d) / u.pour.w;
    if (s > 0.0) {
        dye += (u.pour_dye - dye) * (1.0 - exp(-u.pour.z * dt * s * s));
    }
    // Shares and colours, and what reagents made, are never below none; the reagents, the base's
    // less, may be.
    if (i32(u.k4.y + 0.5) < POURED) {
        dye = max(dye, vec4<f32>(0.0));
    } else {
        dye = vec4<f32>(dye.xy, max(dye.zw, vec2<f32>(0.0)));
    }
    textureStore(o_dye, c, dye);
}

// How oily the water was at `p` last step (cs_ink).
fn oily_between(p: vec2<f32>, own: vec2<i32>) -> f32 {
    return between(t_phys, p, own).z;
}

// How many liquids pour: the fields 0 to that less 1 hold them.
fn pouring() -> i32 {
    return clamp(i32(u.k5.x + 0.5), 1, POURED);
}

// The fields of cell `c` as this step left them (cs_mix, cs_maps); none past the liquids there
// are.
fn fields_at(c: vec2<i32>) -> array<vec4<f32>, 10> {
    var f: array<vec4<f32>, 10>;
    for (var k = 0; k < pouring(); k++) {
        f[k] = textureLoad(t_f, c, k, 0);
    }
    f[POURED] = textureLoad(t_f, c, POURED, 0);
    return f;
}

// What of the water each poured liquid of fields `f` is (none below none; together never more
// than all of it), and all of them together, last.
fn shares_of(f: array<vec4<f32>, 10>) -> array<f32, 10> {
    var s: array<f32, 10>;
    var all = 0.0;
    for (var k = 0; k < pouring(); k++) {
        s[k] = max(f[k].w, 0.0);
        all += s[k];
    }
    let over = select(1.0, 1.0 / all, all > 1.0);
    for (var k = 0; k < pouring(); k++) {
        s[k] *= over;
    }
    s[POURED] = min(all, 1.0);
    return s;
}

// How oily fields `f` are, all the water's: 0 watery, 1 oily.
fn oily_of(f: array<vec4<f32>, 10>) -> f32 {
    let s = shares_of(f);
    var o = u.liq[0].z * (1.0 - s[POURED]);
    for (var k = 0; k < pouring(); k++) {
        o += s[k] * u.liq[k + 1].z;
    }
    return clamp(o, 0.0, 1.0);
}

// How oily cell `c` is (its own where it's a wall).
fn oily_cell(c: vec2<i32>, own: f32) -> f32 {
    if (!open(c)) {
        return own;
    }
    return oily_of(fields_at(c));
}

// Which way the water grows oilier at cell `c` (a unit vector; none where it is even).
fn oily_way(c: vec2<i32>) -> vec2<f32> {
    let here = oily_cell(c, 0.0);
    let g = vec2<f32>(
        oily_cell(c + vec2<i32>(1, 0), here) - oily_cell(c - vec2<i32>(1, 0), here),
        oily_cell(c + vec2<i32>(0, 1), here) - oily_cell(c - vec2<i32>(0, 1), here),
    );
    let l = length(g);
    return select(vec2<f32>(0.0), g / l, l > 1e-4);
}

// A unit of one phase of cell fields `f`, oily (`oily`) or watery, as the fields hold it: what a
// unit of that phase's water carries of each field. Each poured liquid is all of one phase, and
// so is the base; the poured reagents spread over the poured liquids alike; what reagents made
// is in both alike.
fn phase_of(f: array<vec4<f32>, 10>, oily: bool) -> array<vec4<f32>, 10> {
    let s = shares_of(f);
    let phi = oily_of(f);
    let room = select(1.0 - phi, phi, oily);
    var g: array<vec4<f32>, 10>;
    g[POURED] = f[POURED];
    if (room < 1e-4) {
        g[POURED] = vec4<f32>(0.0, 0.0, f[POURED].zw);
        return g;
    }
    var part = 0.0;
    for (var k = 0; k < pouring(); k++) {
        if ((u.liq[k + 1].z > 0.5) == oily) {
            g[k] = f[k] / room;
            part += s[k];
        }
    }
    let r = select(0.0, part / s[POURED], s[POURED] > 1e-6) / room;
    g[POURED] = vec4<f32>(f[POURED].xy * r, f[POURED].zw);
    return g;
}

// What reagents do and how oily and watery liquids keep apart, a part-step (react.w seconds):
//
// Two reagents (Bucket::reacts 1 and 2) react where both are, as fast as the shares of both
// (react.x a second: a second-order reaction), each used up as much, into a product that's that
// much of the water, with its own colour and dye, glowing as it forms and fading over react.z
// (chemiluminescence, a glow stick's).
//
// Oily and watery liquids keep apart (they never mix, only meet at a sharp edge): the oily share
// φ is kept sharp at about two cells where they meet by a conservative phase field's sharpening
// (Chiu and Lin 2011: ∂φ/∂t = ∇·Γ(ε ∇φ − φ (1 − φ) n), n the way φ grows, ε APART_EDGE cells),
// which moves oily
// water one way across the edge and as much watery the other, each carrying its own phase's
// fields, so whatever it is made of stays with it.
@compute @workgroup_size(8, 8)
fn cs_mix(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    let f = fields_at(c);
    var g = f;
    if (open(c) && u.k.x < 0.5) {
        let dt = u.react.w;
        // The reaction.
        if (u.react.x > 0.0) {
            let s = shares_of(f)[POURED];
            let a = (1.0 - s) * u.base_mix.z + f[POURED].x;
            let b = (1.0 - s) * u.base_mix.w + f[POURED].y;
            let q = clamp(u.react.x * a * b * dt, 0.0, max(min(a, b), 0.0));
            g[POURED] = g[POURED] + vec4<f32>(-q, -q, 2.0 * q, 2.0 * q);
        }
        g[POURED].w *= exp(-u.react.z * dt);
        // Keeping apart.
        if (u.k4.z > 0.0 && u.k4.w > 0.5) {
            let phi = oily_of(f);
            let way = oily_way(c);
            let sides = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
            for (var k = 0; k < 4; k++) {
                let n = c + sides[k];
                if (!open(n)) {
                    continue;
                }
                let there = fields_at(n);
                let phn = oily_of(there);
                let side = 0.5 * (phi + phn);
                let nf = way + oily_way(n);
                let l = length(nf);
                let along = select(0.0, dot(nf / l, vec2<f32>(sides[k])), l > 1e-4);
                // Oily water into this cell across the side, a share of a cell.
                let v = u.k4.z * (APART_EDGE * (phn - phi) - side * (1.0 - side) * along);
                var from_o: array<vec4<f32>, 10>;
                var to_w: array<vec4<f32>, 10>;
                if (v > 0.0) {
                    from_o = phase_of(there, true);
                    to_w = phase_of(f, false);
                } else {
                    from_o = phase_of(f, true);
                    to_w = phase_of(there, false);
                }
                for (var i = 0; i < pouring(); i++) {
                    g[i] = g[i] + v * (from_o[i] - to_w[i]);
                }
                g[POURED] = g[POURED] + vec4<f32>(v * (from_o[POURED].xy - to_w[POURED].xy), 0.0, 0.0);
            }
        }
    }
    for (var k = 0; k < pouring(); k++) {
        textureStore(o_m, c, k, g[k]);
    }
    textureStore(o_m, c, POURED, g[POURED]);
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

// The maps, each cell's texel: a wall shows its nearest open cell.
@compute @workgroup_size(8, 8)
fn cs_maps(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    let s = nearest(c);
    if (s.x < 0) {
        textureStore(o_flow, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, 1.0));
        textureStore(o_ink, c, vec4<f32>(0.0));
        textureStore(o_phys, c, vec4<f32>(u.base_mix.x, -u.base_mix.y, u.liq[0].z, 0.0));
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
    // The water's liquids, mixed: the base's by its share and each poured one's, and what
    // reagents made over them by its share. Its dye (alpha) and colour times it (sRGB, a straight
    // blend of the colours by how much dye each brings), and how much it glows for its dye
    // (the flow map's blue, a quarter: Bucket::glow, and what reagents made while it glows).
    var f = fields_at(s);
    if (u.k.w < 0.5) {
        f = array<vec4<f32>, 10>();
    }
    let sh = shares_of(f);
    let rest = 1.0 - sh[POURED];
    var colour = u.base_col.xyz * rest;
    var dye = u.liq[0].x * rest;
    var light = u.liq[0].y * rest;
    var weight = u.base_mix.x;
    var deficit = u.base_mix.y;
    var thicker = 0.0;
    for (var k = 0; k < pouring(); k++) {
        // The same scale for every share when they came to more than all the water.
        let scale = select(1.0, sh[k] / f[k].w, f[k].w > 1e-6);
        colour += u.liq[k + 1].x * max(f[k].xyz, vec3<f32>(0.0)) * scale;
        dye += u.liq[k + 1].x * sh[k];
        light += u.liq[k + 1].y * sh[k];
        weight += u.dif[k].x * sh[k];
        deficit += u.dif[k].y * sh[k];
        thicker += u.dif[k].z * sh[k];
    }
    let made = clamp(f[POURED].z, 0.0, 1.0);
    colour = mix(colour, u.prod.xyz, made);
    light = (1.0 - made) * light + u.prod.w * u.react.y * max(f[POURED].w, 0.0);
    dye = mix(dye, u.prod.w, made);
    let glows = select(0.0, light / dye, dye > 1e-4);
    textureStore(o_flow, c, vec4<f32>(rg, clamp(glows / 4.0, 0.0, 1.0), kept));
    textureStore(o_ink, c, clamp(vec4<f32>(colour, dye), vec4<f32>(0.0), vec4<f32>(1.0)));
    // What the water is made of, for the flow. Its surface tension, against clean water's: what
    // lowers it is held up by what's on the surface, as much of it as the water under it brings:
    // where the layer thins its surface stretches and what lowers the tension spreads thinner
    // over it (a column's surface holds what its depth holds), so the pull that thins the layer
    // eases as it does (else a soap's pull, never diluted, ran away).
    let tension = -deficit * clamp(r.x, 0.0, 4.0);
    textureStore(o_phys, c, vec4<f32>(weight, tension, oily_of(f), thicker));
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
