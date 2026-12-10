// The passes. Grids, in full floats: velocity (x, y in design units a second, the world's; solid;
// the energy the last carry smoothed away), aux (divergence, spin, solid, gas), pressure, gas
// (density); and the one shaders read, in half floats (density, flow in design units a second,
// spin).
fn sim_n() -> vec2<i32> {
    return vec2<i32>(u_sim.grid.xy);
}
fn sim_is_ring() -> bool {
    return u_sim.ring.x > 0.5;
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
// The grid moves and grows with what it is round (a record sliding and scaling between pages):
// the velocity, in design units a second, of the grid's own place at `p` in design units.
fn sim_frame(p: vec2<f32>) -> vec2<f32> {
    return u_sim.k3.zw + u_sim.k2.y * (p - u_sim.rect.xy);
}
// A velocity in design units a second at place `at`, in cells a second along the grid.
fn sim_cells(at: SimPlace, w: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(w, at.ex), dot(w, at.ey)) / at.size;
}
// How fast gas flowing at `v` (design units a second, the world's) at `g` crosses the grid, in
// cells a second: gas standing still in the world drifts the other way through a moving grid.
fn sim_glide(g: vec2<f32>, v: vec2<f32>) -> vec2<f32> {
    let at = sim_place(g);
    return sim_cells(at, v - sim_frame(at.p));
}
// The solid's velocity at `g` (design units a second): it moves with the grid and spins round
// the grid's middle, so a moving, growing or spinning solid pushes and drags the gas.
fn sim_solid_v(g: vec2<f32>) -> vec2<f32> {
    let at = sim_place(g);
    let mid = select(u_sim.rect.xy + 0.5 * u_sim.rect.zw, u_sim.rect.xy, sim_is_ring());
    let d = at.p - mid;
    return sim_frame(at.p) + u_sim.k4.x * vec2<f32>(-d.y, d.x);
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
fn sim_at(t: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(sim_ld(t, i), sim_ld(t, i + vec2<i32>(1, 0)), f.x);
    let b = mix(sim_ld(t, i + vec2<i32>(0, 1)), sim_ld(t, i + vec2<i32>(1, 1)), f.x);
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
fn sim_sharp(t: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let wx = sim_cr(f.x);
    let wy = sim_cr(f.y);
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        var row = vec4<f32>(0.0);
        for (var x = 0; x < 4; x++) {
            row += wx[x] * sim_ld(t, i + vec2<i32>(x - 1, y - 1));
        }
        sum += wy[y] * row;
    }
    let a = sim_ld(t, i);
    let b = sim_ld(t, i + vec2<i32>(1, 0));
    let c = sim_ld(t, i + vec2<i32>(0, 1));
    let d = sim_ld(t, i + vec2<i32>(1, 1));
    return clamp(sum, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
}
// Where the flow at `p` came from `dt` ago, traced back in hops of at most a cell (fast gas takes
// more hops, up to 8), so it never jumps over a wall or a swirl. `t`: the velocity, `v` the
// flow at `p` (design units a second, the world's): through a moving grid it travels at its
// velocity less the grid's own.
fn sim_back(t: texture_2d<f32>, p: vec2<f32>, v: vec2<f32>, dt: f32) -> vec2<f32> {
    var w = sim_glide(p, v);
    let hops = clamp(ceil(length(w) * dt), 1.0, 8.0);
    let h = dt / hops;
    var at = p;
    for (var i = 0; i < 8; i++) {
        if (f32(i) >= hops) {
            break;
        }
        at -= h * w;
        w = sim_glide(at, sim_at(t, at).xy);
    }
    return at;
}
const SIM_X = vec2<i32>(1, 0);
const SIM_Y = vec2<i32>(0, 1);

// How near a wall a cell is: its neighbours' most solid.
fn sim_wall(solid: texture_2d<f32>, c: vec2<i32>, ch: i32) -> f32 {
    return max(
        max(sim_ld(solid, c + SIM_X)[ch], sim_ld(solid, c - SIM_X)[ch]),
        max(sim_ld(solid, c + SIM_Y)[ch], sim_ld(solid, c - SIM_Y)[ch]),
    );
}

// Drag, eddies kept spinning, the app's sources and forces, the gas rising, and grip along walls.
// a: velocity, b: aux.
//
// Eddies are kept spinning (vorticity confinement) with at most `share` of the energy the carry's
// smoothing took from this cell: they last, and the gas never gains energy it wasn't given.
// (Drag's is the gas's own friction, gone for good: a hard push dies away.)
@fragment
fn sim_force(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let dt = u_sim.grid.z;
    let at = sim_place(pos.xy);
    let here = sim_ld(t_a, c);
    let aux = sim_ld(t_b, c);
    var v = here.xy * exp(-u_sim.k.z * dt);
    let lost = here.w;

    let grad = vec2<f32>(
        abs(sim_ld(t_b, c + SIM_X).y) - abs(sim_ld(t_b, c - SIM_X).y),
        abs(sim_ld(t_b, c + SIM_Y).y) - abs(sim_ld(t_b, c - SIM_Y).y),
    ) * 0.5;
    let n = grad / (length(grad) + 1e-5);
    let turn = dt * u_sim.k.x * vec2<f32>(n.y, -n.x) * aux.y * at.size;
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

    let src = gas_source(at.p);
    // Gas rises along the grid's y.
    let lift = u_sim.k2.w * aux.w * at.ey;
    v += dt * (src.yz + lift);
    // Flow along a wall is held to the wall's own motion (a still wall slows it, a spinning one
    // drags it round).
    let wall_v = sim_solid_v(pos.xy);
    v = mix(wall_v, v, exp(-u_sim.k2.z * dt * sim_wall(t_b, c, 2)));
    let solid = clamp(src.w, 0.0, 1.0);
    return vec4<f32>(mix(v, wall_v, solid), solid, 0.0);
}

// The flow carried along itself, sharp. What the carry smoothed away (the energy at the point
// it came from, less the energy that arrived) is kept for the next step's swirl. a: velocity.
@fragment
fn sim_advect(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let here = sim_ld(t_a, vec2<i32>(floor(pos.xy)));
    let came = sim_back(t_a, pos.xy, here.xy, u_sim.grid.z);
    let v = sim_sharp(t_a, came).xy;
    // The energy where it came from, read the same way as the flow (each cell's own).
    let q = came - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let e = mix(
        mix(sim_e(i), sim_e(i + SIM_X), f.x),
        mix(sim_e(i + SIM_Y), sim_e(i + vec2<i32>(1, 1)), f.x),
        f.y,
    );
    let lost = max(e - dot(v, v), 0.0);
    var moved = v;
    if (here.z > 0.0) {
        moved = mix(v, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(moved, here.z, lost);
}
// A cell's energy in the gas: none in a solid, whose motion is the wall's, not the gas's (a
// record sweeping by would else count its own speed as energy the carry lost, and swirl would put
// it into the gas).
fn sim_e(c: vec2<i32>) -> f32 {
    let v = sim_ld(t_a, c);
    return dot(v.xy, v.xy) * (1.0 - v.z);
}

// A neighbour's velocity: the wall's own in a wall, the cell's own past the edge (gas leaves
// freely).
fn sim_vel(t: texture_2d<f32>, c: vec2<i32>, own: vec2<f32>) -> vec2<f32> {
    if (!sim_inside(c)) {
        return own;
    }
    let v = sim_ld(t, c);
    if (v.z > 0.0) {
        return mix(v.xy, sim_solid_v(vec2<f32>(c) + 0.5), v.z);
    }
    return v.xy;
}

// Divergence, spin, solid and gas. a: velocity, b: gas.
@fragment
fn sim_div(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let r = sim_vel(t_a, c + SIM_X, here.xy);
    let l = sim_vel(t_a, c - SIM_X, here.xy);
    let u = sim_vel(t_a, c + SIM_Y, here.xy);
    let d = sim_vel(t_a, c - SIM_Y, here.xy);
    let fr = sim_flux(c + SIM_X, r);
    let fl = sim_flux(c - SIM_X, l);
    let fu = sim_flux(c + SIM_Y, u);
    let fd = sim_flux(c - SIM_Y, d);
    let div = 0.5 * ((fr.x - fl.x) + (fu.y - fd.y));
    let size = sim_place(pos.xy).size;
    let spin = 0.5 * ((fr.y - fl.y) - (fu.x - fd.x)) / (size * size);
    return vec4<f32>(div, spin, here.z, sim_ld(t_b, c).x);
}

// A neighbour's pressure: none past the edge (open), the cell's own in a wall.
fn sim_p(t: texture_2d<f32>, solid: texture_2d<f32>, c: vec2<i32>, own: f32, solid_ch: i32) -> f32 {
    if (!sim_inside(c)) {
        return 0.0;
    }
    let s = sim_ld(solid, c)[solid_ch];
    return mix(sim_ld(t, c).x, own, s);
}

// The pressure the step starts from, kept beside the one being solved: a squeezable gas's
// pressure is how packed it is, so it rides the flow as the gas does. a: pressure, b: velocity.
@fragment
fn sim_hold(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let p = sim_ld(t_a, c).x;
    let came = sim_back(t_b, pos.xy, sim_ld(t_b, c).xy, u_sim.grid.z);
    return vec4<f32>(p, sim_at(t_a, came).x, 0.0, 0.0);
}

// Half a sweep of the pressure, over-relaxed: the cells of one colour of a chessboard move past
// what their neighbours ask by the over-relaxation, the others are kept. Red then black is one
// Gauss-Seidel sweep, which settles far faster than Jacobi's. a: pressure (and the step's
// starting pressure), b: aux.
//
// The pressure q makes the flow v − ∇q. Unsqueezable, it takes all the divergence away:
// ∇²q = div. Squeezable (`soft` = 1 / (c dt)² above 0), the flow is a gas whose pressure rises
// as it is crushed, solved for the end of the step (implicitly, so stable at any softness):
// ∇²q − soft q = div − soft q₀, q₀ the pressure the step started with. What is left squeezed,
// div − ∇²q = −soft (q − q₀), is how fast the pressure rose: the gas packs by just that.
fn sim_sweep(pos: vec4<f32>, colour: i32) -> vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let p = here.x;
    if (((c.x + c.y) & 1) != colour) {
        return here;
    }
    let soft = u_sim.k2.x;
    let sum = sim_p(t_a, t_b, c + SIM_X, p, 2) + sim_p(t_a, t_b, c - SIM_X, p, 2)
        + sim_p(t_a, t_b, c + SIM_Y, p, 2) + sim_p(t_a, t_b, c - SIM_Y, p, 2);
    let settled = (sum - sim_ld(t_b, c).x + soft * here.y) / (4.0 + soft);
    return vec4<f32>(mix(p, settled, u_sim.k3.y), here.y, 0.0, 0.0);
}
@fragment
fn sim_red(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return sim_sweep(pos, 0);
}
@fragment
fn sim_black(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return sim_sweep(pos, 1);
}

// The flow made incompressible (or, squeezable, pushed by the gas's pressure). a: velocity,
// b: pressure.
@fragment
fn sim_project(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let p = sim_ld(t_b, c).x;
    let grad = vec2<f32>(
        sim_p(t_b, t_a, c + SIM_X, p, 2) - sim_p(t_b, t_a, c - SIM_X, p, 2),
        sim_p(t_b, t_a, c + SIM_Y, p, 2) - sim_p(t_b, t_a, c - SIM_Y, p, 2),
    ) * 0.5;
    let at = sim_place(pos.xy);
    var v = here.xy - (grad.x * at.ex + grad.y * at.ey) / at.size;
    if (here.z > 0.0) {
        v = mix(v, sim_solid_v(pos.xy), here.z);
    }
    return vec4<f32>(v, here.z, here.w);
}

// The gas carried along the flow (sharp), blurring by `spread`, fading, and what the sources add.
// a: gas, b: velocity.
@fragment
fn sim_dye(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let dt = u_sim.grid.z;
    let c = vec2<i32>(floor(pos.xy));
    let at = sim_place(pos.xy);
    let v = sim_ld(t_b, c);
    let came = sim_back(t_b, pos.xy, v.xy, dt);
    var g = sim_sharp(t_a, came).x;
    // Spread: the gas blurs, an explicit step kept within its stable reach (a quarter a step).
    let around = sim_ld(t_a, c + SIM_X).x + sim_ld(t_a, c - SIM_X).x + sim_ld(t_a, c + SIM_Y).x
        + sim_ld(t_a, c - SIM_Y).x - 4.0 * sim_ld(t_a, c).x;
    g += min(u_sim.k3.x * dt / (at.size * at.size), 0.24) * around;
    g = g * exp(-u_sim.k.y * dt) + dt * max(gas_source(at.p).x, 0.0);
    return vec4<f32>(max(g, 0.0) * (1.0 - v.z), 0.0, 0.0, 1.0);
}
// A squeezable gas packed where the flow was squeezed together and thinned where it spread
// apart, dg/dt = −g div, by what the pressure solve left squeezed: the one measure the pressure
// pushes back on, so no packing goes unresisted (the flow's own divergence, read across two
// cells, misses a chequered packing that the pressure can't see). a: gas, b: pressure.
@fragment
fn sim_pack(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let here = sim_ld(t_a, c);
    let p = sim_ld(t_b, c);
    let size = sim_place(pos.xy).size;
    return vec4<f32>(here.x * exp(u_sim.grid.z * u_sim.k2.x * (p.x - p.y) / (size * size)), here.yzw);
}
// What shaders read. a: gas, b: velocity.
@fragment
fn sim_out(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(pos.xy));
    let at = sim_place(pos.xy);
    let fr = sim_flux(c + SIM_X, sim_ld(t_b, c + SIM_X).xy);
    let fl = sim_flux(c - SIM_X, sim_ld(t_b, c - SIM_X).xy);
    let fu = sim_flux(c + SIM_Y, sim_ld(t_b, c + SIM_Y).xy);
    let fd = sim_flux(c - SIM_Y, sim_ld(t_b, c - SIM_Y).xy);
    let spin = 0.5 * ((fr.y - fl.y) - (fu.x - fd.x)) / (at.size * at.size);
    return vec4<f32>(sim_ld(t_a, c).x, sim_ld(t_b, c).xy, spin);
}
