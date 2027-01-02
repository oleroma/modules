// The passes. Grids, in full floats: velocity (x, y in design units a second, the world's; solid;
// the energy the last carry smoothed away), what the pressure has to undo, pressure (and solid: what a
// sweep reads of a neighbour is one read), spin and gas, gas (density); the gas's colour, in half
// floats; and the one shaders read, in half floats (density, flow in design units a second,
// spin).
fn sim_n() -> vec2<i32> {
    return vec2<i32>(u_sim.grid.xy);
}
fn sim_is_ring() -> bool {
    return SIM_RING;
}
// Round a ring, the cells join up; past any other edge, the edge cell.
fn sim_wrap(c: vec2<i32>) -> vec2<i32> {
    let n = sim_n();
    var x = clamp(c.x, 0, n.x - 1);
    if (sim_is_ring()) {
        x = ((c.x % n.x) + n.x) % n.x;
    }
    return vec2<i32>(x, clamp(c.y, 0, n.y - 1));
}
fn sim_inside(c: vec2<i32>) -> bool {
    let n = sim_n();
    return (sim_is_ring() || (c.x >= 0 && c.x < n.x)) && c.y >= 0 && c.y < n.y;
}
fn sim_ld(t: texture_2d<f32>, c: vec2<i32>) -> vec4<f32> {
    return textureLoad(t, sim_wrap(c), 0);
}
// What a ring's flow keeps of itself each cell further out, past its open outer edge. The gas
// goes on out there, and what a body stirs falls away with the distance: its flow as 1 / r²
// (`power` 2: gas pushed aside by a body moving through it), its pressure as 1 / r (`power` 1).
// A ring's rows are even steps of log r, so that is the same share every row. Elsewhere the
// gas past an open edge is still: 0.
fn sim_fall(power: f32) -> f32 {
    if (!sim_is_ring()) {
        return 0.0;
    }
    return exp(-power * u_sim.ring.w / u_sim.grid.y);
}
// A cell the carry reads. Past an open edge it is the world's gas: past a ring's outer edge the
// edge cell's, times `keep` for each cell further out (`sim_fall`; 0: nothing, as the gas itself);
// past a box's edges, still and empty. A ring's inner edge is inside what it is round: there, the edge cell.
fn sim_far(t: texture_2d<f32>, c: vec2<i32>, keep: f32) -> vec4<f32> {
    let n = sim_n();
    if (!sim_is_ring() && (c.y < 0 || c.y >= n.y || c.x < 0 || c.x >= n.x)) {
        return vec4<f32>(0.0);
    }
    if (c.y >= n.y) {
        return sim_ld(t, c) * pow(keep, f32(c.y - n.y + 1));
    }
    return sim_ld(t, c);
}
// A point in grid cells: its place in design units, and the directions the grid's x and y run
// there with a cell's size in design units (a ring's cells grow with the radius).
struct SimPlace {
    p: vec2<f32>,
    ex: vec2<f32>,
    ey: vec2<f32>,
    size: f32,
};
fn sim_place(g: vec2<f32>) -> SimPlace {
    var out: SimPlace;
    if (sim_is_ring()) {
        let n = u_sim.grid.xy;
        let a = g.x / n.x * 6.2831853 - 3.1415927;
        let r = u_sim.ring.y * exp(g.y / n.y * u_sim.ring.w);
        let er = vec2<f32>(cos(a), sin(a));
        out.p = u_sim.rect.xy + er * r;
        out.ex = vec2<f32>(-er.y, er.x);
        out.ey = er;
        out.size = r * 6.2831853 / n.x;
    } else {
        out.p = u_sim.rect.xy + g * u_sim.grid.w;
        out.ex = vec2<f32>(1.0, 0.0);
        out.ey = vec2<f32>(0.0, 1.0);
        out.size = u_sim.grid.w;
    }
    return out;
}
// A velocity in design units a second at place `at`, in cells a second along the grid.
fn sim_cells(at: SimPlace, w: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(w, at.ex), dot(w, at.ey)) / at.size;
}
// How fast gas flowing at `v` (design units a second) at `g` crosses the grid, in cells a second.
// The grid stays put, like the air.
fn sim_glide(g: vec2<f32>, v: vec2<f32>) -> vec2<f32> {
    return sim_cells(sim_place(g), v);
}
// The solid's velocity at `g` (design units a second): the body slides, grows and spins round its
// centre, so its edge pushes and drags the gas.
fn sim_solid_v(g: vec2<f32>) -> vec2<f32> {
    let at = sim_place(g);
    let d = at.p - u_sim.k5.xy;
    return u_sim.k3.zw + u_sim.k2.y * d + u_sim.k4.x * vec2<f32>(-d.y, d.x);
}
// A flow `v` (design units a second) at cell `c`, along the grid's x and y there, each times the
// cell's size: what crosses the cell's sides. A ring's cells grow outward, so the same speed
// carries more across an outer cell; differences of these are the flow's true divergence and
// spin at any radius.
fn sim_flux(c: vec2<i32>, v: vec2<f32>) -> vec2<f32> {
    let at = sim_place(vec2<f32>(c) + 0.5);
    return vec2<f32>(dot(v, at.ex), dot(v, at.ey)) * at.size;
}
// A grid between its cells, straight-line (full-float grids can't be filtered everywhere, so read
// by hand). `p` in pixels: cell (i, j)'s centre is (i + 0.5, j + 0.5).
fn sim_at(t: texture_2d<f32>, p: vec2<f32>, keep: f32) -> vec4<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(sim_far(t, i, keep), sim_far(t, i + vec2<i32>(1, 0), keep), f.x);
    let b = mix(sim_far(t, i + vec2<i32>(0, 1), keep), sim_far(t, i + vec2<i32>(1, 1), keep), f.x);
    return mix(a, b, f.y);
}
// Catmull-Rom weights at fraction `f`.
fn sim_cr(f: f32) -> vec4<f32> {
    let f2 = f * f;
    let f3 = f2 * f;
    return vec4<f32>(
        -0.5 * f3 + f2 - 0.5 * f,
        1.5 * f3 - 2.5 * f2 + 1.0,
        -1.5 * f3 + 2.0 * f2 + 0.5 * f,
        0.5 * f3 - 0.5 * f2,
    );
}
// A grid between its cells, sharp: a cubic through the 4 × 4 cells round `p`, kept within the
// four nearest so it never overshoots (no new highs or lows, so nothing can grow without bound).
// Beside a wall (`solid`'s z, at the same cells) it reads only the gas: the four nearest cells,
// each by how open it is. A wall's cells hold the wall's own motion and no gas, and gas never
// comes out of a wall: next to a wall that draws back (a record shrinking) the gas there
// stretches to fill the room, keeping its own flow and thickness.
fn sim_sharp(t: texture_2d<f32>, solid: texture_2d<f32>, p: vec2<f32>, keep: f32) -> vec4<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = sim_far(t, i, keep);
    let b = sim_far(t, i + SIM_X, keep);
    let c = sim_far(t, i + SIM_Y, keep);
    let d = sim_far(t, i + SIM_X + SIM_Y, keep);
    let open = sim_open_then(solid, i, f);
    if (min(min(open.x, open.y), min(open.z, open.w)) < 1.0) {
        let w = sim_near(open, f);
        return a * w.x + b * w.y + c * w.z + d * w.w;
    }
    return sim_cubic(t, i, f, array<vec4<f32>, 4>(a, b, c, d), keep);
}
// That cubic at `f` of the way from cell `i`, its four nearest cells already read (`near`: the cell, the
// next along x, the next along y, the one across).
fn sim_cubic(t: texture_2d<f32>, i: vec2<i32>, f: vec2<f32>, near: array<vec4<f32>, 4>, keep: f32) -> vec4<f32> {
    let wx = sim_cr(f.x);
    let wy = sim_cr(f.y);
    let a = near[0];
    let b = near[1];
    let c = near[2];
    let d = near[3];
    let above = wx.x * sim_far(t, i + vec2<i32>(-1, -1), keep) + wx.y * sim_far(t, i - SIM_Y, keep)
        + wx.z * sim_far(t, i + vec2<i32>(1, -1), keep) + wx.w * sim_far(t, i + vec2<i32>(2, -1), keep);
    let here = wx.x * sim_far(t, i - SIM_X, keep) + wx.y * a + wx.z * b
        + wx.w * sim_far(t, i + vec2<i32>(2, 0), keep);
    let next = wx.x * sim_far(t, i + vec2<i32>(-1, 1), keep) + wx.y * c + wx.z * d
        + wx.w * sim_far(t, i + vec2<i32>(2, 1), keep);
    let below = wx.x * sim_far(t, i + vec2<i32>(-1, 2), keep) + wx.y * sim_far(t, i + vec2<i32>(0, 2), keep)
        + wx.z * sim_far(t, i + vec2<i32>(1, 2), keep) + wx.w * sim_far(t, i + vec2<i32>(2, 2), keep);
    let sum = wy.x * above + wy.y * here + wy.z * next + wy.w * below;
    return clamp(sum, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
}
// How open (not solid) the four cells round a point are: the cell at `i`, the next along x, the
// next along y, and the one across.
fn sim_open(solid: texture_2d<f32>, i: vec2<i32>, f: vec2<f32>) -> vec4<f32> {
    return 1.0 - vec4<f32>(
        sim_far(solid, i, 0.0).z,
        sim_far(solid, i + vec2<i32>(1, 0), 0.0).z,
        sim_far(solid, i + vec2<i32>(0, 1), 0.0).z,
        sim_far(solid, i + vec2<i32>(1, 1), 0.0).z,
    );
}
// Whether the fluid follows the body closely (a frozen gas, `Effects::follows`).
fn sim_follows() -> bool {
    return u_sim.k13.x > 0.5;
}
// How open those cells were for what the flow carries now. Where the fluid follows the body, they count
// as they were where the body stood before the step, whole cells in or out: what the cells it has just
// covered hold is read and flows on round it. (Read as the body stands now, each step lost the layer of
// gas next to it.)
fn sim_open_then(solid: texture_2d<f32>, i: vec2<i32>, f: vec2<f32>) -> vec4<f32> {
    if (!sim_follows()) {
        return sim_open(solid, i, f);
    }
    // (One call in a loop: the app's source is long, and is compiled once for each.)
    var open = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        open[k] = sim_was_open(solid, i + vec2<i32>(k & 1, k >> 1));
    }
    return open;
}
fn sim_was_open(solid: texture_2d<f32>, c: vec2<i32>) -> f32 {
    let went = u_sim.k3.zw * u_sim.grid.z;
    if (all(went == vec2<f32>(0.0))) {
        return 1.0 - step(0.5, sim_far(solid, c, 0.0).z);
    }
    return 1.0 - step(0.5, gas_source(sim_place(vec2<f32>(c) + 0.5).p + u_sim.k12.zw + went).w);
}
// Where what flowed from `came` was: a place in the body as it stood is where it comes out of it, so
// what closes behind the body is the fluid beside it. (Nothing was in the body: it left holes.)
const SIM_OUT_MOST = 12;
fn sim_outside(solid: texture_2d<f32>, came: vec2<f32>) -> vec2<f32> {
    let went = u_sim.k3.zw * u_sim.grid.z;
    if (!sim_follows() || all(went == vec2<f32>(0.0))) {
        return came;
    }
    let at = sim_place(came);
    let out = sim_cells(at, at.p - (u_sim.k5.xy - went));
    let way = out / max(length(out), 1e-6);
    var p = came;
    for (var k = 0; k < SIM_OUT_MOST; k++) {
        if (sim_was_open(solid, vec2<i32>(floor(p))) > 0.5) {
            break;
        }
        p += way;
    }
    return p;
}
// How much of what a cell carries stays in it, `z` of it solid.
fn sim_holds(z: f32) -> f32 {
    return select(1.0 - z, 1.0 - step(0.5, z), sim_follows());
}
// The four cells' shares of a straight-line read at fraction `f` (the cell, the next along x,
// the next along y, the one across).
fn sim_shares(f: vec2<f32>) -> vec4<f32> {
    let g = 1.0 - f;
    return vec4<f32>(g.x * g.y, f.x * g.y, g.x * f.y, f.x * f.y);
}
// The four cells' shares of a straight-line read at fraction `f`, each by how open it is: only
// the gas is read. All wall: the plain shares (the wall's own).
fn sim_near(open: vec4<f32>, f: vec2<f32>) -> vec4<f32> {
    let plain = sim_shares(f);
    let w = plain * open;
    let all = w.x + w.y + w.z + w.w;
    if (all < 1e-4) {
        return plain;
    }
    return w / all;
}
// Where the flow at `p` came from `dt` ago, traced back in hops of at most a cell (fast gas takes
// more hops, up to 8), so it never jumps over a wall or a swirl. `t`: the velocity, `v` the
// flow at `p` (design units a second).
fn sim_back(t: texture_2d<f32>, p: vec2<f32>, v: vec2<f32>, dt: f32) -> vec2<f32> {
    if (sim_follows()) {
        return sim_back_by(t, p, v, dt);
    }
    var w = sim_glide(p, v);
    let hops = clamp(ceil(length(w) * dt), 1.0, 8.0);
    let h = dt / hops;
    var at = p;
    for (var i = 0; i < 8; i++) {
        if (f32(i) >= hops) {
            break;
        }
        at -= h * w;
        // (The last hop's end is where it came from: no flow is read there.)
        if (f32(i + 1) < hops) {
            w = sim_glide(at, sim_at(t, at, sim_fall(2.0)).xy);
        }
    }
    return at;
}
// The same where the fluid follows the body: the flow round it goes along with it, so at each moment
// before the step's end it was what it is now that much further back. However far the body went in the
// step, the fluid parts before it, goes round it and closes behind it.
const SIM_HOPS_MOST = 32;
fn sim_back_by(t: texture_2d<f32>, p: vec2<f32>, v: vec2<f32>, dt: f32) -> vec2<f32> {
    let body = sim_glide(p, u_sim.k3.zw);
    let hops = clamp(ceil(max(length(body), length(sim_glide(p, v))) * dt), 1.0, f32(SIM_HOPS_MOST));
    let h = dt / hops;
    // (Two looks a hop, at its start and by the flow half-way through it, with one call in the loop: two
    // took a software graphics card 19 s to compile, in each of three passes.)
    var at = p;
    var half = vec2<f32>(0.0);
    for (var i = 0; i < 2 * i32(hops); i++) {
        let w = sim_glide(at, sim_at(t, at + body * h * f32(i / 2) + half, sim_fall(2.0)).xy);
        if (i % 2 == 0) {
            half = 0.5 * h * (body - w);
        } else {
            at -= h * w;
            half = vec2<f32>(0.0);
        }
    }
    return at;
}
const SIM_X = vec2<i32>(1, 0);
const SIM_Y = vec2<i32>(0, 1);

// The spin `by` cells along `along` from cell `c`, averaged over a whirl `2 h` cells wide
// (`sim_whirl_x` and `sim_whirl_y` averaged it once a step; 0: the cell's own). c: that average.
fn sim_whirl(c: vec2<i32>, along: vec2<i32>, by: f32, h: f32) -> f32 {
    let lo = floor(by);
    let i = c + along * i32(lo);
    if (h <= 0.0) {
        return sim_ld(t_c, i).x;
    }
    return mix(sim_far(t_c, i, 0.0).x, sim_far(t_c, i + along, 0.0).x, by - lo);
}

// Channel `ch` of grid a, averaged over `2 r` cells along `along` (r half the swirl size), in at
// most SIM_BLUR_TAPS reads each between two cells: the spin averaged across x and then
// down y. Averaged once a step here, wide whirls cost what narrow ones do. (Read again round every
// point the force pass looked at, it took a hundred reads a cell, and 16 cells was the most.)
const SIM_BLUR_TAPS = 17;
fn sim_blur(pos: vec4<f32>, along: vec2<i32>, ch: i32) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let r = 0.5 * max(u_sim.k5.w - 1.0, 0.0);
    if (r <= 0.0) {
        return vec4<f32>(sim_ld(t_a, c)[ch], 0.0, 0.0, 0.0);
    }
    let taps = min(2 * i32(ceil(r)) + 1, SIM_BLUR_TAPS);
    var sum = 0.0;
    // The two cells a read lies between: the last read's, where they are the same ones.
    var at = -SIM_BLUR_TAPS * SIM_BLUR_TAPS;
    var a = 0.0;
    var b = 0.0;
    for (var k = 0; k < taps; k++) {
        let s = -r + 2.0 * r * f32(k) / f32(taps - 1);
        let lo = i32(floor(s));
        if (lo != at) {
            if (lo == at + 1) {
                a = b;
            } else {
                a = sim_ld(t_a, c + along * lo)[ch];
            }
            b = sim_ld(t_a, c + along * (lo + 1))[ch];
            at = lo;
        }
        sum += mix(a, b, s - f32(lo));
    }
    return vec4<f32>(sum / f32(taps), 0.0, 0.0, 0.0);
}
// a: the spin (x).
fn sim_whirl_x(pos: vec4<f32>) -> vec4<f32> {
    return sim_blur(pos, SIM_X, 0);
}
// a: the spin averaged across x, c: what the small eddies took (`sim_taken`), handed on beside it
// (y) for the forces.
fn sim_whirl_y(pos: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(sim_blur(pos, SIM_Y, 0).x, sim_ld(t_c, vec2<i32>(floor(pos.xy))).x, 0.0, 0.0);
}

// A number in −1..1 from three (a hash: Jarzynski and Olano's PCG).
fn sim_hash(p: vec3<u32>) -> f32 {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    return f32(v.x >> 8u) / 8388607.5 - 1.0;
}
// Value noise at `q` (lattice units): the hashes at the lattice's corners, blended by a quintic
// so its slope runs on smoothly across the lattice's lines (straight-line blending kinks there,
// and its curl jumped along straight lines through the liquid).
fn sim_noise(q: vec2<f32>, seed: u32) -> f32 {
    let i = floor(q);
    let t = q - i;
    let f = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let b = vec2<u32>(vec2<i32>(i) + vec2<i32>(1 << 20));
    let a = mix(sim_hash(vec3<u32>(b, seed)), sim_hash(vec3<u32>(b + vec2<u32>(1u, 0u), seed)), f.x);
    let d = mix(sim_hash(vec3<u32>(b + vec2<u32>(0u, 1u), seed)), sim_hash(vec3<u32>(b + vec2<u32>(1u, 1u), seed)), f.x);
    return mix(a, d, f.y);
}
// The noise's curl at `q` (lattice units), over a cell `h` lattice units wide, one dice's.
fn sim_noise_curl(q: vec2<f32>, h: f32, seed: u32) -> vec2<f32> {
    let dx = sim_noise(q + vec2<f32>(h, 0.0), seed) - sim_noise(q - vec2<f32>(h, 0.0), seed);
    let dy = sim_noise(q + vec2<f32>(0.0, h), seed) - sim_noise(q - vec2<f32>(0.0, h), seed);
    return vec2<f32>(dy, -dx);
}
// Stochastic backscatter: what the eddies too small for the grid give back to it. They took
// energy from the flow last step (½ |v|² a cell, `sim_thick_add`); a share `k8.w` of that comes
// back as a push free of divergence: the curl of a noise `k9.x` cells across that drifts on
// smoothly in time (from one dice to the next over SCATTER_TIME, `k9.z` of the way), so the
// small swirls keep their way a while as real eddies do. A push that keeps its way gives energy
// at its strength squared times how long it keeps it, so it is that much weaker per step
// (√(dt / SCATTER_TIME), `k9.w`): it gives back the share of what was taken, no more. How much
// was taken is read over the cell and its eight neighbours: one cell's own take jumps from cell
// to cell, and so did the push. Along the grid's own axes.
fn sim_backscatter(pos: vec4<f32>) -> vec2<f32> {
    if (u_sim.k8.w <= 0.0 || u_sim.k8.z <= 0.0) {
        return vec2<f32>(0.0);
    }
    let c = vec2<i32>(floor(pos.xy));
    var taken = 0.0;
    for (var j = -1; j <= 1; j += 1) {
        for (var i = -1; i <= 1; i += 1) {
            let n = sim_ld(t_a, c + vec2<i32>(i, j));
            var took = n.w;
            if (u_sim.k10.y > 0.5) {
                took = sim_ld(t_c, c + vec2<i32>(i, j)).y;
            }
            taken += max(took, 0.0) * (1.0 - step(0.5, n.z));
        }
    }
    let kick = sqrt(u_sim.k8.w * taken / 9.0 * u_sim.k9.w);
    let l = u_sim.k9.x;
    let q = pos.xy / l;
    let h = 0.5 / l;
    let seed = u32(u_sim.k9.y);
    let f = u_sim.k9.z;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    // Two noises blended, each even and on its own: so the blend's strength stays even.
    let curl = sim_noise_curl(q, h, seed) * (1.0 - w) + sim_noise_curl(q, h, seed + 1u) * w;
    let even = sqrt((1.0 - w) * (1.0 - w) + w * w);
    // Quintic value noise of hashes even in −1..1 has a mean squared slope of 1.51 a lattice
    // unit: so its curl, over cells, is of unit strength on average.
    return curl * l / (sqrt(1.51) * even) * kick;
}

// Drag, eddies kept spinning, the app's sources and forces, the gas rising, and grip along walls.
// a: velocity, b: the spin and the gas, c: the spin averaged over the whirls' width (and the eddies' take).
//
// What is poured at `p`: what the app's source pours (`gas_source`) and what leaves the body's rim.
fn sim_source(p: vec2<f32>) -> vec4<f32> {
    var s = gas_source(p);
    // (In a frame stepped in parts the app's solid is where the frame ends; the body isn't there yet.)
    if (any(u_sim.k12.zw != vec2<f32>(0.0))) {
        s.w = gas_source(p + u_sim.k12.zw).w;
    }
    return s + vec4<f32>(sim_rim(p), 0.0);
}
// How the last step's pressure pushed the flow at open cell `c`, design units a second (`sim_project`,
// for an evenly packed gas): its slope between the cell's neighbours, a wall's or one past the edge
// as the cell itself. `solid`: how solid the next cells are, along x, back along x, along y and back.
fn sim_last_push(c: vec2<i32>, solid: vec4<f32>) -> vec2<f32> {
    let own = sim_ld(t_push, c).x;
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    var q = vec4<f32>(own);
    for (var k = 0; k < 4; k++) {
        let n = c + sides[k];
        if (sim_inside(n) && solid[k] < 0.5) {
            q[k] = sim_ld(t_push, n).x;
        }
    }
    let at = sim_place(vec2<f32>(c) + 0.5);
    return ((q.y - q.x) * at.ex + (q.w - q.z) * at.ey) / (2.0 * at.size);
}
// How little the spin grows across a whirl, a share of itself, for swirl's push to fade there.
const SIM_WHIRL_FADE: f32 = 0.5;
// Eddies are kept spinning (vorticity confinement) with at most `share` of the energy the carry's
// smoothing took from this cell: they last, and the gas never gains energy it wasn't given.
// (Drag's is the gas's own friction, gone for good: a hard push dies away.)
fn sim_force(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let dt = u_sim.grid.z;
    let at = sim_place(pos.xy);
    let src = sim_source(at.p);
    let solid = clamp(src.w, 0.0, 1.0);
    let wall_v = sim_solid_v(pos.xy);
    if (solid >= 1.0) {
        return vec4<f32>(wall_v, 1.0, 0.0);
    }
    let here = sim_ld(t_a, c);
    let spun = sim_ld(t_b, c).xy;
    // Drag (`sim_dragged`), and the small swirls the eddies give back (`sim_backscatter`).
    var v = sim_dragged(here.xy, c);
    if (here.z <= 0.0) {
        let back = sim_backscatter(pos);
        v += back.x * at.ex + back.y * at.ey;
    }
    let lost = here.w;

    if (u_sim.k.x > 0.0) {
        // Which way the spin grows over whirls `k5.w` cells wide: the spin averaged over that width
        // (each cell's own at 1, the finest).
        let h = 0.5 * max(u_sim.k5.w - 1.0, 0.0);
        let by = max(h, 1.0);
        let grad = vec2<f32>(
            abs(sim_whirl(c, SIM_X, by, h)) - abs(sim_whirl(c, SIM_X, -by, h)),
            abs(sim_whirl(c, SIM_Y, by, h)) - abs(sim_whirl(c, SIM_Y, -by, h)),
        ) * 0.5;
        // The whirl's way round, from the spin averaged over its width; its strength, the cell's own.
        // (The average itself was weak wherever swirls of both ways shared the width: a wide Swirl
        // size only weakened the push and hardly made bigger rolls.)
        let spin = sign(sim_ld(t_c, c).x) * abs(spun.x);
        // Where the spin is as strong either side (the middle of a whirl, or of a stream's edge) there
        // is no way to push: the push fades out toward it, over where the spin grows by less than
        // SIM_WHIRL_FADE of itself. (At its full length right up to there, it turned about from one cell
        // to the next, and tore the edges of a gas's curls into teeth the size of a cell.)
        let soft = SIM_WHIRL_FADE * spun.x;
        let n = grad / sqrt(dot(grad, grad) + soft * soft + 1e-10);
        let turn = dt * u_sim.k.x * vec2<f32>(n.y, -n.x) * spin * at.size;
        let dv = turn.x * at.ex + turn.y * at.ey;
        // The most of `dv` that keeps the energy gained within the allowance:
        // 2 v·dv s + |dv|² s² <= allowed.
        let allowed = u_sim.k.w * lost;
        let cross = dot(v, dv);
        let own = dot(dv, dv);
        var much = 1.0;
        if (2.0 * cross + own > allowed) {
            much = clamp((sqrt(max(cross * cross + own * allowed, 0.0)) - cross) / max(own, 1e-12), 0.0, 1.0);
        }
        v += dv * much;
    }

    // Gas rises along the grid's y, or the way the app says (gravity's).
    let way = select(at.ey, u_sim.k6.xy, u_sim.k6.z > 0.5);
    // A liquid's pull tilts its level (`sim_tilted`) instead: it goes in with the pressure's push.
    let lift = select(u_sim.k2.w * spun.y * way, vec2<f32>(0.0), sim_lift_tilts());
    // A gas's sources push half before it is carried and half after (`sim_advect`), and the pressure
    // that answers them half before too (the last step's): so the flow it is carried by is the one
    // halfway through the step, neither the one before the push nor the one after. (All pushed
    // before, and not yet answered, a jet ran together at its foot: the gas heaped up there and
    // left in knots, one a step, the thicker the longer the step.)
    v += dt * ((1.0 - u_sim.k12.x) * src.yz + lift);
    // How solid the next cells were.
    var round = vec4<f32>(0.0);
    if (u_sim.k12.y > 0.0 || u_sim.k2.z > 0.0) {
        round = vec4<f32>(sim_ld(t_a, c + SIM_X).z, sim_ld(t_a, c - SIM_X).z,
            sim_ld(t_a, c + SIM_Y).z, sim_ld(t_a, c - SIM_Y).z);
    }
    if (u_sim.k12.y > 0.0 && here.z < 0.5) {
        v += u_sim.k12.y * sim_last_push(c, round);
    }
    // Flow along a wall is held to the wall's own motion (a still wall slows it, a spinning one
    // drags it round).
    // (How near a wall the cell is: its neighbours' most solid.)
    let near = max(max(round.x, round.y), max(round.z, round.w));
    v = mix(wall_v, v, exp(-u_sim.k2.z * dt * near));
    return vec4<f32>(mix(v, wall_v, solid), solid, 0.0);
}

// How many times harder the floor holds a flow `v` than it holds a plain fluid: the layer is
// sheared through its depth, 3 |v| / depth at the floor, and a fluid that thickens or thins when
// sheared does so by that (as its viscosity does, `sim_thick_by`). 1 for a plain fluid.
fn sim_held_by(v: vec2<f32>) -> f32 {
    let shear = u_sim.k8.y * u_sim.k8.x * length(v);
    return pow(1.0 + shear * shear, 0.5 * (u_sim.k7.z - 1.0));
}

// The flow `v` after the step's drag, where the forces take it: a layer on a floor, the floor's
// hold as the layer's shear has it (`sim_held_by`), taken for the end of the step; with no floor
// the plain drag, unless the flow has viscosity (then both are friction solved together at the
// end of the step, `sim_thick_set`).
//
// Over a raised floor (`sim_floor`) the water is thinner, and a layer's floor holds it as one
// over its depth squared: thin water squeezes in only where the pressure pushes it hard. A
// thicker fluid (`gas_thickness`) is held harder, as its viscosity is (a layer's floor drag is
// 3 ν / d²).
fn sim_dragged(v: vec2<f32>, c: vec2<i32>) -> vec2<f32> {
    let dt = u_sim.grid.z;
    if (u_sim.k8.x > 0.0) {
        let thin = max(1.0 - sim_floor(c), 0.01);
        let drag = u_sim.k.z * gas_thickness(c);
        return v / (1.0 + drag * sim_held_by(v) / (thin * thin) * dt);
    }
    if (u_sim.k7.w < 0.5) {
        return v * exp(-u_sim.k.z * gas_thickness(c) * dt);
    }
    return v;
}

// The flow carried along itself, sharp: read where it came from through a cubic over the 4 × 4
// cells there (`sim_sharp`), which keeps eddies a few cells across. (Measured on eddies 6 cells
// across, engine 0.27: a corrected carry, MacCormack's, and a midpoint trace each kept within a
// hundredth of the same energy, and the correction with a wider limit grew it; so the carry is
// left as it is. What does wear a fast small eddy down is carrying and pressing in turn, once
// each a step: an eddy turning a quarter of a radian a step loses about 2 % of its energy a
// step.) What the carry smoothed away (the energy at the point it came from, less the energy
// that arrived) is kept for the next step's swirl. The rest of the sources' push goes in here
// (`sim_force`). a: velocity.
fn sim_advect(pos: vec4<f32>) -> vec4<f32> {
    let here = sim_ld(t_a, vec2<i32>(floor(pos.xy)));
    if (here.z >= 1.0) {
        return vec4<f32>(sim_solid_v(pos.xy), here.z, 0.0);
    }
    let came = sim_back(t_a, pos.xy, here.xy, u_sim.grid.z);
    let q = came - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    // The four cells round there: their flow, how open they are and their energy, each from one read
    // (the rest as `sim_sharp`).
    let keep = sim_fall(2.0);
    let a = sim_far(t_a, i, keep);
    let b = sim_far(t_a, i + SIM_X, keep);
    let c = sim_far(t_a, i + SIM_Y, keep);
    let d = sim_far(t_a, i + SIM_X + SIM_Y, keep);
    // (Past a ring's outer edge it is open, whatever the edge cell is.)
    let solid = vec4<f32>(a.z, b.z, c.z, d.z)
        * select(vec4<f32>(1.0), vec4<f32>(0.0), vec4<i32>(i.y, i.y, i.y + 1, i.y + 1) >= vec4<i32>(sim_n().y));
    var open = 1.0 - solid;
    let w = sim_near(open, f);
    if (sim_follows()) {
        open = sim_open_then(t_a, i, f);
    }
    var v = vec2<f32>(0.0);
    if (min(min(open.x, open.y), min(open.z, open.w)) < 1.0) {
        let n = sim_near(open, f);
        v = (a * n.x + b * n.y + c * n.z + d * n.w).xy;
    } else {
        v = sim_cubic(t_a, i, f, array<vec4<f32>, 4>(a, b, c, d), keep).xy;
    }
    // The energy where it came from, read the same way as the flow (each cell's own, the gas's
    // only).
    let e = w.x * dot(a.xy, a.xy) + w.y * dot(b.xy, b.xy) + w.z * dot(c.xy, c.xy) + w.w * dot(d.xy, d.xy);
    let lost = max(e - dot(v, v), 0.0);
    var moved = v;
    if (u_sim.k12.x > 0.0) {
        moved += u_sim.k12.x * u_sim.grid.z * sim_source(sim_place(pos.xy).p).yz;
    }
    if (here.z > 0.0) {
        moved = mix(moved, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(moved, here.z, lost);
}
// Friction: the flow's viscosity (its neighbours drag it alike) and the drag of what it lies on,
// solved together for the end of the step (implicitly, so a thick liquid is as thick as it is
// whatever the step and the cells: an explicit step holds only ν dt / h² under a quarter):
// (1 + drag dt) v − dt ∇·(ν ∇v) = v*, v* the flow as carried. It is solved for the change
// δ = v − v*, which is nothing in a wall (a wall moves as it moves), on the grid and on the
// pressure solve's coarser grids (a multigrid cycle, as the pressure's: what a thick liquid drags
// along spans many cells).

// The drag the friction solve takes: all of it, but for a layer on a floor, whose drag the forces
// take (`sim_force`).
fn sim_solved_drag() -> f32 {
    return select(u_sim.k.z, 0.0, u_sim.k8.x > 0.0);
}

// How thick the flow is in each cell, as ν dt / h²: a power-law fluid (Carreau), the viscosity
// times (1 + (τ × shear rate)²)^((n − 1) / 2), τ its time (`k8.y`), so it thins (n below 1) or
// thickens (above) where stirred hard and is plain where still; and the eddies too small for the
// grid (a layer's 3D eddies, as big as it is deep), which mix it as an eddy viscosity of `k8.z`
// × its speed (Elder's). The shear is the flow's own
// across the grid and, for a layer on a floor, the shear through its depth too (3 |v| / depth at
// the floor). a: velocity (as carried).
fn sim_thick_by(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let size = sim_place(pos.xy).size;
    let nu = sim_nu(c, size);
    return vec4<f32>((nu.x + nu.y) * u_sim.grid.z / (size * size), 0.0, 0.0, 0.0);
}
// Cell `c`'s viscosity, the fluid's own (x) and its small eddies' (y), design units² a second,
// from the flow in `t_a`.
fn sim_nu(c: vec2<i32>, size: f32) -> vec2<f32> {
    let here = sim_ld(t_a, c).xy;
    let gx = (sim_vel(t_a, c + SIM_X, here) - sim_vel(t_a, c - SIM_X, here)) / (2.0 * size);
    let gy = (sim_vel(t_a, c + SIM_Y, here) - sim_vel(t_a, c - SIM_Y, here)) / (2.0 * size);
    let shear2 = 2.0 * (gx.x * gx.x + gy.y * gy.y) + (gx.y + gy.x) * (gx.y + gy.x);
    let deep = u_sim.k8.x * u_sim.k8.x * dot(here, here);
    let own = u_sim.k4.w * gas_thickness(c)
        * pow(1.0 + u_sim.k8.y * u_sim.k8.y * (shear2 + deep), 0.5 * (u_sim.k7.z - 1.0));
    return vec2<f32>(own, u_sim.k8.z * length(here));
}
// What the solve starts from: what friction would change in a step taken explicitly (x, y), how
// thick the cell is (z, `sim_thick_by`) and how open (w: 0 a wall). a: velocity (as carried),
// b: how thick.
fn sim_thick_set(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let k = sim_ld(t_b, c).x;
    var change = -sim_solved_drag() * u_sim.grid.z * here.xy;
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    for (var s = 0; s < 4; s++) {
        let next = c + sides[s];
        change += 0.5 * (k + sim_ld(t_b, next).x) * (sim_vel(t_a, next, here.xy) - here.xy);
    }
    let open = 1.0 - step(0.5, here.z);
    return vec4<f32>(change * open, k, open);
}
// What cell `c`'s four neighbours ask of its change, each by how thick the side between them is,
// and the sides' sum: a wall's change is none; past an open edge nothing drags. a: the change,
// b: its aux (`sim_thick_set`'s, or a coarser grid's).
fn sim_thick_round(c: vec2<i32>, k: f32) -> vec3<f32> {
    let n = sim_size(t_a);
    var sum = vec3<f32>(0.0);
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    for (var s = 0; s < 4; s++) {
        let next = c + sides[s];
        if (!sim_in(next, n)) {
            continue;
        }
        let aux = sim_cell(t_b, next);
        let side = 0.5 * (k + aux.z);
        sum += vec3<f32>(side * aux.w * sim_cell(t_a, next).xy, side);
    }
    return sum;
}
// Half a sweep of the change (as `sim_sweep`), on the grid or a coarser one. a: the change,
// b: its aux.
fn sim_thick_sweep(pos: vec4<f32>, colour: i32) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = textureLoad(t_a, c, 0).xy;
    let aux = textureLoad(t_b, c, 0);
    if (aux.w < 0.5) {
        return vec4<f32>(0.0);
    }
    if (((c.x + c.y) & 1) != colour) {
        return vec4<f32>(here, 0.0, 0.0);
    }
    let round = sim_thick_round(c, aux.z);
    let settled = (aux.xy + round.xy) / (1.0 + sim_solved_drag() * u_sim.grid.z + round.z);
    return vec4<f32>(settled, 0.0, 0.0);
}
fn sim_thick_red(pos: vec4<f32>) -> vec4<f32> {
    return sim_thick_sweep(pos, 0);
}
fn sim_thick_black(pos: vec4<f32>) -> vec4<f32> {
    return sim_thick_sweep(pos, 1);
}
// What the change leaves unsettled in cell `c` (none in a wall, none past the grid). a: the
// change, b: its aux.
fn sim_thick_left(c: vec2<i32>) -> vec2<f32> {
    let aux = sim_cell(t_b, c);
    if (aux.w < 0.5) {
        return vec2<f32>(0.0);
    }
    let round = sim_thick_round(c, aux.z);
    return aux.xy + round.xy - (1.0 + sim_solved_drag() * u_sim.grid.z + round.z) * sim_cell(t_a, c).xy;
}
// The next coarser grid's aux: what its finer cells (the four from `2 c` on, as many as the
// finer grid has) left unsettled, their mean; how thick, their mean over 4 (the coarser cell is
// twice as big); and open only if all of it is: a coarser cell half wall, counted as liquid, asks
// for a change beside the wall the finer grid can't make, and a thick liquid's coarser answer
// there overshot, more each cycle, until the flow beside the walls ran away. a: the finer
// change, b: its aux.
fn sim_thick_rest(pos: vec4<f32>) -> vec4<f32> {
    let big = vec2<i32>(floor(pos.xy));
    let n = sim_size(t_a);
    var left = vec2<f32>(0.0);
    var thick = 0.0;
    var open = 0.0;
    var cells = 0.0;
    for (var k = 0; k < 4; k++) {
        let c = 2 * big + vec2<i32>(k & 1, k >> 1u);
        if (!sim_in(c, n)) {
            continue;
        }
        let aux = sim_cell(t_b, c);
        left += sim_thick_left(c);
        thick += aux.z;
        open += aux.w;
        cells += 1.0;
    }
    let all = max(cells, 1.0);
    return vec4<f32>(left / all, 0.25 * thick / all, step(0.999, open / all));
}
// The coarser grid's answer added to the change, read straight-line between its cells (a wall's
// is none; past the grid, the nearest cells stand for it). a: the change, b: the coarser
// change, c: the change's aux.
fn sim_thick_lift(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = textureLoad(t_a, c, 0).xy;
    if (textureLoad(t_c, c, 0).w < 0.5) {
        return vec4<f32>(0.0);
    }
    let q = pos.xy * 0.5 - 0.5;
    let i = vec2<i32>(floor(q));
    let w = sim_shares(q - floor(q));
    let n = sim_size(t_b);
    var sum = vec2<f32>(0.0);
    var all = 0.0;
    for (var k = 0; k < 4; k++) {
        let at = i + vec2<i32>(k & 1, k >> 1u);
        if (sim_in(at, n)) {
            sum += w[k] * sim_cell(t_b, at).xy;
            all += w[k];
        }
    }
    return vec4<f32>(here + sum / max(all, 1e-4), 0.0, 0.0);
}
// The flow with friction's change. a: velocity (as carried), b: the change.
// With backscatter (`k8.w`), what the small eddies took from the cell this step (w: their share
// of the energy friction took, ½ |v|² before less after) is kept for the next step's forces
// (`sim_backscatter`); else, and where Swirl is on too (`k10.y`: the eddies' take is then kept in
// a grid of its own, `sim_taken`), w stays what the carry smoothed away, which is Swirl's to
// put back.
fn sim_thick_add(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    var v = here.xy + sim_ld(t_b, c).xy;
    var w = here.w;
    if (u_sim.k8.w > 0.0 && u_sim.k8.z > 0.0 && u_sim.k10.y < 0.5) {
        w = sim_eddies_took(c, sim_place(pos.xy).size, here, v);
    }
    if (here.z > 0.0) {
        v = mix(v, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(v, here.z, w);
}

// Friction whole in one pass, for a fluid as thick everywhere and so thin that one sweep settles it (a
// gas's: no eddies, no shear of its own in its viscosity): what `sim_thick_by`, `sim_thick_set`, a red
// and a black half and `sim_thick_add` make of it, worked out from the flow alone. A red cell takes what
// its four neighbours ask of it; a black one what its red neighbours, so settled, do. (In five passes,
// each wrote a grid the next read back: an eighth of all a step moved to memory and back.) a: velocity
// (as carried).
//
// What friction asks of cell `c`, with the flow of it and of the cells round it (along x, back along x,
// along y and back): the change a step taken explicitly would make (x, y; a wall's none) and how much
// its neighbours hold it (z).
fn sim_thin_asked(c: vec2<i32>, here: vec4<f32>, round: array<vec4<f32>, 4>) -> vec3<f32> {
    let asked = vec3<f32>(-sim_solved_drag() * u_sim.grid.z * here.xy, 0.0)
        + sim_thin_side(c, c + SIM_X, here.xy, round[0]) + sim_thin_side(c, c - SIM_X, here.xy, round[1])
        + sim_thin_side(c, c + SIM_Y, here.xy, round[2]) + sim_thin_side(c, c - SIM_Y, here.xy, round[3]);
    return vec3<f32>(asked.xy * (1.0 - step(0.5, here.z)), asked.z);
}
// What neighbour `next` (its flow `v`) asks of cell `c`, which flows at `own`, and how hard it holds it.
fn sim_thin_side(c: vec2<i32>, next: vec2<i32>, own: vec2<f32>, v: vec4<f32>) -> vec3<f32> {
    if (!sim_inside(next)) {
        return vec3<f32>(0.0);
    }
    let side = 0.5 * (sim_thin_at(c) + sim_thin_at(next));
    return vec3<f32>(side * (sim_vel_of(next, own, v) - own), side);
}
// How thick the fluid is in cell `c`, as ν dt / h² (`sim_thick_by`).
fn sim_thin_at(c: vec2<i32>) -> f32 {
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    return u_sim.k4.w * u_sim.grid.z / (size * size);
}
// What red cell `c`'s change, settled, asks of the black one beside it (none of a black one: across the
// seam of a ring of an odd number of cells), with how thick side `side` between them is.
fn sim_thin_red(c: vec2<i32>, here: vec4<f32>, round: array<vec4<f32>, 4>, to: vec2<i32>) -> vec2<f32> {
    let own = sim_wrap(c);
    if (!sim_inside(c) || ((own.x + own.y) & 1) != 0) {
        return vec2<f32>(0.0);
    }
    let asked = sim_thin_asked(c, here, round);
    let side = 0.5 * (sim_thin_at(c) + sim_thin_at(to));
    return side * asked.xy / (1.0 + sim_solved_drag() * u_sim.grid.z + asked.z);
}
fn sim_thin(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    if (here.z >= 1.0) {
        return vec4<f32>(sim_solid_v(pos.xy), here.z, here.w);
    }
    let r = sim_ld(t_a, c + SIM_X);
    let l = sim_ld(t_a, c - SIM_X);
    let u = sim_ld(t_a, c + SIM_Y);
    let d = sim_ld(t_a, c - SIM_Y);
    let asked = sim_thin_asked(c, here, array<vec4<f32>, 4>(r, l, u, d));
    var change = asked.xy;
    if (((c.x + c.y) & 1) == 1 && here.z < 0.5) {
        let ru = sim_ld(t_a, c + SIM_X + SIM_Y);
        let rd = sim_ld(t_a, c + SIM_X - SIM_Y);
        let lu = sim_ld(t_a, c - SIM_X + SIM_Y);
        let ld = sim_ld(t_a, c - SIM_X - SIM_Y);
        let rr = sim_ld(t_a, c + 2 * SIM_X);
        let ll = sim_ld(t_a, c - 2 * SIM_X);
        let uu = sim_ld(t_a, c + 2 * SIM_Y);
        let dd = sim_ld(t_a, c - 2 * SIM_Y);
        change += sim_thin_red(c + SIM_X, r, array<vec4<f32>, 4>(rr, here, ru, rd), c)
            + sim_thin_red(c - SIM_X, l, array<vec4<f32>, 4>(here, ll, lu, ld), c)
            + sim_thin_red(c + SIM_Y, u, array<vec4<f32>, 4>(ru, lu, uu, here), c)
            + sim_thin_red(c - SIM_Y, d, array<vec4<f32>, 4>(rd, ld, here, dd), c);
    }
    var v = here.xy + change / (1.0 + sim_solved_drag() * u_sim.grid.z + asked.z);
    if (here.z > 0.0) {
        v = mix(v, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(v, here.z, here.w);
}

// What the small eddies took from cell `c` in friction, which left its flow `here` (z: solid) at
// `v`: their share of the energy it lost. a: velocity (as carried).
fn sim_eddies_took(c: vec2<i32>, size: f32, here: vec4<f32>, v: vec2<f32>) -> f32 {
    let nu = sim_nu(c, size);
    let share = nu.y / max(nu.x + nu.y, 1e-12);
    return max(0.5 * (dot(here.xy, here.xy) - dot(v, v)), 0.0) * share * (1.0 - step(0.5, here.z));
}
// That, in a grid of its own (Swirl and Backscatter both on). a: velocity (as carried), b: the
// change.
fn sim_taken(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let v = here.xy + sim_ld(t_b, c).xy;
    return vec4<f32>(sim_eddies_took(c, sim_place(pos.xy).size, here, v), 0.0, 0.0, 0.0);
}

// A neighbour's velocity: the wall's own in a wall, the cell's own past the edge (gas leaves
// freely).
fn sim_vel(t: texture_2d<f32>, c: vec2<i32>, own: vec2<f32>) -> vec2<f32> {
    return sim_vel_of(c, own, sim_ld(t, c));
}
// The same, of cell `c`'s grid cell `v` already read.
fn sim_vel_of(c: vec2<i32>, own: vec2<f32>, v: vec4<f32>) -> vec2<f32> {
    if (!sim_inside(c)) {
        return own;
    }
    if (v.z > 0.0) {
        return mix(v.xy, sim_solid_v(vec2<f32>(c) + 0.5), v.z);
    }
    return v.xy;
}

// How high the floor the app fed (`sim_feed`'s w) stands under cell `c`, of the rest depth: the
// water at rest is that much thinner there, its top level with the rest (0: none fed).
fn sim_floor(c: vec2<i32>) -> f32 {
    if (u_sim.k10.x <= 0.0 || sim_is_ring()) {
        return 0.0;
    }
    let n = vec2<i32>(textureDimensions(t_feed));
    if (n.x < 2 || any(c < vec2<i32>(0)) || any(c >= n)) {
        return 0.0;
    }
    return clamp(textureLoad(t_feed, c, 0).w, 0.0, 1.0) * u_sim.k10.x;
}

// How much of the side between cells `c` and `n` a floor under it leaves open (`sim_floor`: 1 none).
fn sim_side_open(c: vec2<i32>, n: vec2<i32>) -> f32 {
    return 1.0 - 0.5 * (sim_floor(c) + sim_floor(n));
}

// What the pressure has to undo, the spin and the gas the next step's forces read, and the first half
// sweep of the pressure, in one pass (the sweep's red cells need what this works out in them and nothing
// of it round them).
//
// What the pressure solve takes is the divergence less the mass
// a cell holds past its rest (ρ − 1, as h² / dt of flow): the pressure then pushes the flow so the
// cell ends the step with what the material lets it hold (∇²q − (h / c dt)² q = div −
// (ρ − 1) h² / dt). a: velocity, b: gas, c: mass (ρ − 1), d: the last step's pressure, a push over that
// step, scaled to this step's length (`k5.z`).
@compute @workgroup_size(8, 8)
fn cs_sim_begin(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    let here = sim_ld(t_a, c);
    let r = sim_ld(t_a, c + SIM_X);
    let l = sim_ld(t_a, c - SIM_X);
    let u = sim_ld(t_a, c + SIM_Y);
    let d = sim_ld(t_a, c - SIM_Y);
    // What leaves across the four sides (`sim_side_flow`), the mass's own sides: what the pressure
    // takes away is exactly what moves the mass; each as much of it as a floor under the side lets
    // through (`sim_side_open`), as the sweeps weigh them (`sim_face`).
    let div = sim_side_open(c, c + SIM_X) * sim_side_flow_of(c, SIM_X, here, r)
        + sim_side_open(c, c - SIM_X) * sim_side_flow_of(c, -SIM_X, here, l)
        + sim_side_open(c, c + SIM_Y) * sim_side_flow_of(c, SIM_Y, here, u)
        + sim_side_open(c, c - SIM_Y) * sim_side_flow_of(c, -SIM_Y, here, d);
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    // (Only Swirl reads the spin, and only a lift the gas.)
    var spun = vec2<f32>(0.0);
    if (u_sim.k.x > 0.0) {
        let fr = sim_flux(c + SIM_X, sim_vel_of(c + SIM_X, here.xy, r));
        let fl = sim_flux(c - SIM_X, sim_vel_of(c - SIM_X, here.xy, l));
        let fu = sim_flux(c + SIM_Y, sim_vel_of(c + SIM_Y, here.xy, u));
        let fd = sim_flux(c - SIM_Y, sim_vel_of(c - SIM_Y, here.xy, d));
        spun.x = 0.5 * ((fr.y - fl.y) - (fu.x - fd.x)) / (size * size);
    }
    if (u_sim.k2.w != 0.0) {
        spun.y = sim_ld(t_b, c).x;
    }
    // What the pressure has to undo: squeezable, the mass the flow packed in (carried,
    // `sim_carry_second`); sealed, the fluid can't be packed at all, and the pressure takes away
    // what the flow would pack.
    var packed = div;
    if (sim_squeezable()) {
        // The mass a cell holds past its rest, which the pressure pushes off (the mass, kept,
        // moves only by the pressure's push). A raised floor only holds the water back
        // (`sim_dragged`): it pushes none away, so no water piles round the text in a ring a
        // cell coarse beside the letters' own edge, which the look draws at each pixel (Olex
        // 2026-12-17: "same double depth problem swipely had", "banding").
        let over = sim_ld(t_c, c).x;
        packed = mix(-over * size * size / max(u_sim.grid.z, 1e-6), div, here.z);
    }
    // The red half (as `sim_sweep`).
    let last = textureLoad(t_d, c, 0).x;
    var p = last * u_sim.k5.z;
    if (((c.x + c.y) & 1) == 0) {
        let w = sim_faces(t_c, c);
        let q = vec4<f32>(sim_p_of(c + SIM_X, last, sim_ld(t_d, c + SIM_X).x, r.z),
            sim_p_of(c - SIM_X, last, sim_ld(t_d, c - SIM_X).x, l.z),
            sim_p_of(c + SIM_Y, last, sim_ld(t_d, c + SIM_Y).x, u.z),
            sim_p_of(c - SIM_Y, last, sim_ld(t_d, c - SIM_Y).x, d.z));
        p = sim_settled(p, dot(w, q) * u_sim.k5.z, w.x + w.y + w.z + w.w, packed);
    }
    textureStore(o_1, c, vec4<f32>(p, here.z, 0.0, 0.0));
    textureStore(o_2, c, vec4<f32>(packed, 0.0, 0.0, 0.0));
    textureStore(o_spun, c, vec4<f32>(spun, 0.0, 0.0));
}

// The pressure is solved on the grid and on coarser copies of it (each half the cells across, to
// settle what spans the whole grid as fast as what spans a cell), so its passes take the grid's
// size from the grid they read.
fn sim_size(t: texture_2d<f32>) -> vec2<i32> {
    return vec2<i32>(textureDimensions(t));
}
fn sim_in(c: vec2<i32>, n: vec2<i32>) -> bool {
    return (sim_is_ring() || (c.x >= 0 && c.x < n.x)) && c.y >= 0 && c.y < n.y;
}
// A cell of a grid of any size that holds it (round a ring, the cells join up).
fn sim_cell(t: texture_2d<f32>, c: vec2<i32>) -> vec4<f32> {
    let n = sim_size(t);
    if (!sim_is_ring()) {
        return textureLoad(t, c, 0);
    }
    return textureLoad(t, vec2<i32>(((c.x % n.x) + n.x) % n.x, c.y), 0);
}
// How many of the grid's cells one of grid `t`'s cells is across: 2, 4, 8… on the coarser grids
// (each has half the cells of the one before, an odd count's last cell kept as a cell of its
// own, so the counts' ratio is a little under it).
fn sim_span(t: texture_2d<f32>) -> f32 {
    return exp2(round(log2(f32(sim_n().x) / f32(sim_size(t).x))));
}
// How much of cell `c`, of a grid whose cells are `span` of the grid's across, lies inside the
// grid, across and down: all of it (1), but for the last cell of a count that was odd on a finer
// grid, which holds one finer cell where the others hold two (a half, or less on coarser grids).
fn sim_held(c: vec2<i32>, span: f32) -> vec2<f32> {
    var held = clamp(vec2<f32>(sim_n()) / span - vec2<f32>(c), vec2<f32>(0.0), vec2<f32>(1.0));
    if (sim_is_ring()) {
        held.x = 1.0;
    }
    return held;
}
// How soft the flow is to squeeze in cell `c` of grid `t`: a coarser grid's cells are 2, 4… of
// the grid's across, and the softness goes by the cell's area (what of it lies inside the grid).
fn sim_soft(t: texture_2d<f32>, c: vec2<i32>) -> f32 {
    let k = sim_span(t);
    let held = sim_held(c, k);
    return u_sim.k2.x * k * k * held.x * held.y;
}
// What a cell's pressure keeps of itself in the cell past an open edge: past a ring's outer
// edge the gas goes on, and its pressure falls away as 1 / r (as round any body moving through
// open gas: with none there, the edge was a free surface, and the ring of gas kept the push of a
// record that had stopped, streaming round it for seconds). Past a box's edge, and a ring's
// inner one, none.
fn sim_past(c: vec2<i32>) -> f32 {
    if (sim_is_ring() && c.y > 0) {
        return sim_fall(1.0);
    }
    return 0.0;
}
// A neighbour's pressure: the cell's own in a wall; past the edge (open), what is left of the
// cell's own. t: pressure and, beside it, solid.
fn sim_p(t: texture_2d<f32>, c: vec2<i32>, own: f32) -> f32 {
    if (!sim_in(c, sim_size(t))) {
        return own * sim_past(c);
    }
    let there = sim_cell(t, c);
    return mix(there.x, own, there.y);
}
// The same of a cell of the grid whose pressure `p` and solid are already read.
fn sim_p_of(c: vec2<i32>, own: f32, p: f32, solid: f32) -> f32 {
    if (!sim_inside(c)) {
        return own * sim_past(c);
    }
    return mix(p, own, solid);
}
// How much fluid a side between cell `c` and `n` carries per push, over rest (its two cells'
// mean mass, read from `m`; past an open edge, the cell's own). The pressure pushes fluid across
// a side by its difference there, and the push moves as much mass as the side holds: the
// textbook shallow-water solve (Casulli), so where the fluid is packed the pressure moves more of
// it, and a side running dry moves none. Sealed, the mass is at rest: every side 1.
//
// A floor under the side (`sim_floor`, the text's or an icon's, as deep as Depth leaves the water
// there) narrows it: the water over it is that much thinner, and a side passes as much as the
// water's depth across it (flux = speed × depth). At Depth 0 the floor stands at the surface and
// the side passes nothing: the liquid goes round, as round a wall, but the floor slopes up to it
// over the zone's soft edge (Depth slope), so the flow thins and slows smoothly on the way (Olex
// 2026-12-17: "where depth is 0, water cant pass there, so it naturally avoids that zone"; "wall
// but its still has smooth transition"). It pushes no water off: the drawn dip is the look's.
fn sim_face(m: texture_2d<f32>, c: vec2<i32>, n: vec2<i32>) -> f32 {
    let open = sim_side_open(c, n);
    if (!sim_squeezable()) {
        return open;
    }
    return sim_shared(m, max(1.0 + sim_ld(m, c).x, 0.0), n) * open;
}
fn sim_faces(m: texture_2d<f32>, c: vec2<i32>) -> vec4<f32> {
    let open = vec4<f32>(sim_side_open(c, c + SIM_X), sim_side_open(c, c - SIM_X),
        sim_side_open(c, c + SIM_Y), sim_side_open(c, c - SIM_Y));
    if (!sim_squeezable()) {
        return open;
    }
    let here = max(1.0 + sim_ld(m, c).x, 0.0);
    return vec4<f32>(sim_shared(m, here, c + SIM_X), sim_shared(m, here, c - SIM_X),
        sim_shared(m, here, c + SIM_Y), sim_shared(m, here, c - SIM_Y)) * open;
}
// The mean mass of a cell that holds `here` and its neighbour `n` (past an open edge, the cell's own).
fn sim_shared(m: texture_2d<f32>, here: f32, n: vec2<i32>) -> f32 {
    if (!sim_inside(n)) {
        return here;
    }
    return 0.5 * (here + max(1.0 + sim_ld(m, n).x, 0.0));
}
// The four neighbours' pressures, each by how much its side carries (`sim_faces`), and the sides'
// sum. a: pressure and solid, c: mass.
fn sim_round(c: vec2<i32>, p: f32) -> vec2<f32> {
    let w = sim_faces(t_c, c);
    let q = vec4<f32>(sim_p(t_a, c + SIM_X, p), sim_p(t_a, c - SIM_X, p),
        sim_p(t_a, c + SIM_Y, p), sim_p(t_a, c - SIM_Y, p));
    return vec2<f32>(dot(w, q), w.x + w.y + w.z + w.w);
}

// Half a sweep of the pressure: the cells of one colour of a chessboard take what their
// neighbours ask (times the over-relaxation), the others are kept. Red then black is one
// Gauss-Seidel sweep. a: pressure (and solid, which each sweep hands on beside it), b: what it has to
// undo.
//
// The pressure q makes the flow v − ∇q. Unsqueezable, it takes all the divergence away:
// ∇²q = div. Squeezable (`soft` = 1 / (c dt)² above 0), the flow is a gas whose pressure rises
// as it is crushed, solved for the end of the step (implicitly, so stable at any softness):
// ∇²q − soft q = div − soft q₀, q₀ the pressure the step started with (`sim_hold`). The
// pressure is then how packed the gas is, and nothing else is (`sim_pack`).
//
// Sweeps settle only what spans a few cells; what spans the grid (a record's whole push) they
// leave, and a pressure left unsettled from step to step is a gas that rings like a bell. So
// each step runs one multigrid cycle: a sweep, then what it left (`sim_rest`) is solved on a grid
// of half the cells the same way (`sim_sweep2`, `sim_rest2`), down to a few cells, and each
// coarser answer is added back as it is swept again (`sim_lift_red`).
fn sim_sweep(pos: vec4<f32>, colour: i32) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = textureLoad(t_a, c, 0);
    if (((c.x + c.y) & 1) != colour) {
        return here;
    }
    let sides = sim_round(c, here.x);
    return vec4<f32>(sim_settled(here.x, sides.x, sides.y, textureLoad(t_b, c, 0).x), here.y, 0.0, 0.0);
}
// A cell's pressure `p` as a sweep leaves it: its neighbours ask `round` of it across sides `open` all
// together, and it has `packed` to undo.
fn sim_settled(p: f32, round: f32, open: f32, packed: f32) -> f32 {
    let soft = u_sim.k2.x;
    // No side open (sealed, under a floor at the surface): nothing pushes in or out of it.
    if (open + soft < 1e-4) {
        return 0.0;
    }
    return mix(p, (round - packed) / (open + soft), u_sim.k3.y);
}
fn sim_red(pos: vec4<f32>) -> vec4<f32> {
    return sim_sweep(pos, 0);
}
fn sim_black(pos: vec4<f32>) -> vec4<f32> {
    return sim_sweep(pos, 1);
}

// The coarser grids of the pressure solve. Each holds, beside its pressure (x; y: 1 where any of
// the cell's sides is open, so the cell has a pressure at all), an aux: what the finer grid left
// unsettled (x), and how open the cell's sides are, 0 a wall to 1 (y: the side to the next cell
// along x; z: along y; w: a side on the grid's low edges, to the outside). A side is as open as
// the finer sides it is made of, so a wall stays a wall on every grid.

// How open the side between two cells of the grid is: as open as both. Past the edge: by how
// much of the cell's pressure is lost there. a: pressure and solid.
fn sim_side(c: vec2<i32>, to: vec2<i32>) -> f32 {
    let open = (1.0 - sim_cell(t_a, c).y) * sim_face(t_c, c, to);
    if (!sim_in(to, sim_size(t_a))) {
        return open * (1.0 - sim_past(to));
    }
    return open * (1.0 - sim_cell(t_a, to).y);
}
// How open a coarser cell's side to the outside is, made of a finer side `k` that leads out.
// Past an open edge the pressure is none a cell from the edge cell's middle, on every grid: a
// coarser cell's middle is `shift` finer cells further in than its finer cell's (half a cell
// for a whole coarser cell, so its side out is more open than 1: the pin is nearer than its own
// cell's width; none for a last cell that holds just the one finer cell).
fn sim_pinned(k: f32, shift: f32) -> f32 {
    if (k < 1e-4) {
        return 0.0;
    }
    return 2.0 / (1.0 / k + shift);
}
// The side of finer cell `c` toward `dir` (+x or +y): the grid's own (`fine`: from its walls and
// mass, a: pressure and solid, c: mass), or a coarser grid's, kept in its aux's channel `ch` (b).
fn sim_finer_side(c: vec2<i32>, dir: vec2<i32>, ch: i32, fine: bool) -> f32 {
    if (fine) {
        return sim_side(c, c + dir);
    }
    return sim_cell(t_b, c)[ch];
}
// How open the side toward `dir` (+x or +y; `ch` 1 or 2, the aux's channel that keeps it) is of
// the coarser cell made of the finer cells from `c` on: `c`, the next along x, the next along y
// and the one across, as many of them as the finer grid has. (Every finer cell is in a coarser
// one. An odd count's last cells had none: what the sweeps left unsettled there was handed to no
// coarser grid, and where they held fluid shut in by walls the coarser answer no longer fitted
// it; started from the last step's pressure, the error grew step by step and a sealed liquid
// stirred near its wall ran away.)
//
// Between two coarser cells it is as open as the finer sides it is made of, over how far apart
// the cells' middles are (a last cell that holds less is nearer). The grid's last cell's side
// leads out (`sim_pinned`). b: the finer grid's aux.
fn sim_join(c: vec2<i32>, dir: vec2<i32>, ch: i32, fine: bool) -> f32 {
    let n = sim_size(t_b);
    let span = sim_span(t_b);
    let big = c / 2;
    let ring_x = sim_is_ring() && dir.x == 1;
    let last = !ring_x && dot(c + 2 * dir, dir) >= dot(n, dir);
    let across = SIM_X + SIM_Y - dir;
    let held = dot(sim_held(big, 2.0 * span), vec2<f32>(dir));
    var sum = 0.0;
    for (var r = 0; r < 2; r++) {
        var e = c + r * across;
        if (!sim_in(e, n)) {
            continue;
        }
        if (!last) {
            sum += sim_finer_side(e + dir, dir, ch, fine);
            continue;
        }
        if (sim_in(e + dir, n)) {
            e += dir;
        }
        let shift = held - 0.5 * dot(sim_held(e, span), vec2<f32>(dir));
        sum += sim_pinned(sim_finer_side(e, dir, ch, fine), shift);
    }
    if (last) {
        return 0.5 * sum;
    }
    let apart = (1.0 + dot(sim_held(c + 2 * dir, span), vec2<f32>(dir)))
        / (1.0 + dot(sim_held(big + dir, 2.0 * span), vec2<f32>(dir)));
    return 0.5 * sum * apart;
}
// How open the side out across the grid's low edge (back along `dir`, +x or +y) is of the
// coarser cell made of the finer cells from `c` on: of `c` and the next along the edge, as many
// as the finer grid has. `fine`: the grid's own sides; else a coarser grid's, kept in its aux's
// w. b: the finer grid's aux.
fn sim_low(c: vec2<i32>, dir: vec2<i32>, fine: bool) -> f32 {
    let across = SIM_X + SIM_Y - dir;
    var sum = 0.0;
    for (var r = 0; r < 2; r++) {
        let e = c + r * across;
        if (!sim_in(e, sim_size(t_b))) {
            continue;
        }
        var k = sim_cell(t_b, e).w;
        if (fine) {
            k = sim_side(e, e - dir);
        }
        sum += sim_pinned(k, 0.5);
    }
    return 0.5 * sum;
}
// What the pressure leaves unsettled in the grid's cell `c` (none in a wall, whose pressure no
// gas feels, and none past the grid). a: pressure and solid, b: what it has to undo.
fn sim_left(c: vec2<i32>) -> f32 {
    if (!sim_in(c, sim_size(t_a))) {
        return 0.0;
    }
    let here = sim_cell(t_a, c);
    let soft = u_sim.k2.x;
    let round = sim_round(c, here.x);
    let left = sim_cell(t_b, c).x - round.x + (round.y + soft) * here.x;
    return left * (1.0 - here.y);
}
// The first coarser grid's aux, from the grid's own. a: pressure and solid, b: what it has to undo,
// c: mass.
fn sim_rest(pos: vec4<f32>) -> vec4<f32> {
    let big = vec2<i32>(floor(pos.xy));
    let c = 2 * big;
    let d = c + vec2<i32>(1, 1);
    let left = sim_left(c) + sim_left(c + SIM_X) + sim_left(c + SIM_Y) + sim_left(d);
    var low = vec2<f32>(0.0);
    if (big.y == 0) {
        low += vec2<f32>(sim_low(c, SIM_Y, true), 1.0);
    }
    if (big.x == 0 && !sim_is_ring()) {
        low += vec2<f32>(sim_low(c, SIM_X, true), 1.0);
    }
    return vec4<f32>(left, sim_join(c, SIM_X, 1, true), sim_join(c, SIM_Y, 2, true),
        low.x / max(low.y, 1.0));
}
// How open a coarser grid's cell's four sides are: to the next cell along x, the one before, the
// next along y, the one before. b: its aux.
fn sim_sides(c: vec2<i32>) -> vec4<f32> {
    let here = sim_cell(t_b, c);
    var before = vec2<f32>(here.w);
    if (c.x > 0 || sim_is_ring()) {
        before.x = sim_cell(t_b, c - SIM_X).y;
    }
    if (c.y > 0) {
        before.y = sim_cell(t_b, c - SIM_Y).z;
    }
    return vec4<f32>(here.y, before.x, here.z, before.y);
}
// A coarser grid's pressure in cell `c`: none past the edge.
fn sim_coarse(t: texture_2d<f32>, c: vec2<i32>) -> vec2<f32> {
    if (!sim_in(c, sim_size(t))) {
        return vec2<f32>(0.0);
    }
    return sim_cell(t, c).xy;
}
// What a coarser grid's four neighbours ask of cell `c`, each by how open the side to it is.
// a: its pressure, b: its aux.
fn sim_asked(c: vec2<i32>, k: vec4<f32>) -> f32 {
    return k.x * sim_coarse(t_a, c + SIM_X).x + k.y * sim_coarse(t_a, c - SIM_X).x
        + k.z * sim_coarse(t_a, c + SIM_Y).x + k.w * sim_coarse(t_a, c - SIM_Y).x;
}
// Half a sweep of a coarser grid's pressure (as `sim_sweep`). a: its pressure, b: its aux.
fn sim_sweep2(pos: vec4<f32>, colour: i32) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let k = sim_sides(c);
    let p = textureLoad(t_a, c, 0).x;
    let live = step(1e-4, k.x + k.y + k.z + k.w);
    if (((c.x + c.y) & 1) != colour) {
        return vec4<f32>(p, live, 0.0, 0.0);
    }
    return vec4<f32>(sim_settled2(p, sim_asked(c, k), c, k), live, 0.0, 0.0);
}
// Pressure `p` of a coarser grid's cell `c` as a sweep leaves it: its neighbours ask `asked` of it across
// its sides, `k` open. b: its aux.
fn sim_settled2(p: f32, asked: f32, c: vec2<i32>, k: vec4<f32>) -> f32 {
    let all = k.x + k.y + k.z + k.w;
    let settled = (asked - sim_cell(t_b, c).x) / max(all + sim_soft(t_b, c), 1e-4);
    // The coarsest grid has no coarser one to settle what spans it: it over-relaxes instead.
    let over = select(u_sim.k3.y, u_sim.k4.y, sim_size(t_b).x == i32(u_sim.k4.z));
    return mix(p, settled, over) * step(1e-4, all);
}
fn sim_red2(pos: vec4<f32>) -> vec4<f32> {
    return sim_sweep2(pos, 0);
}
fn sim_black2(pos: vec4<f32>) -> vec4<f32> {
    return sim_sweep2(pos, 1);
}
// A coarser grid's first sweep, from no pressure at all, both halves in one pass: a red cell settles by
// what it has to undo alone, and a black one works its red neighbours out the same way. b: its aux.
fn sim_from_none(c: vec2<i32>) -> f32 {
    if (!sim_in(c, sim_size(t_b))) {
        return 0.0;
    }
    return sim_settled2(0.0, 0.0, c, sim_sides(c));
}
fn sim_start2(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let k = sim_sides(c);
    var asked = 0.0;
    if (((c.x + c.y) & 1) == 1) {
        asked = k.x * sim_from_none(c + SIM_X) + k.y * sim_from_none(c - SIM_X)
            + k.z * sim_from_none(c + SIM_Y) + k.w * sim_from_none(c - SIM_Y);
    }
    return vec4<f32>(sim_settled2(0.0, asked, c, k), step(1e-4, k.x + k.y + k.z + k.w), 0.0, 0.0);
}
// The coarsest grid's pressure swept in one pass, by one workgroup (`cs_sim_bottom`): its
// SIM_BOTTOM_SWEEPS sweeps (`sim_sweep2`, the red half then the black), in place, on the grid held
// in the workgroup's memory with all a sweep reads of it: what its pressure has to undo and how open
// its sides are (as its aux has them). Each pass cost the graphics chip as much as a big grid's.
// a: its pressure (none), b: its aux.
const SIM_BOTTOM_GROUP: i32 = 256;
var<workgroup> sim_bottom: array<f32, SIM_BOTTOM_MOST>;
var<workgroup> sim_bottom_left: array<f32, SIM_BOTTOM_MOST>;
var<workgroup> sim_bottom_x: array<f32, SIM_BOTTOM_MOST>;
var<workgroup> sim_bottom_y: array<f32, SIM_BOTTOM_MOST>;
// How open the four sides of cell `c` (`j` in the workgroup's memory) are, as `sim_sides`.
fn sim_bottom_sides(c: vec2<i32>, j: i32, n: vec2<i32>) -> vec4<f32> {
    var k = vec4<f32>(sim_bottom_x[j], 0.0, sim_bottom_y[j], 0.0);
    if (c.x > 0) {
        k.y = sim_bottom_x[j - 1];
    } else if (sim_is_ring()) {
        k.y = sim_bottom_x[j + n.x - 1];
    } else {
        k.y = textureLoad(t_b, c, 0).w;
    }
    if (c.y > 0) {
        k.w = sim_bottom_y[j - n.x];
    } else {
        k.w = textureLoad(t_b, c, 0).w;
    }
    return k;
}
// The pressure in cell `c` (none past the edge).
fn sim_bottom_at(c: vec2<i32>, n: vec2<i32>) -> f32 {
    if (!sim_in(c, n)) {
        return 0.0;
    }
    var x = c.x;
    if (sim_is_ring()) {
        x = ((c.x % n.x) + n.x) % n.x;
    }
    return sim_bottom[c.y * n.x + x];
}
// Cell `c` swept, on the grid of `n` cells, each `span` of the fluid's across.
fn sim_bottom_sweep(c: vec2<i32>, n: vec2<i32>, span: f32) {
    let j = c.y * n.x + c.x;
    let k = sim_bottom_sides(c, j, n);
    let all = k.x + k.y + k.z + k.w;
    let asked = k.x * sim_bottom_at(c + SIM_X, n) + k.y * sim_bottom_at(c - SIM_X, n)
        + k.z * sim_bottom_at(c + SIM_Y, n) + k.w * sim_bottom_at(c - SIM_Y, n);
    let held = sim_held(c, span);
    let soft = u_sim.k2.x * span * span * held.x * held.y;
    let settled = (asked - sim_bottom_left[j]) / max(all + soft, 1e-4);
    sim_bottom[j] = mix(sim_bottom[j], settled, u_sim.k4.y) * step(1e-4, all);
}
@compute @workgroup_size(16, 16)
fn cs_sim_bottom(@builtin(local_invocation_index) lid: u32) {
    let n = sim_size(t_a);
    let count = n.x * n.y;
    for (var j = i32(lid); j < count; j += SIM_BOTTOM_GROUP) {
        let aux = textureLoad(t_b, vec2<i32>(j % n.x, j / n.x), 0);
        sim_bottom[j] = 0.0;
        sim_bottom_left[j] = aux.x;
        sim_bottom_x[j] = aux.y;
        sim_bottom_y[j] = aux.z;
    }
    workgroupBarrier();
    let span = sim_span(t_a);
    // Round a ring of an odd number of cells the last cell of a row has the first one's colour: it is
    // swept after the rest of them.
    let seam = sim_is_ring() && (n.x & 1) == 1;
    let across = select(n.x, n.x - 1, seam);
    // A row's cells of one colour.
    let wide = (across + 1) / 2;
    for (var half = 0; half < 2 * SIM_BOTTOM_SWEEPS; half++) {
        for (var t = i32(lid); t < wide * n.y; t += SIM_BOTTOM_GROUP) {
            let y = t / wide;
            let c = vec2<i32>(2 * (t % wide) + ((y + half) & 1), y);
            if (c.x < across) {
                sim_bottom_sweep(c, n, span);
            }
        }
        workgroupBarrier();
        if (seam) {
            for (var y = i32(lid); y < n.y; y += SIM_BOTTOM_GROUP) {
                if (((n.x - 1 + y + half) & 1) == 0) {
                    sim_bottom_sweep(vec2<i32>(n.x - 1, y), n, span);
                }
            }
            workgroupBarrier();
        }
    }
    for (var j = i32(lid); j < count; j += SIM_BOTTOM_GROUP) {
        let c = vec2<i32>(j % n.x, j / n.x);
        let k = sim_bottom_sides(c, j, n);
        let live = step(1e-4, k.x + k.y + k.z + k.w);
        textureStore(o_1, c, vec4<f32>(sim_bottom[j], live, 0.0, 0.0));
    }
}
// What a coarser grid's pressure leaves unsettled in its cell `c` (none past the grid).
// a: its pressure, b: its aux.
fn sim_left2(c: vec2<i32>) -> f32 {
    if (!sim_in(c, sim_size(t_a))) {
        return 0.0;
    }
    let k = sim_sides(c);
    let soft = sim_soft(t_a, c);
    return sim_cell(t_b, c).x - sim_asked(c, k)
        + (k.x + k.y + k.z + k.w + soft) * sim_cell(t_a, c).x;
}
// The next coarser grid's aux, from a coarser grid's. Of the four cells it is made of only the two
// red ones are asked what they left: the black half came last, and settled the other two. (Not so on the
// grid itself: a cell beside a wall reads its own last pressure there.) a: pressure, b: aux.
fn sim_rest2(pos: vec4<f32>) -> vec4<f32> {
    let big = vec2<i32>(floor(pos.xy));
    let c = 2 * big;
    let d = c + vec2<i32>(1, 1);
    let left = sim_left2(c) + sim_left2(d);
    var low = vec2<f32>(0.0);
    if (big.y == 0) {
        low += vec2<f32>(sim_low(c, SIM_Y, false), 1.0);
    }
    if (big.x == 0 && !sim_is_ring()) {
        low += vec2<f32>(sim_low(c, SIM_X, false), 1.0);
    }
    return vec4<f32>(left, sim_join(c, SIM_X, 1, false), sim_join(c, SIM_Y, 2, false),
        low.x / max(low.y, 1.0));
}
// Where the finer cell `c` along one way (`n` cells of the grid's, a finer cell `span` of them
// across) lies between the coarser grid's cells: the coarser cell before its middle (x) and how
// far on to the next one it is, 0 to 1 (y). By the cells' true middles: an odd count's last cell
// holds less than the others, so its middle is nearer the one before; and past an open edge the
// pressure is none half a cell of the grid out, whatever the size of the coarser cells.
//
// (Read as if every cell were whole and the pressure ran out a whole coarser cell past the edge,
// the coarser answer came out too strong along the right and bottom edges. What a step leaves
// unsettled is air packed or thinned that shouldn't be, so with stiff waves it grew step by
// step there until the whole gas ran away: Vinyl at any Wave speed from about 400 mm/s to just
// under the slider's end. Olex 2026-12-27: "it completely breaks everything when I change it".)
fn sim_between(c: i32, n: f32, span: f32) -> vec2<f32> {
    let big = 2.0 * span;
    let x = 0.5 * (f32(c) + 0.5 * clamp(n / span - f32(c), 0.0, 1.0));
    let own = f32(c / 2);
    let middle = own + 0.5 * clamp(n / big - own, 0.0, 1.0);
    let out = 0.5 / big;
    if (x < middle) {
        let before = max(own - 0.5, -out);
        return vec2<f32>(own - 1.0, (x - before) / (middle - before));
    }
    let left = n / big - (own + 1.0);
    let next = select(n / big + out, own + 1.0 + 0.5 * min(left, 1.0), left > 0.0);
    return vec2<f32>(own, (x - middle) / (next - middle));
}
// The coarser grid's answer added to the pressure, read straight-line between those of its cells
// that have a pressure (never through a wall), and the red half of the next sweep, in one pass: a red
// cell's four neighbours are lifted as it is, from the same nine coarser cells round it (`sim_lifted`).
// a: pressure, d: the coarser pressure.
//
// One of those cells: its pressure, as far as it has one (x), and whether it has (y). Past an open edge
// where the pressure is none, that is read too; past a ring's outer edge it falls away slowly, and the
// cells inside stand for it.
fn sim_coarser(i: vec2<i32>) -> vec2<f32> {
    if (!sim_in(i, sim_size(t_d))) {
        return vec2<f32>(0.0, 1.0 - step(0.5, sim_past(i)));
    }
    let a = sim_cell(t_d, i);
    return vec2<f32>(a.x * a.y, a.y);
}
// Past the far edge of the grid, beyond the nine (only reached beside the last cell of an odd count).
fn sim_coarser_out() -> vec2<f32> {
    return vec2<f32>(0.0, select(1.0, 0.0, sim_is_ring()));
}
// How much finer cell `c` along one way (as `sim_between`) takes of the coarser cells before `own`, of it,
// after it and the next.
fn sim_leans(between: vec2<f32>, own: i32) -> vec4<f32> {
    let k = i32(between.x) - own;
    let f = between.y;
    if (k < 0) {
        return vec4<f32>(1.0 - f, f, 0.0, 0.0);
    }
    if (k == 0) {
        return vec4<f32>(0.0, 1.0 - f, f, 0.0);
    }
    return vec4<f32>(0.0, 0.0, 1.0 - f, f);
}
fn sim_leans_x(c: i32, own: i32, span: f32) -> vec4<f32> {
    if (sim_is_ring()) {
        // A ring's cells join up across: each whole, with one before and one after.
        let q = (f32(c) + 0.5) * 0.5 - 0.5;
        return sim_leans(vec2<f32>(floor(q), q - floor(q)), own);
    }
    return sim_leans(sim_between(c, u_sim.grid.x, span), own);
}
// What the coarser answer adds where a line's three cells `a`, `b` and `c` are taken as `w` says.
fn sim_added(w: vec4<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    let sum = w.x * a + w.y * b + w.z * c + w.w * sim_coarser_out();
    return sum.x / max(sum.y, 1e-4);
}
// The same line's cells taken together, before the other way is.
fn sim_line(w: vec4<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> vec2<f32> {
    return w.x * a + w.y * b + w.z * c + w.w * sim_coarser_out();
}
// The pressure of cell `c` and of its neighbours (along x, back along x, along y and back) with the
// coarser answer added, and whether each neighbour is solid (a coarser grid's: has a pressure). `round`:
// whether the neighbours are asked for.
struct SimLifted {
    own: vec2<f32>,
    p: vec4<f32>,
    beside: vec4<f32>,
};
fn sim_lifted(c: vec2<i32>, round: bool) -> SimLifted {
    let span = sim_span(t_a);
    let own = c / 2;
    let wx = sim_leans_x(c.x, own.x, span);
    let wy = sim_leans(sim_between(c.y, u_sim.grid.y, span), own.y);
    var out: SimLifted;
    out.own = textureLoad(t_a, c, 0).xy;
    if (!round) {
        // (Its own four alone.)
        let x = own.x - i32(wx.x > 0.0) + i32(wx.w > 0.0);
        let y = own.y - i32(wy.x > 0.0) + i32(wy.w > 0.0);
        let fx = select(select(wx.z, wx.y, wx.x > 0.0), wx.w, wx.w > 0.0);
        let fy = select(select(wy.z, wy.y, wy.x > 0.0), wy.w, wy.w > 0.0);
        let i = vec2<i32>(x, y);
        let sum = (1.0 - fy) * ((1.0 - fx) * sim_coarser(i) + fx * sim_coarser(i + SIM_X))
            + fy * ((1.0 - fx) * sim_coarser(i + SIM_Y) + fx * sim_coarser(i + SIM_X + SIM_Y));
        out.own.x += sum.x / max(sum.y, 1e-4);
        return out;
    }
    let a0 = sim_coarser(own - SIM_X - SIM_Y);
    let b0 = sim_coarser(own - SIM_Y);
    let c0 = sim_coarser(own + SIM_X - SIM_Y);
    let a1 = sim_coarser(own - SIM_X);
    let b1 = sim_coarser(own);
    let c1 = sim_coarser(own + SIM_X);
    let a2 = sim_coarser(own - SIM_X + SIM_Y);
    let b2 = sim_coarser(own + SIM_Y);
    let c2 = sim_coarser(own + SIM_X + SIM_Y);
    // Down each column as the cell lies, for it and those beside it; along each row, for those above and
    // below.
    let xa = sim_line(wy, a0, a1, a2);
    let xb = sim_line(wy, b0, b1, b2);
    let xc = sim_line(wy, c0, c1, c2);
    let y0 = sim_line(wx, a0, b0, c0);
    let y1 = sim_line(wx, a1, b1, c1);
    let y2 = sim_line(wx, a2, b2, c2);
    out.own.x += sim_added(wx, xa, xb, xc);
    let r = sim_coarse(t_a, c + SIM_X);
    let l = sim_coarse(t_a, c - SIM_X);
    let u = sim_coarse(t_a, c + SIM_Y);
    let d = sim_coarse(t_a, c - SIM_Y);
    out.p = vec4<f32>(r.x, l.x, u.x, d.x) + vec4<f32>(
        sim_added(sim_leans_x(c.x + 1, own.x, span), xa, xb, xc),
        sim_added(sim_leans_x(c.x - 1, own.x, span), xa, xb, xc),
        sim_added(sim_leans(sim_between(c.y + 1, u_sim.grid.y, span), own.y), y0, y1, y2),
        sim_added(sim_leans(sim_between(c.y - 1, u_sim.grid.y, span), own.y), y0, y1, y2),
    );
    out.beside = vec4<f32>(r.y, l.y, u.y, d.y);
    return out;
}
// On the grid itself. a: pressure and solid, b: what it has to undo, c: mass, d: the coarser pressure.
fn sim_lift_red(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let red = ((c.x + c.y) & 1) == 0;
    let at = sim_lifted(c, red);
    if (!red) {
        return vec4<f32>(at.own, 0.0, 0.0);
    }
    let w = sim_faces(t_c, c);
    let p = at.own.x;
    let q = vec4<f32>(sim_p_of(c + SIM_X, p, at.p.x, at.beside.x), sim_p_of(c - SIM_X, p, at.p.y, at.beside.y),
        sim_p_of(c + SIM_Y, p, at.p.z, at.beside.z), sim_p_of(c - SIM_Y, p, at.p.w, at.beside.w));
    let settled = sim_settled(p, dot(w, q), w.x + w.y + w.z + w.w, textureLoad(t_b, c, 0).x);
    return vec4<f32>(settled, at.own.y, 0.0, 0.0);
}
// On a coarser one. a: its pressure, b: its aux, d: the next coarser pressure.
fn sim_lift_red2(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let red = ((c.x + c.y) & 1) == 0;
    let at = sim_lifted(c, red);
    if (!red) {
        return vec4<f32>(at.own, 0.0, 0.0);
    }
    let k = sim_sides(c);
    let n = sim_size(t_a);
    let inside = vec4<f32>(f32(sim_in(c + SIM_X, n)), f32(sim_in(c - SIM_X, n)),
        f32(sim_in(c + SIM_Y, n)), f32(sim_in(c - SIM_Y, n)));
    return vec4<f32>(sim_settled2(at.own.x, dot(k, at.p * inside), c, k), step(1e-4, k.x + k.y + k.z + k.w), 0.0, 0.0);
}

// How fast the gas settles toward the body through the air at `p` (design units, a second): gas,
// heavier than the clear air, sinks toward the body as fog settles, `k7.x` fast at its edge and
// slower as 1 / r² further out. (A pull on the flow itself barely moved it: an incompressible
// flow takes a pull round a disc into its pressure.) Nothing settles without a body.
fn sim_settle_at(p: vec2<f32>) -> vec2<f32> {
    let body_r = u_sim.k7.y;
    let to = u_sim.k5.xy - p;
    let d = max(length(to), 1e-4);
    return u_sim.k7.x * body_r * body_r / max(d * d, body_r * body_r) * to / d;
}
// What settling moves into cell `c` this step, of grid `t` (`solid`'s z: the walls): the gas
// that drifts across each of its four sides, taken from the side it leaves (upwind), so gas is
// only moved, never made or lost. Nothing crosses into or out of a wall, so gas settling onto the
// body comes to rest against its edge and gathers there in a layer that clings to it. A side is
// crossed at most 0.2 of a cell a step, so the step stays stable at any speed.
fn sim_settle(t: texture_2d<f32>, solid: texture_2d<f32>, c: vec2<i32>) -> vec4<f32> {
    if (u_sim.k7.x <= 0.0 || u_sim.k7.y <= 0.0) {
        return vec4<f32>(0.0);
    }
    let dt = u_sim.grid.z;
    let here = sim_ld(t, c);
    let wall_here = sim_ld(solid, c).z > 0.5;
    let at = sim_place(vec2<f32>(c) + 0.5);
    let most = 0.2 * at.size / max(dt, 1e-6);
    var moved = vec4<f32>(0.0);
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    for (var k = 0; k < 4; k++) {
        let o = sides[k];
        let next = c + o;
        if (wall_here || (sim_inside(next) && sim_ld(solid, next).z > 0.5)) {
            continue;
        }
        let side = sim_place(vec2<f32>(c) + 0.5 + 0.5 * vec2<f32>(o));
        let out_dir = select(side.ey, side.ex, o.y == 0) * f32(o.x + o.y);
        let u = clamp(dot(sim_settle_at(side.p), out_dir), -most, most);
        let there = sim_far(t, next, 0.0);
        // Out (u > 0) takes this cell's gas; in, the neighbour's.
        moved -= select(there, here, u > 0.0) * u;
    }
    return moved * dt / at.size;
}

// How fast the gas blurs in cell `c`, design units² a second: its spread, `more` (its colours'
// mixing) and its small eddies' mixing (the eddy viscosity, `k8.z` × the speed, over the
// turbulent Schmidt number, 0.7: eddies mix what they carry a little faster than they mix the
// flow), the eddies' at most SIM_EDDIES_MOST of a cell a step. b: velocity.
const SIM_EDDIES_MOST: f32 = 0.24;
// How solid a cell is for the blur: with eddies to mix the gas it is handed the flow (`v`'s z), else the
// pressure, half as big a grid, which holds it beside (y).
fn sim_blur_wall(v: vec4<f32>) -> f32 {
    return select(v.y, v.z, u_sim.k8.z > 0.0);
}
fn sim_spread_at(c: vec2<i32>, v: vec4<f32>) -> f32 {
    if (u_sim.k8.z <= 0.0) {
        return u_sim.k3.x;
    }
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    let eddies = u_sim.k8.z * length(v.xy) / 0.7;
    return u_sim.k3.x + min(eddies, SIM_EDDIES_MOST * size * size / u_sim.grid.z);
}
// One stage of the blur (`k11`: what it keeps of the stage before it and of the one before that,
// and the share of the step it blurs by): what crosses each of the cell's sides, from the fuller
// cell to the emptier, so gas is only moved, never made. Nothing crosses a wall; past an open edge
// there is none. The stages together take the whole step's blur (Runge, Kutta and Legendre's:
// `s` of them stay smooth over (s² + s) / 2 times what one could, Meyer and others 2012), so it
// is as wide as asked on any grid. The gas has already been carried: blurred where it is, and
// not where it came from, a puff that had moved on lost gas its cells no longer held, and
// the cut-off at 0 made it up, into checkered white blobs. a: the stage before, b: velocity
// (`sim_blur_wall`), c: the one before that.
fn sim_spread(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c).x;
    let v = sim_ld(t_b, c);
    let size = sim_place(pos.xy).size;
    let own = sim_spread_at(c, v);
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let n = c + sides[k];
        if (!sim_inside(n)) {
            // (A ring's inner edge is the body it is round.)
            if (!(sim_is_ring() && n.y < 0)) {
                sum -= own * here;
            }
            continue;
        }
        let w = sim_ld(t_b, n);
        sum += 0.5 * (own + sim_spread_at(n, w)) * (1.0 - sim_blur_wall(w)) * (sim_ld(t_a, n).x - here);
    }
    let by = u_sim.k11.z * u_sim.grid.z / (size * size) * (1.0 - sim_blur_wall(v));
    return vec4<f32>(max(u_sim.k11.x * here + u_sim.k11.y * sim_ld(t_c, c).x + by * sum, 0.0), 0.0, 0.0, 1.0);
}

// How many times over a gas fades in a step to be made anew each step (MADE_ANEW in
// engine/rust/src/gpu/mod.rs).
const SIM_MADE_ANEW: f32 = 16.0;

// The gas carried along the flow (sharp), fading, and what the sources add.
// a: gas, b: velocity.
fn sim_dye(pos: vec4<f32>) -> vec4<f32> {
    let dt = u_sim.grid.z;
    let c = vec2<i32>(floor(pos.xy));
    let at = sim_place(pos.xy);
    let v = sim_ld(t_b, c);
    // (Nothing is in the solid.)
    if (sim_holds(v.z) <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // (A gas made anew each step, a liquid's, keeps nothing to carry.)
    var g = 0.0;
    if (u_sim.k.y * dt <= SIM_MADE_ANEW) {
        let came = sim_outside(t_b, sim_back(t_b, pos.xy, v.xy, dt));
        g = sim_sharp(t_a, t_b, came, 0.0).x * exp(-u_sim.k.y * dt);
    }
    g += dt * max(sim_source(at.p).x, 0.0);
    return vec4<f32>(max(g, 0.0) * sim_holds(v.z), 0.0, 0.0, 1.0);
}
// How fast the flow spins at cell `c` and at the four beside it, either way round (radians a second): the
// root of their mean square. Each of the twelve cells round them is read once. b: velocity.
fn sim_swirls(c: vec2<i32>) -> f32 {
    let r = sim_flux_at(c + SIM_X);
    let l = sim_flux_at(c - SIM_X);
    let u = sim_flux_at(c + SIM_Y);
    let d = sim_flux_at(c - SIM_Y);
    let ru = sim_flux_at(c + SIM_X + SIM_Y);
    let rd = sim_flux_at(c + SIM_X - SIM_Y);
    let lu = sim_flux_at(c - SIM_X + SIM_Y);
    let ld = sim_flux_at(c - SIM_X - SIM_Y);
    let here = sim_flux_at(c);
    let s0 = sim_spin(c, r, l, u, d);
    let s1 = sim_spin(c + SIM_X, sim_flux_at(c + 2 * SIM_X), here, ru, rd);
    let s2 = sim_spin(c - SIM_X, here, sim_flux_at(c - 2 * SIM_X), lu, ld);
    let s3 = sim_spin(c + SIM_Y, ru, lu, sim_flux_at(c + 2 * SIM_Y), here);
    let s4 = sim_spin(c - SIM_Y, rd, ld, here, sim_flux_at(c - 2 * SIM_Y));
    return sqrt((s0 * s0 + s1 * s1 + s2 * s2 + s3 * s3 + s4 * s4) / 5.0);
}
fn sim_flux_at(c: vec2<i32>) -> vec2<f32> {
    return sim_flux(c, sim_ld(t_b, c).xy);
}
// How fast cell `c` spins, from what flows along x and y (`sim_flux`) at the cells beside it: along x,
// back along x, along y and back.
fn sim_spin(c: vec2<i32>, r: vec2<f32>, l: vec2<f32>, u: vec2<f32>, d: vec2<f32>) -> f32 {
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    return 0.5 * ((r.y - l.y) - (u.x - d.x)) / (size * size);
}
// What shaders read: the gas (its amount where the air is as packed as it is: the gas carried times
// the mass, ρ), its flow, and how fast it swirls, either way round, over the cell and the four
// beside it (a cell's own spin falls to nothing in a thin line wherever the swirl turns the other
// way, and a glow lit by it was scored with dark lines). a: gas, b: velocity, c: mass (ρ − 1).
fn sim_out(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    var swirl = 0.0;
    if (u_sim.k11.w < 0.5) {
        swirl = sim_swirls(c);
    }
    return vec4<f32>(sim_ld(t_a, c).x * max(1.0 + sim_ld(t_c, c).x, 0.0), sim_ld(t_b, c).xy, swirl);
}
// A grid emptied (a coarser grid's pressure, before its sweeps).
fn sim_clear(pos: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(0.0);
}

// What shaders read of the gas's colour `k` (red, green and blue times the coloured gas, and that
// gas) where there is `g` gas: red, green, blue (linear) and how much of the gas is coloured.
fn sim_hue_of(k: vec4<f32>, g: f32) -> vec4<f32> {
    if (k.w <= 1e-6) {
        return vec4<f32>(0.0);
    }
    let rgb = clamp(k.rgb / k.w, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, clamp(k.w / max(g, 1e-6), 0.0, 1.0));
}

// The gas as settling leaves it, after it was carried (`sim_settle`). a: gas, b: velocity.
fn sim_sink(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let g = sim_ld(t_a, c).x + sim_settle(t_a, t_b, c).x;
    return vec4<f32>(max(g, 0.0), 0.0, 0.0, 1.0);
}
// The colour as settling leaves it, as the gas. a: colour, b: velocity.
fn sim_sink_tint(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    return sim_half(sim_ld(t_a, c) + sim_settle(t_a, t_b, c));
}

// The flow across a cell's side. Each side's flow (outward from cell `c` toward `o`, flux units:
// design units² a second) is the mean of the two cells' (a wall's side: the wall's own motion, so
// nothing crosses a still wall and a moving one pushes the fluid); the divergence is their sum,
// and the mass moves by the same sides less the pressure's push across each (its compact
// difference, as the sweeps solve it: Rhie and Chow). So the mass moves by exactly the flow the
// pressure made, and no chequered pattern can hide between the cells. t: velocity.
fn sim_side_flow(t: texture_2d<f32>, c: vec2<i32>, o: vec2<i32>) -> f32 {
    return sim_side_flow_of(c, o, sim_ld(t, c), sim_ld(t, c + o));
}
// The same, the cell (`here`) and its neighbour (`w`) already read.
fn sim_side_flow_of(c: vec2<i32>, o: vec2<i32>, here: vec4<f32>, w: vec4<f32>) -> f32 {
    let next = c + o;
    let mid = vec2<f32>(c) + 0.5 + 0.5 * vec2<f32>(o);
    let side = sim_place(mid);
    let out_dir = select(side.ey, side.ex, o.y == 0) * f32(o.x + o.y);
    // A ring's inner edge is the body it is round: still for the gas there, as a wall's side.
    if (!sim_inside(next) && sim_is_ring() && next.y < 0) {
        return 0.0;
    }
    if (!sim_inside(next)) {
        return dot(here.xy, out_dir) * side.size;
    }
    if (w.z > 0.5) {
        return dot(sim_solid_v(vec2<f32>(next) + 0.5), out_dir) * side.size;
    }
    return dot(0.5 * (here.xy + w.xy), out_dir) * side.size;
}

// The mass. Each cell holds ρ (1 at rest; kept as ρ − 1, so a new grid is at rest): a liquid
// layer's depth over its rest depth, or the air's density. It moves in two parts. First the flow
// before the pressure's push carries it (`sim_carry_x`, `sim_carry_y`): each side between two
// cells passes the mass that flow sweeps across in the step, `u dt` of the upwind cells along the
// line (whole cells, then a share of the next: a flux of the swept mass, Lin and Rood), at any
// speed. Both cells beside a side work it out alike, so what leaves one arrives in the next and
// the total changes only through an open edge. Nothing crosses into or out of a wall, and a line
// of upwind cells ends at a wall. Then the pressure, solved to undo what that carry packed
// (`cs_sim_begin`), pushes the fluid across each side by the pressure difference there (`sim_mass`),
// and its push is what moves the mass: unsqueezable, the mass is back at rest after every step
// whatever the speed.
//
// The carry never takes from a cell more than it holds, so the mass is kept to the last drop
// however the flow tears at it. Along a line of cells, each side sweeps the fluid from where it
// was a step ago up to the side; a cell ends up with what lay between the places its two sides
// swept from. Where the flow pulls apart by more than a cell a step, those places would cross
// (the side ahead sweeping from behind where the side behind sweeps from), each side would take
// the fluid between them, and a cell would give more than it has. So the sides' reaches are
// first uncrossed (`sim_uncrossed`): no side sweeps from behind where the side behind it does,
// the cells between them end the step empty, and every drop is swept exactly once.
//
// The mass is swept along one way and then along the other (across then down, and the next step
// down then across), so a flow running aslant carries it aslant at any speed. The first sweep
// leaves each cell the fluid of a stretch of its line, 1 + in − out cells long: its volume
// (`sim_carry_first`). The second sweeps that fluid by its volume: a cell the first squeezed to
// half is emptied by half a cell's reach (`sim_swept`, `sim_carry_second`), and its sides are
// uncrossed by those volumes. So a flow that squeezes one way as much as it stretches the other
// (any flow that packs nothing) leaves an even layer even, and both sweeps together never ask a
// cell for more than it holds.
//
// (Before, each side swept as its own flow said, across and down at once, and a cell asked for
// more than it held and was swept in gave only a share; its neighbours, counting on all of it,
// then went below empty and were put back at empty: mass from nowhere. A layer torn open, by a
// hard shake or by its own weight under Gravity 1 falling on a dry patch, made mass every step,
// a thousand times the layer within a second.)

// Whether the fluid can be packed at all (its pressure waves have a speed): sealed, it is at rest
// mass everywhere, always.
fn sim_squeezable() -> bool {
    return u_sim.k2.x > 0.0;
}

// The most cells a side's flow sweeps across in a step.
const SIM_SWEPT_MOST: i32 = 32;

// A cell's mass for the sweep (mass units, ρ h²), and whether fluid can come from it: a wall's
// can't; past an open edge, the still air at rest mass. a: mass (ρ − 1), b: velocity (walls).
fn sim_mass_of(c: vec2<i32>) -> vec2<f32> {
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    if (!sim_inside(c)) {
        if (sim_is_ring() && c.y < 0) {
            return vec2<f32>(0.0, 0.0);
        }
        return vec2<f32>(size * size, 1.0);
    }
    if (sim_ld(t_b, c).z > 0.5) {
        return vec2<f32>(0.0, 0.0);
    }
    return vec2<f32>(max(1.0 + sim_ld(t_a, c).x, 0.0) * size * size, 1.0);
}
// Whether cell `c` holds fluid: inside the grid and no wall. t: velocity.
fn sim_fluid(t: texture_2d<f32>, c: vec2<i32>) -> bool {
    return sim_inside(c) && sim_ld(t, c).z < 0.5;
}
// Whether the side between cell `c` and `c + o` is a wall's: one of the two is a wall (or both
// are, or the body a ring is round). Its reach is the wall's own and no other side's changes
// it. t: velocity.
fn sim_wall_side(t: texture_2d<f32>, c: vec2<i32>, o: vec2<i32>) -> bool {
    let next = c + o;
    if (sim_is_ring() && (c.y < 0 || next.y < 0)) {
        return true;
    }
    return (sim_inside(c) && !sim_fluid(t, c)) || (sim_inside(next) && !sim_fluid(t, next));
}
// How far the flow before the pressure's push carries the fluid across the side between cell `c`
// and `c + o` (`o` +x or +y) this step, in cells toward `c + o` (below 0: back toward `c`); and
// whether the side is a wall's (1). A wall's side moves as the wall does, at most a cell: a wall
// coming on packs the fluid before it (as if that much came out of the wall), one going away
// leaves it thinner. A still wall passes nothing, so a closed box keeps its mass. t: velocity
// before the pressure's push.
fn sim_reach(t: texture_2d<f32>, c: vec2<i32>, o: vec2<i32>) -> vec2<f32> {
    let next = c + o;
    let open_here = sim_fluid(t, c);
    let open_next = sim_fluid(t, next);
    let wall = sim_wall_side(t, c, o);
    if ((!open_here && !open_next) || (sim_is_ring() && (c.y < 0 || next.y < 0))) {
        return vec2<f32>(0.0, f32(wall));
    }
    let flow = select(-sim_side_flow(t, next, -o), sim_side_flow(t, c, o), open_here);
    let side = sim_place(vec2<f32>(c) + 0.5 + 0.5 * vec2<f32>(o)).size;
    let far = flow * u_sim.grid.z / (side * side);
    let most = select(f32(SIM_SWEPT_MOST), 1.0, wall);
    return vec2<f32>(clamp(far, -most, most), f32(wall));
}
// Each cell's sides toward +x and +y: how far the flow reaches across them (x, y) and whether
// they are a wall's (z, w). a: velocity before the pressure's push.
fn sim_reaches(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let x = sim_reach(t_a, c, SIM_X);
    let y = sim_reach(t_a, c, SIM_Y);
    return vec4<f32>(x.x, y.x, x.y, y.y);
}
// The reach of the side between cell `c` and `c + o` as `sim_reaches` kept it (and whether it is
// a wall's). The side on the grid's low edge is worked out here; past the grid's edges, the
// edge's own goes on (the air out there moves as the edge's does). a: the reaches, b: velocity.
fn sim_reach_at(c: vec2<i32>, o: vec2<i32>) -> vec2<f32> {
    let n = sim_n();
    var at = c;
    if (!(sim_is_ring() && o.x == 1)) {
        let along = clamp(dot(c, o), -1, dot(n, o) - 1);
        at = c + (along - dot(c, o)) * o;
    }
    if (dot(at, o) < 0) {
        return sim_reach(t_b, at, o);
    }
    let r = sim_ld(t_a, at);
    return select(r.yw, r.xz, o.x == 1);
}
// How much fluid cell `c` holds for the second sweep, in cells: the stretch of its line the
// first sweep left it (`sim_carry_first`); past the grid, a cell. t: the first sweep's mass and
// volume.
fn sim_volume(t: texture_2d<f32>, c: vec2<i32>) -> f32 {
    if (!sim_inside(c)) {
        return 1.0;
    }
    return sim_ld(t, c).y;
}
// The reach of the side between cell `c` and `c + o`, uncrossed. A side at place x that reaches
// d cells sweeps the fluid from x − d on. Sides further along must sweep from further along:
// where one would sweep from behind where a side behind it does, the two are brought to sweep
// from one place between them (half way between the furthest any side behind sweeps from and
// the nearest any side ahead does, which is each side's own where none cross). A wall's side
// keeps its own reach, and no side sweeps from past a wall's. `by_volume`: for the second
// sweep, the places counted in the fluid the first sweep left each cell (`sim_volume`, in c)
// and not in cells. a: the reaches, b: velocity.
fn sim_uncrossed(c: vec2<i32>, o: vec2<i32>, by_volume: bool) -> f32 {
    let own = sim_reach_at(c, o);
    if (own.y > 0.5) {
        return own.x;
    }
    let most = f32(SIM_SWEPT_MOST);
    // Behind: the least of each side's reach and the fluid between it and this side (what
    // sweeps from the same place as that side does), and the wall's side behind, if one is near.
    var behind = own.x;
    var hi = most;
    var room = 0.0;
    for (var k = 1; k <= 2 * SIM_SWEPT_MOST; k++) {
        if (by_volume) {
            room += sim_volume(t_c, c - (k - 1) * o);
        } else {
            room += 1.0;
        }
        let r = sim_reach_at(c - k * o, o);
        behind = min(behind, room + r.x);
        if (r.y > 0.5) {
            hi = room + r.x;
            break;
        }
        // No side further behind reaches this far.
        if (room - most >= behind) {
            break;
        }
    }
    // Ahead: the most of each side's reach less the fluid between.
    var ahead = own.x;
    var lo = -most;
    room = 0.0;
    for (var k = 1; k <= 2 * SIM_SWEPT_MOST; k++) {
        if (by_volume) {
            room += sim_volume(t_c, c + k * o);
        } else {
            room += 1.0;
        }
        let r = sim_reach_at(c + k * o, o);
        ahead = max(ahead, r.x - room);
        if (r.y > 0.5) {
            lo = r.x - room;
            break;
        }
        if (most - room <= ahead) {
            break;
        }
    }
    // Between the walls' sides: never from behind the one behind, nor from past the one ahead.
    return clamp(0.5 * (behind + ahead), min(lo, hi), hi);
}
// Each cell's side toward `o` (+x or +y), its reach uncrossed (x), and on the grid's low edge
// the side behind the cell too (y; a ring has none toward −x). a: the reaches, b: velocity,
// c: for the second sweep, the first's mass and volume.
fn sim_uncross(pos: vec4<f32>, o: vec2<i32>, by_volume: bool) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    var low = 0.0;
    if (dot(c, o) == 0 && !(sim_is_ring() && o.x == 1)) {
        low = sim_uncrossed(c - o, o, by_volume);
    }
    return vec4<f32>(sim_uncrossed(c, o, by_volume), low, 0.0, 0.0);
}
fn sim_uncross_x(pos: vec4<f32>) -> vec4<f32> {
    return sim_uncross(pos, SIM_X, false);
}
fn sim_uncross_y(pos: vec4<f32>) -> vec4<f32> {
    return sim_uncross(pos, SIM_Y, false);
}
fn sim_uncross2_x(pos: vec4<f32>) -> vec4<f32> {
    return sim_uncross(pos, SIM_X, true);
}
fn sim_uncross2_y(pos: vec4<f32>) -> vec4<f32> {
    return sim_uncross(pos, SIM_Y, true);
}
// The mass that crosses the side between cell `c` and `c + o` toward `c + o` this step (below 0:
// back toward `c`), the flow reaching `far` cells across it: that many upwind cells' mass (whole
// cells, then a share of the next), up to a wall. `by_volume`, the second sweep: that much of
// the upwind cells' fluid, each holding its volume of it (`sim_volume`). A wall's side: that
// share of the fluid cell beside it. a: mass (ρ − 1; the second sweep: and volume),
// b: velocity (walls).
fn sim_swept(c: vec2<i32>, o: vec2<i32>, far: f32, by_volume: bool) -> f32 {
    let next = c + o;
    let open_here = sim_fluid(t_b, c);
    let open_next = sim_fluid(t_b, next);
    if (far == 0.0 || (!open_here && !open_next)) {
        return 0.0;
    }
    if (sim_wall_side(t_b, c, o)) {
        let cell = select(c, next, open_next);
        var holds = 1.0;
        if (by_volume) {
            holds = sim_volume(t_a, cell);
        }
        if (holds <= 0.0) {
            return 0.0;
        }
        // A wall going away takes no more than the cell holds.
        let leaves = (far > 0.0) == open_here;
        let share = select(abs(far), min(abs(far), holds), leaves) / holds;
        return sign(far) * share * sim_mass_of(cell).x;
    }
    var left = abs(far);
    let back = select(o, -o, far > 0.0);
    var at = select(next, c, far > 0.0);
    var swept = 0.0;
    for (var k = 0; k < SIM_SWEPT_MOST; k++) {
        if (left <= 0.0) {
            break;
        }
        let m = sim_mass_of(at);
        if (m.y < 0.5) {
            break;
        }
        var holds = 1.0;
        if (by_volume) {
            holds = sim_volume(t_a, at);
        }
        if (holds > 0.0) {
            swept += m.x * min(left, holds) / holds;
        }
        left -= holds;
        at += back;
    }
    // A floor under the side passes only as much as the water's depth across it (`sim_face`).
    let open = sim_side_open(c, next);
    return select(-swept, swept, far > 0.0) * open;
}
// How far the flow reaches across cell `c`'s two sides along `o`: the side behind it (x) and
// the side ahead (y), uncrossed. c: the sides' reaches, uncrossed (`sim_uncross`).
fn sim_sides_reach(c: vec2<i32>, o: vec2<i32>) -> vec2<f32> {
    let here = sim_ld(t_c, c);
    let before = c - o;
    if (sim_inside(before)) {
        return vec2<f32>(sim_ld(t_c, before).x, here.x);
    }
    return vec2<f32>(here.y, here.x);
}
// The first sweep, along `o` (+x or +y): the mass after the flow before the pressure's push has
// swept it across the cell's two sides that way (x), and the cell's volume, the stretch of its
// line whose fluid it now holds, in cells (y). a: mass (ρ − 1), b: velocity (walls), c: the
// sides' reaches, uncrossed.
fn sim_carry_first(pos: vec4<f32>, o: vec2<i32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c).x;
    if (sim_ld(t_b, c).z > 0.5) {
        return vec4<f32>(here, 1.0, 0.0, 0.0);
    }
    let far = sim_sides_reach(c, o);
    let size = sim_place(pos.xy).size;
    let change = sim_swept(c - o, o, far.x, false) - sim_swept(c, o, far.y, false);
    // (No less than empty: the sums' rounding only.)
    return vec4<f32>(max(here + change / (size * size), -1.0), max(1.0 + far.x - far.y, 0.0),
        0.0, 0.0);
}
fn sim_carry_x(pos: vec4<f32>) -> vec4<f32> {
    return sim_carry_first(pos, SIM_X);
}
fn sim_carry_y(pos: vec4<f32>) -> vec4<f32> {
    return sim_carry_first(pos, SIM_Y);
}
// Whether the walls give back the mass they hold (`Effects::walls_give_back`: a liquid's vessel).
fn sim_walls_give_back() -> bool {
    return u_sim.k10.z > 0.5;
}
// The way wall cell `c` gives back the mass it holds, a cell across or down toward the open
// fluid, as the app fed it (none: it keeps it).
fn sim_way_back(c: vec2<i32>) -> vec2<i32> {
    if (!sim_inside(c) || !sim_walls_give_back()) {
        return vec2<i32>(0);
    }
    return vec2<i32>(round(textureLoad(t_feed, c, 0).yz));
}
// The mass the walls beside cell `c` give it this step: all each holds whose way back leads to
// `c`. a: the first sweep's mass, b: velocity (walls).
fn sim_given_back(c: vec2<i32>) -> f32 {
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    var given = 0.0;
    for (var k = 0; k < 4; k++) {
        let q = c + sides[k];
        if (sim_inside(q) && sim_ld(t_b, q).z > 0.5 && all(q + sim_way_back(q) == c)) {
            given += sim_ld(t_a, q).x;
        }
    }
    return given;
}
// The air the gas poured at `p` brings with it, in a cell holding `mass` (ρ − 1): it comes out at
// rest pressure, so it fills a cell the flow has thinned toward rest, as fast as it is poured, and
// never past it (air at rest or packed, and a sealed fluid, take none). A liquid's vessel
// (`sim_walls_give_back`) is closed and keeps its mass: what is poured there only dyes it.
//
// (Pouring brought gas but no air: at a soft Wave speed the jets blew the air off a record's rim,
// nothing filled the gap, and the gas tore loose from the record in a jagged ring.)
fn sim_poured_air(mass: f32, p: vec2<f32>) -> f32 {
    return max(-mass, 0.0) * (1.0 - exp(-u_sim.grid.z * max(sim_source(p).x, 0.0)));
}
// The second sweep, along `o`: the mass after the flow has swept the fluid the first sweep left
// across the cell's two sides that way. A wall that gives back (`sim_walls_give_back`) passes
// all it holds a cell along its way back and holds what the walls behind it pass on, so the
// fluid of a part of the shape that closes goes back to the fluid that stays, and a cell that
// opens starts at rest. (Until 2026-12-15 a wall held the mean of its open neighbours, so a
// cell a wall leaves started as the fluid round it: the fluid in Swipely's tail was lost as the
// tail closed, the fluid it opened with made up from the dot's, and each swipe the finger had
// packed the tail fuller than it opened, until the dot ran clear.) a: the first sweep's mass
// and volume, b: velocity (walls), c: the sides' reaches, uncrossed by volume.
fn sim_carry_second(pos: vec4<f32>, o: vec2<i32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    if (sim_ld(t_b, c).z > 0.5) {
        if (sim_walls_give_back()) {
            let kept = select(sim_ld(t_a, c).x, 0.0, any(sim_way_back(c) != vec2<i32>(0)));
            return vec4<f32>(kept + sim_given_back(c), 0.0, 0.0, 1.0);
        }
        var sum = 0.0;
        var n = 0.0;
        for (var k = 0; k < 4; k++) {
            let q = c + sides[k];
            if (sim_inside(q) && sim_ld(t_b, q).z < 0.5) {
                sum += sim_ld(t_a, q).x;
                n += 1.0;
            }
        }
        return vec4<f32>(select(sim_ld(t_a, c).x, sum / max(n, 1.0), n > 0.0), 0.0, 0.0, 1.0);
    }
    let far = sim_sides_reach(c, o);
    let size = sim_place(pos.xy).size;
    let change = sim_swept(c - o, o, far.x, true) - sim_swept(c, o, far.y, true);
    var mass = sim_ld(t_a, c).x + change / (size * size);
    if (sim_walls_give_back()) {
        mass += sim_given_back(c);
    } else {
        mass += sim_poured_air(mass, sim_place(pos.xy).p);
    }
    // (No less than empty: the sums' rounding only.)
    return vec4<f32>(max(mass, -1.0), 0.0, 0.0, 1.0);
}
fn sim_carry2_x(pos: vec4<f32>) -> vec4<f32> {
    return sim_carry_second(pos, SIM_X);
}
fn sim_carry2_y(pos: vec4<f32>) -> vec4<f32> {
    return sim_carry_second(pos, SIM_Y);
}
// How much of cell `c` the pressure pushes out across each side this step, in cells' worth of
// rest mass (x +X, y −X, z +Y, w −Y; below 0: in from the next cell), as much as the side
// carries (`sim_faces`). A wall's side passes nothing; past an
// open edge, what is left of the pressure there. a: mass, b: velocity (walls), c: pressure and solid.
fn sim_pushed(c: vec2<i32>) -> vec4<f32> {
    let q = sim_ld(t_c, c).x;
    let k = u_sim.grid.z / (sim_place(vec2<f32>(c) + 0.5).size * sim_place(vec2<f32>(c) + 0.5).size);
    return k * sim_faces(t_a, c) * (q - vec4<f32>(sim_p(t_c, c + SIM_X, q), sim_p(t_c, c - SIM_X, q),
        sim_p(t_c, c + SIM_Y, q), sim_p(t_c, c - SIM_Y, q)) + sim_tilted(c));
}
// Whether the fluid's lift is a tilt (one liquid, as heavy everywhere: a glass tilting) rather
// than a pull on each cell by what it holds (gas rising where there is more of it).
fn sim_lift_tilts() -> bool {
    return u_sim.k10.w > 0.5;
}
// A liquid's pull (Rise), in the pressure's push across each of cell `c`'s sides (x +X, y −X,
// z +Y, w −Y, as `sim_pushed`): a pull along the screen is the level tilting, the pressure's
// own slope `dt` × the pull, so the two meet across the same sides and a layer the pull has
// piled up to its slope stands still. Sealed, a pull as even as this one moves nothing at all.
// (Added to the flow cell by cell, the pull and the pressure's slope never quite cancelled
// along a curved wall, and a thin liquid, pulled, kept streaming round it, faster the thinner:
// Olex 2026-12-18, "get rid of breaking parameters or uncontrollable behaviors".) A wall's
// side passes nothing.
fn sim_tilted(c: vec2<i32>) -> vec4<f32> {
    if (!sim_lift_tilts() || !sim_squeezable()) {
        return vec4<f32>(0.0);
    }
    let at = sim_place(vec2<f32>(c) + 0.5);
    let way = select(at.ey, u_sim.k6.xy, u_sim.k6.z > 0.5);
    let pull = u_sim.grid.z * u_sim.k2.w * way * at.size;
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    let along = array<vec2<f32>, 4>(at.ex, -at.ex, at.ey, -at.ey);
    var out = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        if (sim_fluid(t_b, c + sides[k])) {
            out[k] = dot(pull, along[k]);
        }
    }
    return out;
}
// The share of what cell `c`'s pressure pushes out that it can give: all of it, or all the cell
// holds when the push asks for more (a cell empties, it never goes below empty). Sealed, the
// fluid is at rest mass everywhere and gives whatever the pressure asks.
fn sim_giving(c: vec2<i32>, pushed: vec4<f32>) -> f32 {
    if (!sim_squeezable() || !sim_inside(c) || sim_ld(t_b, c).z > 0.5) {
        return 1.0;
    }
    let out = max(pushed, vec4<f32>(0.0));
    let holds = max(1.0 + sim_ld(t_a, c).x, 0.0);
    return min(1.0, holds / max(out.x + out.y + out.z + out.w, 1e-6));
}
// What the pressure's push moves out of cell `c` across each side this step, in cells' worth of
// rest mass (as `sim_pushed`; below 0: in from the next cell): what the pressure asks, but never
// more than the cell it leaves holds (sealed: all the pressure asks, from any side). (Moved at the upwind cell's own mass, a packed cell gave
// several times what the pressure asked, the next step's pressure pulled it back as hard, and it
// rang, cell against cell, without bound.) a: mass carried (ρ − 1), b: velocity (walls),
// c: pressure.
fn sim_moved(c: vec2<i32>) -> vec4<f32> {
    if (!sim_squeezable()) {
        // Sealed, the fluid gives whatever the pressure asks (c: the pressure).
        return sim_pushed(c);
    }
    let pushed = sim_ld(t_c, c);
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    let own = sim_giving(c, pushed);
    var moved = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let a = pushed[k];
        if (a > 0.0) {
            moved[k] = a * own;
        } else if (a < 0.0 && sim_mass_of(c + sides[k]).y > 0.5) {
            moved[k] = a * sim_giving(c + sides[k], sim_ld(t_c, c + sides[k]));
        }
    }
    return moved;
}
// The mass after the pressure's push: across each side, the pressure difference there moves
// fluid at rest mass, as the sweeps solved it (the sweeps' own sides: a wall's passes nothing, an
// open edge's what is left past it; `sim_moved`). a: mass carried (ρ − 1), b: velocity (walls),
// c: pressure.
fn sim_mass(c: vec2<i32>, solid: f32, moved: vec4<f32>) -> f32 {
    if (!sim_squeezable()) {
        return 0.0;
    }
    let here = sim_ld(t_a, c).x;
    if (solid > 0.5) {
        return here;
    }
    return here - (moved.x + moved.y + moved.z + moved.w);
}

// The flow made incompressible (or, squeezable, pushed by the gas's pressure): the flow the
// pressure's push is. The push moves fluid across each of the cell's sides (`sim_moved`: the very
// mass `sim_mass` moves), and the cell's flow changes by what crossed its two sides along each
// way, over the fluid those sides carry (`sim_faces`). Sealed, or evenly packed, that is the
// pressure's plain slope across the cell.
//
// (Taken as the plain slope everywhere, the flow and the mass came apart where the layer runs
// thin. Under a stiff layer, Gravity 1, a thin or dry cell's pressure is a bare floor's, and
// beside a full cell the slope between them is the whole layer's weight over one cell, for the
// whole step: a push of a hundred cells a step and more, where the mass the pressure moved
// there was a film, or nothing. That flow then swept the deep liquid behind it along, emptied
// more cells, and the layer ran away, its mass growing without bound.) a: mass carried (ρ − 1),
// b: velocity, c: pressure.
fn sim_project(pos: vec4<f32>, here: vec4<f32>, moved: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let at = sim_place(pos.xy);
    let w = sim_faces(t_a, c);
    let carried = vec2<f32>(w.x + w.y, w.z + w.w);
    // Cells' worth across the sides along x and y, as a speed: cells a step, design units a second.
    let crossed = vec2<f32>(moved.x - moved.y, moved.z - moved.w) * at.size / u_sim.grid.z;
    let pushed = select(vec2<f32>(0.0), crossed / carried, carried > vec2<f32>(0.0));
    var v = here.xy + pushed.x * at.ex + pushed.y * at.ey;
    // A cell run dry holds no water, so no flow: its flow fades out as its water does, below
    // SIM_DRY of the rest depth. (Without it a pull the layer can't hold, Rise at a soft Wave
    // speed, drained the top of the shape, and the cells left there, holding nothing to slow,
    // fell at full speed forever: the flow map, and the look drawn from it, streamed on and
    // never settled. Olex 2026-12-18: "get rid of breaking parameters or uncontrollable
    // behaviors".)
    if (sim_squeezable()) {
        v *= clamp((1.0 + sim_ld(t_a, c).x) / SIM_DRY, 0.0, 1.0);
    }
    if (here.z > 0.0) {
        v = mix(v, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(v, here.z, here.w);
}
// Below this share of its rest depth a cell counts as running dry (`sim_project`).
const SIM_DRY: f32 = 0.05;

// What the pressure asks across each cell's sides (`sim_pushed`), for `sim_land` to read: a cell
// needs its own and its four neighbours', each a dozen reads. a: mass carried (ρ − 1), b: velocity
// (walls), c: pressure.
fn sim_push(pos: vec4<f32>) -> vec4<f32> {
    return sim_pushed(vec2<i32>(floor(pos.xy)));
}
// The pressure's push landed: the flow (`sim_project`) and the mass (`sim_mass`) it leaves, by the
// same fluid moved across the same sides, in one pass. a: mass carried (ρ − 1), b: velocity
// (walls), c: what the pressure asks (`sim_push`).
struct SimLanded {
    flow: vec4<f32>,
    mass: f32,
};
fn sim_landed(id: vec2<i32>) -> SimLanded {
    let here = sim_ld(t_b, id);
    let moved = sim_moved(id);
    var out: SimLanded;
    out.flow = sim_project(vec4<f32>(vec2<f32>(id) + 0.5, 0.0, 1.0), here, moved);
    out.mass = sim_mass(id, here.z, moved);
    return out;
}
@compute @workgroup_size(8, 8)
fn cs_sim_land(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    let l = sim_landed(c);
    textureStore(o_0, c, l.flow);
    textureStore(o_2, c, vec4<f32>(l.mass, 0.0, 0.0, 1.0));
}
// The same, and what shaders read of a gas made anew each step (`sim_dye`, `sim_out`: nothing of it
// to carry), a liquid's.
@compute @workgroup_size(8, 8)
fn cs_sim_land_anew(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    let l = sim_landed(c);
    textureStore(o_0, c, l.flow);
    textureStore(o_2, c, vec4<f32>(l.mass, 0.0, 0.0, 1.0));
    let poured = u_sim.grid.z * max(sim_source(sim_place(vec2<f32>(c) + 0.5).p).x, 0.0);
    let gas = poured * (1.0 - l.flow.z);
    textureStore(o_3, c, vec4<f32>(gas * max(1.0 + l.mass, 0.0), l.flow.xy, 0.0));
}

// The gas and its colour carried (as `sim_dye`) in one pass: both come from the same place
// along the same path. The colour is red, green and blue times the coloured gas, and that gas; what
// a source pours has its own (`gas_colour`), and gases of two colours that meet mix, as their
// amounts say. a: gas, b: velocity, d: colour.
@compute @workgroup_size(8, 8)
fn cs_sim_dye_tint(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    let pos = vec2<f32>(c) + 0.5;
    let dt = u_sim.grid.z;
    let at = sim_place(pos);
    let v = sim_ld(t_b, c);
    // (Nothing is in the solid.)
    if (sim_holds(v.z) <= 0.0) {
        textureStore(o_2, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        textureStore(o_3, c, vec4<f32>(0.0));
        return;
    }
    let came = sim_outside(t_b, sim_back(t_b, pos, v.xy, dt));
    let keeps = exp(-u_sim.k.y * dt);
    let poured = dt * max(sim_source(at.p).x, 0.0);
    let col = gas_colour(at.p);
    let share = clamp(col.a, 0.0, 1.0);
    let read = sim_sharp2(came);
    let gas = read.gas * keeps + poured;
    let tint = read.tint * keeps
        + poured * share * vec4<f32>(clamp(col.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    textureStore(o_2, c, vec4<f32>(max(gas, 0.0) * sim_holds(v.z), 0.0, 0.0, 1.0));
    textureStore(o_3, c, sim_half(tint * sim_holds(v.z)));
}
// An amount (none below 0) as the half float nearest it, for the colour's grid. (A card may cut off what a
// half float can't hold instead: at two or three steps a frame, each a few stages of blur, the colour
// would have lost a good part of itself a second and the gas turned plain.)
fn sim_half(v: vec4<f32>) -> vec4<f32> {
    let near = (bitcast<vec4<u32>>(clamp(v, vec4<f32>(0.0), vec4<f32>(SIM_HALF_MOST))) + 0x1000u) & vec4<u32>(0xffffe000u);
    return bitcast<vec4<f32>>(near);
}
const SIM_HALF_MOST: f32 = 65504.0;
// Gas so thin that it can't be seen: under a tenth of an 8-bit step, lit as hard as any look does.
const SIM_FAINT: f32 = 1e-5;
// The gas and its colour at `p`, each as `sim_sharp` reads it. a: gas, b: velocity (walls), d:
// colour.
struct SimGas {
    gas: f32,
    tint: vec4<f32>,
};
fn sim_sharp2(p: vec2<f32>) -> SimGas {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let g = vec4<f32>(sim_far(t_a, i, 0.0).x, sim_far(t_a, i + SIM_X, 0.0).x,
        sim_far(t_a, i + SIM_Y, 0.0).x, sim_far(t_a, i + SIM_X + SIM_Y, 0.0).x);
    let t0 = sim_far(t_d, i, 0.0);
    let t1 = sim_far(t_d, i + SIM_X, 0.0);
    let t2 = sim_far(t_d, i + SIM_Y, 0.0);
    let t3 = sim_far(t_d, i + SIM_X + SIM_Y, 0.0);
    var out: SimGas;
    let open = sim_open_then(t_b, i, f);
    // (Hardly any gas is read straight-line too: the cubic's twenty-four cells more show nothing.)
    let most = max(max(g.x, g.y), max(g.z, g.w));
    if (min(min(open.x, open.y), min(open.z, open.w)) < 1.0 || most < SIM_FAINT) {
        let w = sim_near(open, f);
        out.gas = dot(g, w);
        out.tint = t0 * w.x + t1 * w.y + t2 * w.z + t3 * w.w;
        return out;
    }
    out.gas = sim_cubic(t_a, i, f, array<vec4<f32>, 4>(vec4<f32>(g.x), vec4<f32>(g.y), vec4<f32>(g.z), vec4<f32>(g.w)), 0.0).x;
    out.tint = sim_cubic(t_d, i, f, array<vec4<f32>, 4>(t0, t1, t2, t3), 0.0);
    return out;
}
// A stage of the gas's and its colour's blur (`sim_spread`), both in one pass: the same sides
// and the same flow, the colour mixing by `k6.w` besides the gas's spread. a: the gas a stage before, b: velocity (`sim_blur_wall`), c: the gas the stage before that, d and
// e: the colour alike.
@compute @workgroup_size(8, 8)
fn cs_sim_spread_both(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    let v = sim_ld(t_b, c);
    if (sim_blur_wall(v) >= 1.0) {
        textureStore(o_2, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        textureStore(o_3, c, vec4<f32>(0.0));
        return;
    }
    let gas = sim_ld(t_a, c).x;
    let tint = sim_ld(t_d, c);
    let own = sim_spread_at(c, v);
    let more = u_sim.k6.w;
    let sides = array<vec2<i32>, 4>(SIM_X, -SIM_X, SIM_Y, -SIM_Y);
    var gases = 0.0;
    var tints = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let n = c + sides[k];
        if (!sim_inside(n)) {
            if (!(sim_is_ring() && n.y < 0)) {
                gases -= own * gas;
                tints -= (own + more) * tint;
            }
            continue;
        }
        let w = sim_ld(t_b, n);
        let side = 0.5 * (own + sim_spread_at(n, w));
        let open = 1.0 - sim_blur_wall(w);
        gases += side * open * (sim_ld(t_a, n).x - gas);
        tints += (side + more) * open * (sim_ld(t_d, n) - tint);
    }
    let size = sim_place(vec2<f32>(c) + 0.5).size;
    let by = u_sim.k11.z * u_sim.grid.z / (size * size) * (1.0 - sim_blur_wall(v));
    let g = u_sim.k11.x * gas + u_sim.k11.y * sim_ld(t_c, c).x + by * gases;
    let t = u_sim.k11.x * tint + u_sim.k11.y * sim_ld(t_e, c) + by * tints;
    textureStore(o_2, c, vec4<f32>(max(g, 0.0), 0.0, 0.0, 1.0));
    textureStore(o_3, c, sim_half(t));
}
// What shaders read of a coloured gas (`sim_out`) and of its colour (`sim_hue_of`) in one pass. a: gas, b: velocity,
// c: mass (ρ − 1), d: colour.
@compute @workgroup_size(8, 8)
fn cs_sim_shown(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (any(c >= sim_n())) {
        return;
    }
    textureStore(o_3, c, sim_out(vec4<f32>(vec2<f32>(c) + 0.5, 0.0, 1.0)));
    textureStore(o_hue, c, sim_hue_of(sim_ld(t_d, c), sim_ld(t_a, c).x));
}
