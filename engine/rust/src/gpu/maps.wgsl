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
    // the flow map's unit in radii (the pushes' own, a size on the screen, so the look's glow
    // from the flow follows how fast it is there, whatever the grid is), unused, the first field that starts afresh (a new bucket's), the field the pour
    // pours into
    k4: vec4<f32>,
    // how many liquids pour (the base liquid and the buckets: the fields' 0 to that less 1), how
    // many substeps the ink is carried in this frame, which way it goes first (0 across, 1 down),
    // how much of the difference the water levels out across a side in a substep: where the
    // cell-centred flow has gathered more water in one cell than the next, it flows back, as the
    // water's weight would push it (the flow itself never sees a cell's worth of it)
    k5: vec4<f32>,
    // The base liquid: its colour times its dye (sRGB).
    base_col: vec4<f32>,
    // Each liquid, the base's first and then each poured one's (the fields' 0 on): its dye, dye
    // times glow.
    liq: array<vec4<f32>, 10>,
    // The thin film on the liquid: there is none (0), or 1 and the share of it the liquid carries
    // (1 to 2), how much its thickness follows the liquid's
    // depth, how much stirring stretches it thinner, how fast it evens out (a share a second; 0 never)
    film: vec4<f32>,
    // How far the pour moved since the last step, to where it is now (x, y: radii).
    pour_way: vec4<f32>,
};
// The water's liquids, each cell: how much of the water each poured liquid is (its share), and
// nothing else of what it is: its dye and glow are
// worked out from the shares where they are used, from what each liquid is now (u.liq:
// read live, so changing a liquid changes all of it in the water). The rest of the water, 1 less
// what's poured, is the base liquid. So liquids that are the same are the same in the water
// whatever their shares, to the bit, and nothing carried apart from its share can drift from it.
// (Olex 2026-12-14: with every bucket set as the base, where they met the water "boiled": each
// liquid's surface tension was carried beside its share, each corrected on its own, and the two
// drifting apart pulled the surface a cell at a time.)
//   0: the base liquid poured in a colour of its own: its share times that colour (sRGB), its
//      share
//   1 to 8: each bucket there is (k5.x less 1 of them), alike
// How much water the cell holds, as the carry moves it (1 at rest), has a grid of its own
// (`t_water`): each layer holds its liquid's share times it, so it moves as its share of the
// water. Each field's a layer of one texture array, so a bucket more costs a layer, and any number of
// them mixes alike. (Until 2026-12-14 oily liquids were kept apart and two reagents reacted
// too: Olex, "lets take them out and focus on mixing just liquids".)
const POURED: i32 = 9;
// The furthest the flow sweeps the water through a side in one substep, cells (a hair under a whole
// number: whole cells and a part of the next). The substeps are counted for less (liquid.rs's
// REACH): it holds only a flow that sped up since.
const MOST_REACH: f32 = 3.999;
// The most a cell gives across a side in a substep by levelling out, spreading and half of what the
// flow evens out, of the difference (at a half a cell-wide ripple turns over whole).
const EVENED_MOST: f32 = 0.45;
@group(0) @binding(0) var<uniform> u: Maps;
// The flow (depth, flow in radii a second, spin), what was fed (x: wall), the surface (x: its height, y: the
// shear the water remembers, a second, z: how much thicker than laid the thin film is, a share) as the last step left it (or, for the maps, as this one did).
@group(0) @binding(1) var t_read: texture_2d<f32>;
@group(0) @binding(2) var t_fed: texture_2d<f32>;
@group(0) @binding(4) var t_hgt: texture_2d<f32>;
@group(0) @binding(5) var o_dye: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(6) var o_hgt: texture_storage_2d<rgba32float, write>;
@group(0) @binding(7) var o_flow: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(8) var o_ink: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(9) var o_height: texture_storage_2d<rgba8unorm, write>;
// Every field a carry reads (cs_step: the last substep's; cs_ink: carried along the first way),
// a layer each.
@group(0) @binding(21) var t_src: texture_2d_array<f32>;
// And the water, each cell.
@group(0) @binding(22) var t_water: texture_2d<f32>;
@group(0) @binding(23) var o_water: texture_storage_2d<r32float, write>;
// What passes each cell's side to the next cell across (layer 0) and down (1), the same for
// every substep of a frame (cs_surface works it out once): x how far the flow sweeps through it
// a substep, cells; y how much of what flows a floor under the side lets through (0 where
// either cell is a wall), below 0 where the cell behind the one it flows from is a wall.
@group(0) @binding(24) var t_sides: texture_2d_array<f32>;
@group(0) @binding(25) var o_sides: texture_storage_2d_array<rg32float, write>;
// As their bits: the fastest the liquid flows, and the most of a cell its flow takes out of it
// through its two sides along one way, both cells a second (cs_fastest).
@group(0) @binding(11) var<storage, read_write> fastest: array<atomic<u32>, 2>;
// Every field, for cs_maps, as this step left them (a layer each).
@group(0) @binding(20) var t_f: texture_2d_array<f32>;

const VEL: f32 = 6.0;
const SLOPE: f32 = 2.0;
const H_REF: f32 = 0.13;
const SOLID: f32 = 6.0;
// The shear the flow map's alpha holds at its most (254), a second, read as its square root
// (the look's STIR_MOST).
const STIR_MOST: f32 = 80.0;
// How many times what flows through a pour is taken over by it as it crosses it.
const PASSED: f32 = 8.0;
// At how many points along the way water came in a substep the pour is read (`poured_into`): it
// comes up to four cells in one.
const POUR_POINTS: i32 = 4;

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
// How much of cell `c` the text's shallows cover (what was fed, w).
fn cover_at(c: vec2<i32>) -> f32 {
    return clamp(textureLoad(t_fed, c, 0).w, 0.0, 1.0);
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

// How much of a reading at `p` (`between`) is the liquid's: 1 where all the cells it reads are open.
fn open_round(p: vec2<f32>) -> f32 {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    var wt = 0.0;
    for (var k = 0; k < 4; k++) {
        let d = vec2<i32>(k & 1, k >> 1u);
        let w = select(1.0 - f.x, f.x, d.x == 1) * select(1.0 - f.y, f.y, d.y == 1);
        wt += w * select(0.0, 1.0, open(i + d));
    }
    return min(wt, 1.0);
}

// The surface beside a wall is fitted to the open cells round it (`by_wall`): its slope to those within
// this many H_REF, a size on the screen whatever the cells, and at least three cells;
const FIT_WIDE: f32 = 5.5;
// at most this many places each way;
const FIT_MOST: f32 = 7.0;
// and its height to those this near, cells.
const FIT_NEAR: f32 = 3.0;
// A cell this near a wall is beside it, cells: the stair is felt that far in.
const FIT_FROM: f32 = 2.5;
// Cell `c`'s height, and what its thin film has besides what that depth makes of it (`film_deep`): the
// film shown is the one the depth shown makes, and this.
fn over(c: vec2<i32>) -> vec2<f32> {
    let v = textureLoad(t_hgt, c, 0);
    return vec2<f32>(v.x, select(0.0, v.z - film_deep(v.x / u.k3.x), u.film.x > 0.5));
}
// The surface at cell `c` by a wall, or in one: its slope (x, y: a unit of height over a radius) and
// height and film (z, w: `over`), off the planes that lie closest to all the open cells round it, the nearer the more.
// The wall takes the cells one side of `c`, and along a round or slanted edge it takes other ones at
// each step of its stair, and the liquid runs unevenly over those steps; a difference between two
// places, one of them in the wall, and the one cell's own height jumped from cell to cell, and the
// light on them broke the edge into teeth a cell wide.
fn by_wall(c: vec2<i32>, span: f32) -> vec4<f32> {
    let reach = max(FIT_WIDE * span, 3.0);
    let step = max(i32(ceil(reach / FIT_MOST)), 1);
    let far = i32(floor(reach / f32(step)));
    var n = 0.0;
    var m = vec2<f32>(0.0);
    // Of the height (x) and the film (y).
    var h = vec2<f32>(0.0);
    var dd = vec3<f32>(0.0);
    var dx = vec2<f32>(0.0);
    var dy = vec2<f32>(0.0);
    // The near ones': their height and film, their middle, and how much.
    var near = vec4<f32>(0.0);
    var much = 0.0;
    for (var y = -far; y <= far; y++) {
        for (var x = -far; x <= far; x++) {
            let o = vec2<i32>(x, y) * step;
            let d = vec2<f32>(o);
            let part = 1.0 - dot(d, d) / ((reach + 1.0) * (reach + 1.0));
            if (part <= 0.0 || !open(c + o)) {
                continue;
            }
            let w = part * part;
            let v = over(c + o);
            n += w;
            m += w * d;
            h += w * v;
            dd += w * vec3<f32>(d.x * d.x, d.y * d.y, d.x * d.y);
            dx += w * d.x * v;
            dy += w * d.y * v;
            let close = max(1.0 - dot(d, d) / (FIT_NEAR * FIT_NEAR), 0.0);
            near += close * close * vec4<f32>(v, d);
            much += close * close;
        }
    }
    if (n <= 0.0) {
        return vec4<f32>(0.0);
    }
    let xx = dd.x - m.x * m.x / n;
    let yy = dd.y - m.y * m.y / n;
    let xy = dd.z - m.x * m.y / n;
    let rx = dx - m.x * h / n;
    let ry = dy - m.y * h / n;
    let det = xx * yy - xy * xy;
    // How both change across and down. (All in one line: along it alone.)
    var gx = rx / max(xx + yy, 1e-6);
    var gy = ry / max(xx + yy, 1e-6);
    if (det > 1e-4 * (xx + yy) * (xx + yy)) {
        gx = (yy * rx - xy * ry) / det;
        gy = (xx * ry - xy * rx) / det;
    }
    // (None near: a wall further off, past the shape.)
    var at = (h - gx * m.x - gy * m.y) / n;
    if (much > 1e-6) {
        at = (near.xy - gx * near.z - gy * near.w) / much;
    }
    return vec4<f32>(vec2<f32>(gx.x, gy.x) * span / H_REF, at);
}

// How thick the liquid shows (0 dry, 0.5 at rest, 1 the most) that stands `past` its rest depth.
fn thick_of(past: f32) -> f32 {
    let thick = 0.5 + soft_limit(past * 0.8, 0.5, u.k.z);
    // Never above the water that is there, so a cell run dry reads as dry, not as soft_limit's last
    // sliver of depth.
    return select(thick, min(thick, 0.5 + 0.5 * past), past < 0.0);
}

// How much of the shear remakes the thin film: a share of the way to what the depth and the stir make
// of it, for each radius a radius slides at a fast stream's shear, and less in proportion slower. So a
// stirred film is made anew, folded as it goes, and as the liquid calms it keeps its swirls and is
// only carried.
const FILM_REMADE: f32 = 0.25;
// The shear of a fast stream, a second (the look's FLOW_SHEAR).
const FILM_SHEAR: f32 = 20.0;
// How much thicker than laid the depth alone makes the film where the liquid stands `past` its rest depth.
fn film_deep(past: f32) -> f32 {
    return mix(1.0, 2.0 * thick_of(past), u.film.y) - 1.0;
}
// The thin film over cell `c`, `deep` (1 at rest) and sheared `shear` a second now, `kept` lately, that
// was `was` thicker than laid where it came from, a step on.
fn film_on(was: f32, deep: f32, shear: f32, kept: f32, dt: f32) -> f32 {
    if (u.film.x < 0.5) {
        return 0.0;
    }
    let made = (1.0 + film_deep(deep - 1.0)) / (1.0 + u.film.z * kept / FILM_SHEAR) - 1.0;
    let stirred = was + (made - was) * (1.0 - exp(-FILM_REMADE * shear * shear / FILM_SHEAR * dt));
    // What the liquid doesn't carry of it is as thick as the depth and the stir make it right now.
    return mix(made, stirred * exp(-u.film.w * dt), u.film.x - 1.0);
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

// The surface where the liquid stands: its depth over the layer's rest depth (radii), flat over
// the walls. Nothing else moves it: a swirl on a level layer leaves the surface level. And the
// shear the water remembers: carried with it, easing toward the shear where it is now over k3.y
// seconds, as ink stretched on its way still shows it. A swirl's water flows on through the spots
// where its own shear and a neighbour's cancel, so those spots remember the shear it came
// through. Once a frame, before the ink's substeps, with the sides they carry it through (`side`).
@compute @workgroup_size(8, 8)
fn cs_surface(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    textureStore(o_sides, c, 0, side(c, vec2<i32>(1, 0)));
    textureStore(o_sides, c, 1, side(c, vec2<i32>(0, 1)));
    if (!open(c)) {
        textureStore(o_hgt, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        return;
    }
    // The water's own, which a floor under the text doesn't push off (`cs_sim_begin`); the look draws
    // the text's dip at each pixel (`shoal`).
    let dt = u.grid.w;
    let h = (textureLoad(t_read, c, 0).x - 1.0) * u.k3.x;
    let flow = textureLoad(t_read, c, 0).yz;
    let trail = vec2<f32>(c) + 0.5 - flow * dt / u.grid.z;
    let was = between(t_hgt, trail, c);
    let shear = shear_at(c);
    let kept = was.y + (shear - was.y) * (1.0 - exp(-dt / max(u.k3.y, 1e-3)));
    let film = film_on(was.z, textureLoad(t_read, c, 0).x, shear, kept, dt);
    textureStore(o_hgt, c, vec4<f32>(h, kept, film, 1.0));
}

// The ink carried by the flow along one way, spread and poured in (cs_ink carries it along the
// other).
@compute @workgroup_size(8, 8)
fn cs_step(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    // Every field carried along the first way (across, or down every other frame); cs_ink
    // carries them along the other. All of them in one pass, each cell's: a pass a field cost a
    // dispatch each, and the carry's many substeps made Goo lab lag. (A wall's sides pass
    // nothing: it keeps what it has.)
    let row = row_of(c, first_way());
    textureStore(o_water, c, vec4<f32>(select(water_carried(row), 1.0, all_fresh())));
    for (var k = 0; k < pouring(); k++) {
        textureStore(o_dye, c, k, select(carried(row, k), vec4<f32>(0.0), fresh(k)));
    }
}

// Whether the water starts afresh, on a new grid: all water, none of any poured liquid.
fn all_fresh() -> bool {
    return u.k.x > 0.5;
}
// Whether field `k` does: every one on a new grid, a new bucket's when it's added.
fn fresh(k: i32) -> bool {
    return all_fresh() || f32(k) >= u.k4.z;
}

// The ink's carry, cell by cell: as much as flows through each side of a cell goes out of it
// and into the cell on the other side, so none is made or lost on the way (a flux form, in full
// floats): the strip the flow sweeps through the side in a substep, a part of the cell it flows
// from, read along a slope limited so it never overshoots (monotonized central:
// Lin and Rood's flux-form semi-Lagrangian, one way at a time, the two ways taking turns going
// first). The water itself is carried so (`t_water`), and each liquid as its share of the
// water that flows: so a liquid's share in a cell is always a blend of the shares it came from,
// between none and all, where the flow gathers or spreads the water alike. Liquids spread into
// each other across each side (Spread), and the water levels out across it (LEVEL), each liquid
// going with it as its share. (Until 2026-12-14 each liquid was carried on its own: where the
// cell-centred flow gathered or spread the water a cell at a time, the shares came to more than
// the water in some cells and less in the next, a grain of the base liquid showing through the
// poured one; and shares carried below none and set back to none made liquid out of nothing, so
// a little pour took over the whole shape. Before that, until 2026-12-14 too, the ink was traced
// back in half floats and every pour drained.)

// The way this frame's carry goes first, and the other (1 across, 0 down).
fn first_way() -> vec2<i32> {
    return select(vec2<i32>(1, 0), vec2<i32>(0, 1), u.k5.z > 0.5);
}

// A substep's length, seconds: the frame's in k5.y parts.
fn substep() -> f32 {
    return u.grid.w / max(u.k5.y, 1.0);
}

// How far the inks spread in a substep, cells² (the step has as many as keep it within what a
// cell can pass on).
fn spread() -> f32 {
    return u.k.y / max(u.k5.y, 1.0);
}

// The monotonized central slope of `here` between `down` and `up`: none where it turns, never
// steeper than twice either side's.
fn limited(down: vec4<f32>, here: vec4<f32>, up: vec4<f32>) -> vec4<f32> {
    let a = up - here;
    let b = here - down;
    let m = min(min(2.0 * abs(a), 2.0 * abs(b)), 0.5 * abs(a + b));
    return select(vec4<f32>(0.0), sign(a) * m, a * b > vec4<f32>(0.0));
}

// The side between cell `c` and the next along `w`, as `t_sides` holds it: how far the flow sweeps
// through it in a substep (cells along `w`, more than one when it runs fast, never from beyond a
// wall), and what of it a floor under the text lets through, below 0 where the cell behind the last
// one it reaches into is a wall.
fn side(c: vec2<i32>, w: vec2<i32>) -> vec4<f32> {
    let n = c + w;
    if (!open(c) || !open(n)) {
        return vec4<f32>(0.0);
    }
    var d = clamp(side_speed(c, w) * substep(), -MOST_REACH, MOST_REACH);
    // The cells it comes from, one after another against the flow, up to a wall.
    let against = select(w, -w, d >= 0.0);
    var cell = select(n, c, d >= 0.0);
    for (var j = 1; f32(j) <= abs(d); j++) {
        cell += against;
        if (!open(cell)) {
            d = sign(d) * (f32(j) - 1e-4);
        }
    }
    // A floor under the side (the text's or an icon's, `k3.z` of the rest depth where whole)
    // passes only as much as the water's depth across it, as the flow's own sides do
    // (`sim_face`): none at Depth 0, so no ink crosses into the zone.
    let floor = 1.0 - 0.5 * (cover_at(c) + cover_at(n)) * u.k3.z;
    let behind = open(select(c - w, n + w, d < 0.0) - i32(trunc(d)) * w);
    return vec4<f32>(d, select(-floor, floor, behind), 0.0, 0.0);
}

// How fast the flow runs through the side between open cells `c` and the next along `w`, along
// `w`, cells a second.
fn side_speed(c: vec2<i32>, w: vec2<i32>) -> f32 {
    let v = 0.5 * (textureLoad(t_read, c, 0).yz + textureLoad(t_read, c + w, 0).yz);
    return dot(v, vec2<f32>(w)) / u.grid.z;
}

// What every field's carry along way `w` reads round cell `c`, read once for them all (each
// field's carry read it all again, a few dozen texels a field a side, and the carry's substeps
// were most of the liquid's time): the cell's two sides along `w`, the one it shares with the cell
// before and the one with the cell after, and whether both reach equally many whole cells back, so
// that they read the same cells.
struct Row {
    c: vec2<i32>,
    w: vec2<i32>,
    back: Side,
    on: Side,
    alike: bool,
};

// A side between two cells along a row. The flow sweeps through it `whole` cells, all they hold
// (`passed`, of the water; below 0 against `w`), and `part` of the next one (cells), read along
// that cell's slope: at the middle of the part, `half` from the cell's middle. `near` is the water
// in the four cells round the part's front edge, two either side; `behind`, whether the cell the
// slope reads behind is open; `wet`, the water the part takes, of a cell. The water levels out
// (`level`) and shares spread (`spread`) between two cells at the edge nearest to where the flow
// comes from: the part's front edge, or past half a cell the one behind it (`far`; none if a wall
// is there). (Always at the front edge, a part near a whole cell undid what the carry evened
// out, and ink on a fine grid broke into stripes a cell wide, 0.67.0.) `floor`: what of it all a
// floor under the text lets through (0 for a wall's side).
struct Side {
    whole: i32,
    part: f32,
    half: f32,
    passed: f32,
    near: vec4<f32>,
    behind: bool,
    wet: f32,
    far: bool,
    level: f32,
    spread: f32,
    floor: f32,
};

fn water(c: vec2<i32>) -> f32 {
    return textureLoad(t_water, c, 0).x;
}

fn row_of(c: vec2<i32>, w: vec2<i32>) -> Row {
    var r: Row;
    r.c = c;
    r.w = w;
    r.back = side_of(c - w, w);
    r.on = side_of(c, w);
    r.alike = r.back.whole == r.on.whole;
    return r;
}

// The side between cell `c` and the next along `w`.
fn side_of(c: vec2<i32>, w: vec2<i32>) -> Side {
    var s: Side;
    let held = textureLoad(t_sides, c, w.y, 0).xy;
    let backward = held.x < 0.0;
    s.whole = i32(trunc(held.x));
    s.part = held.x - trunc(held.x);
    s.floor = abs(held.y);
    s.behind = held.y > 0.0;
    s.half = 0.5 * (1.0 - abs(s.part)) * select(1.0, -1.0, backward);
    let at = c - s.whole * w;
    s.near = vec4<f32>(water(at - w), water(at), water(at + w), water(at + 2 * w));
    let n = s.near;
    s.wet = max(slope_at(s, vec4<f32>(n.x), vec4<f32>(n.y), vec4<f32>(n.z), vec4<f32>(n.w)).x, 0.0);
    s.far = abs(s.part) > 0.5;
    let two = side_pair(s);
    let here = select(0.0, 1.0, s.behind || !s.far);
    // (The carry evens out a cell-wide ripple by itself, all of it half a cell through; with the
    // spread and the levelling it must not turn it over whole, or it stays.)
    let evened = min(abs(s.part), 1.0 - abs(s.part));
    let room = max(EVENED_MOST - 0.5 * evened - spread(), 0.0);
    s.level = here * min(u.k5.w, room) * (two.x - two.y);
    s.spread = here * spread() * (0.5 * (two.x + two.y));
    for (var j = 0; j < abs(s.whole); j++) {
        s.passed += select(water(c - j * w), -water(c + (1 + j) * w), backward);
    }
    return s;
}

// The water in the two cells side `s` levels out between, along the row.
fn side_pair(s: Side) -> vec2<f32> {
    if (!s.far) {
        return s.near.yz;
    }
    return select(s.near.xy, s.near.zw, s.half < 0.0);
}

// What the part of a cell side `s` sweeps holds, a cell's worth, read along its slope: of what the
// cell before its two holds (`q0`), the two (`q1`, `q2`) and the one after (`q3`). A wall reads as
// the cell itself.
fn slope_at(s: Side, q0: vec4<f32>, q1: vec4<f32>, q2: vec4<f32>, q3: vec4<f32>) -> vec4<f32> {
    if (s.half < 0.0) {
        return q2 + s.half * limited(q1, q2, select(q2, q3, s.behind));
    }
    return q1 + s.half * limited(select(q1, q0, s.behind), q1, q2);
}

// The water of the row's cell carried a substep along it: what flowed in and out through its two
// sides.
fn water_carried(r: Row) -> f32 {
    return water(r.c) + water_through(r.back) - water_through(r.on);
}

fn water_through(s: Side) -> f32 {
    return (s.passed + s.part * s.wet + s.level) * s.floor;
}

// Field `k` of the row's cell, carried alike.
fn carried(r: Row, k: i32) -> vec4<f32> {
    // The cells the two sides read: the same ones, but for the first and the last, when alike.
    let at = r.c - r.back.whole * r.w;
    let q0 = share_in(at - 2 * r.w, r.back.near.x, k);
    let q1 = share_in(at - r.w, r.back.near.y, k);
    let q2 = share_in(at, r.back.near.z, k);
    let q3 = share_in(at + r.w, r.back.near.w, k);
    let into = side_flux(r.back, r.c - r.w, r.w, k, q0, q1, q2, q3);
    let n = r.on.near;
    var out: vec4<f32>;
    if (r.alike) {
        out = side_flux(r.on, r.c, r.w, k, q1, q2, q3, share_in(at + 2 * r.w, n.w, k));
    } else {
        let b = r.c - r.on.whole * r.w;
        out = side_flux(
            r.on, r.c, r.w, k,
            share_in(b - r.w, n.x, k),
            share_in(b, n.y, k),
            share_in(b + r.w, n.z, k),
            share_in(b + 2 * r.w, n.w, k),
        );
    }
    return textureLoad(t_src, r.c, k, 0) + into - out;
}

// Field `k`'s share of the water `w` in cell `c` (none where there is no water).
fn share_in(c: vec2<i32>, w: f32, k: i32) -> vec4<f32> {
    if (w < 1e-6) {
        return vec4<f32>(0.0);
    }
    return textureLoad(t_src, c, k, 0) / w;
}

// What of field `k` flows through side `s`, between cell `c` and the next along `w`, its shares in
// the cell before the two `s` reads (`q0`), in the two (`q1`, `q2`) and in the one after (`q3`):
// all the whole cells hold; the part's water, the field as its share of it; the water levelling
// out, from the deeper side, the field as its share there; and its spread, from the fuller to the
// emptier.
fn side_flux(
    s: Side, c: vec2<i32>, w: vec2<i32>, k: i32,
    q0: vec4<f32>, q1: vec4<f32>, q2: vec4<f32>, q3: vec4<f32>,
) -> vec4<f32> {
    var f = s.part * s.wet * slope_at(s, q0, q1, q2, q3);
    var a = q1;
    var b = q2;
    if (s.far) {
        a = select(q0, q2, s.half < 0.0);
        b = select(q1, q3, s.half < 0.0);
    }
    f += s.level * select(b, a, s.level > 0.0);
    f -= s.spread * (b - a);
    for (var j = 0; j < s.whole; j++) {
        f += textureLoad(t_src, c - j * w, k, 0);
    }
    for (var j = 0; j < -s.whole; j++) {
        f -= textureLoad(t_src, c + (1 + j) * w, k, 0);
    }
    return f * s.floor;
}

// How hard the pour pours `d` from where it is now (1 at its middle), over a step: the mean along the way
// it moved since the last (the area under (1 - q^2)^2 between its two ends). A pour that moves
// further than it is wide in a step lays a line, not a row of dots.
fn pour_at(d: vec2<f32>) -> f32 {
    let r = sqrt(u.pour.w);
    let way = length(u.pour_way.xy);
    if (way < 1e-3 * r) {
        let s = max(1.0 - dot(d, d) / u.pour.w, 0.0);
        return s * s;
    }
    let along = dot(d, u.pour_way.xy) / way;
    let a = 1.0 - max(dot(d, d) - along * along, 0.0) / u.pour.w;
    if (a <= 0.0) {
        return 0.0;
    }
    let most = sqrt(a);
    let q = clamp(vec2<f32>(along, along + way) / r, vec2<f32>(-most), vec2<f32>(most));
    let area = q * (a * a - q * q * (2.0 / 3.0 * a - 0.2 * q * q));
    return (area.y - area.x) * r / way;
}

// How much the pour turns the water in cell `c` into what it pours in a substep of `dt` seconds (an
// e-fold each 1): what it does all along the way the water came, which a fast flow crosses in a hop
// or two.
fn poured_into(c: vec2<i32>, dt: f32) -> f32 {
    if (u.pour.z <= 0.0 || !open(c)) {
        return 0.0;
    }
    let v = textureLoad(t_read, c, 0).yz;
    let here = place(c) - u.pour.xy;
    // Too far off for any of it.
    let near = sqrt(u.pour.w) + length(u.pour_way.xy) + length(v) * dt;
    if (dot(here, here) > near * near) {
        return 0.0;
    }
    var share = 0.0;
    for (var j = 0; j < POUR_POINTS; j++) {
        let d = here - v * dt * (f32(j) + 0.5) / f32(POUR_POINTS);
        share += pour_at(d) / f32(POUR_POINTS);
    }
    return (u.pour.z + PASSED * length(v) / sqrt(u.pour.w)) * dt * share;
}

// Every field carried along the other way, faded and poured in.
@compute @workgroup_size(8, 8)
fn cs_ink(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!inside(c)) {
        return;
    }
    let dt = substep();
    // Carried along the other way (cs_step carried them along the first).
    let row = row_of(c, vec2<i32>(1, 1) - first_way());
    let wet = max(water_carried(row), 0.0);
    textureStore(o_water, c, vec4<f32>(wet));
    let pours = poured_into(c, dt);
    for (var k = 0; k < pouring(); k++) {
        // (A wall's sides pass nothing.)
        var dye = carried(row, k);
        if (!open(c) || fresh(k)) {
            textureStore(o_dye, c, k, dye);
            continue;
        }
        // Faded: the poured fluid turns back into base liquid (its share shrinks; the base's is
        // the rest).
        dye *= exp(-u.k3.w * dt);
        // Poured in round the pour's middle, at Pour's rate and at the rate water flows through
        // the pour (PASSED times its width a crossing), the poured liquid toward all the water
        // there and every other toward none, so what leaves the pour is the poured liquid even
        // where a stream rushes the water through it. (Until 2026-12-14 only at Pour's rate: a
        // stream sucked the water round the pour through it faster than the pour could take its
        // place, and a quarter of what it carried off was the liquid that was there before, so a
        // bucket poured over another never washed it out.)
        if (pours > 0.0) {
            let into = select(vec4<f32>(0.0), u.pour_dye * wet, f32(k) == u.k4.w);
            dye += (into - dye) * (1.0 - exp(-pours));
        }
        // Shares and colours are never below none (the carry keeps them there but for
        // rounding).
        textureStore(o_dye, c, k, max(dye, vec4<f32>(0.0)));
    }
}

// How many liquids pour: the fields 0 to that less 1 hold them.
fn pouring() -> i32 {
    return clamp(i32(u.k5.x + 0.5), 1, POURED);
}

// The fields of cell `c` as this step left them (cs_maps); none past the liquids there are.
fn fields_at(c: vec2<i32>) -> array<vec4<f32>, 10> {
    var f: array<vec4<f32>, 10>;
    let w = max(water(c), 1e-6);
    for (var k = 0; k < pouring(); k++) {
        f[k] = textureLoad(t_f, c, k, 0) / w;
    }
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

// How much faster the flow leaves cell `c` through one of its two sides along `w` than it comes in
// through the other, cells a second (either way round): what empties or heaps the cell. A flow
// that runs straight through takes nothing out of it.
fn taken(c: vec2<i32>, w: vec2<i32>) -> f32 {
    var on = 0.0;
    var back = 0.0;
    if (open(c + w)) {
        on = side_speed(c, w);
    }
    if (open(c - w)) {
        back = side_speed(c - w, w);
    }
    return abs(on - back);
}

// The fastest the liquid flows anywhere, cells a second, and the most it empties or heaps a cell: each
// open cell's, the most kept (a positive float's bits order as the float does).
@compute @workgroup_size(8, 8)
fn cs_fastest(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec2<i32>(id.xy);
    if (!open(c)) {
        return;
    }
    let speed = length(textureLoad(t_read, c, 0).yz) / u.grid.z;
    atomicMax(&fastest[0], bitcast<u32>(speed));
    atomicMax(&fastest[1], bitcast<u32>(max(taken(c, vec2<i32>(1, 0)), taken(c, vec2<i32>(0, 1)))));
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
    // A wall far from any water (past the shape) shows none: no flow, no ink, no surface (blue
    // 0, which the look and the tests read as no liquid). The text's zone makes no walls: its
    // floor only narrows the water (`sim_face`).
    let s = nearest(c);
    if (s.x < 0) {
        textureStore(o_flow, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, 1.0));
        textureStore(o_ink, c, vec4<f32>(0.0));
        textureStore(o_height, c, vec4<f32>(128.0 / 255.0, 128.0 / 255.0, 0.0, select(1.0, 127.0 / 255.0, u.film.x > 0.5)));
        return;
    }
    let soft = u.k.z;
    let r = textureLoad(t_read, s, 0);
    // The flow: red across and green down, 128 still.
    var fl = r.yz * (127.0 / (VEL * u.k4.x));
    let m = length(fl);
    if (soft > 0.0 && m > 0.0) {
        fl *= soft_limit(m, 127.0, soft) / m;
    }
    let rg = clamp(floor(128.0 + fl), vec2<f32>(1.0), vec2<f32>(255.0)) / 255.0;
    // Its alpha: the shear the water remembers, square-rooted against STIR_MOST, 0 to 254 (255 is
    // the processor's liquid's: none remembered).
    let kept = floor(254.0 * sqrt(clamp(textureLoad(t_hgt, s, 0).y / STIR_MOST, 0.0, 1.0)) + 0.5) / 255.0;
    // The water's liquids, mixed: the base's by its share and each poured one's. Its dye (alpha)
    // and colour times it (sRGB, a straight blend of the colours by how much dye each brings),
    // and how much it glows for its dye (the flow map's blue, the square root of a quarter of it: by
    // the root its steps are finest where the light is faint, which is where the eye sees a step. Held
    // straight, a glowing ink's last trace was one step, and it ended a whole cell at a time, a stair along
    // the swirl's edge: Bucket::glow).
    var f = fields_at(s);
    if (u.k.w < 0.5) {
        f = array<vec4<f32>, 10>();
    }
    let sh = shares_of(f);
    let rest = 1.0 - sh[POURED];
    var colour = u.base_col.xyz * rest;
    var dye = u.liq[0].x * rest;
    var light = u.liq[0].y * rest;
    for (var k = 0; k < pouring(); k++) {
        // The same scale for every share when they came to more than all the water.
        let scale = select(1.0, sh[k] / f[k].w, f[k].w > 1e-6);
        colour += u.liq[k + 1].x * max(f[k].xyz, vec3<f32>(0.0)) * scale;
        dye += u.liq[k + 1].x * sh[k];
        light += u.liq[k + 1].y * sh[k];
    }
    let glows = select(0.0, light / dye, dye > 1e-4);
    textureStore(o_flow, c, vec4<f32>(rg, sqrt(clamp(glows / 4.0, 0.0, 1.0)), kept));
    textureStore(o_ink, c, clamp(vec4<f32>(colour, dye), vec4<f32>(0.0), vec4<f32>(1.0)));
    // The surface: its tilt (red, green), thickness (blue).
    let at = vec2<f32>(c) + 0.5;
    let span = u.k2.z;
    // The surface's slope, read over the dot's own spacing (H_REF) whatever the grid's cells.
    let k = 1.0 / (2.0 * H_REF);
    let taps = max(span, FIT_FROM);
    let across = open_round(at + vec2<f32>(taps, 0.0)) * open_round(at - vec2<f32>(taps, 0.0));
    let down = open_round(at + vec2<f32>(0.0, taps)) * open_round(at - vec2<f32>(0.0, taps));
    let clear = across * down;
    var slope = vec2<f32>(0.0);
    var stands = over(s);
    if (clear > 0.0) {
        slope = clear * k * vec2<f32>(
            between(t_hgt, at + vec2<f32>(span, 0.0), s).x - between(t_hgt, at - vec2<f32>(span, 0.0), s).x,
            between(t_hgt, at + vec2<f32>(0.0, span), s).x - between(t_hgt, at - vec2<f32>(0.0, span), s).x,
        );
    }
    if (clear < 1.0) {
        let wall = by_wall(c, span);
        slope += (1.0 - clear) * wall.xy;
        stands = mix(wall.zw, stands, clear);
    }
    var hx = slope.x;
    var hy = slope.y;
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
    // The surface's height (blue): the water's. A floor under the text pushes none off
    // (`cs_sim_begin`), so it is smooth across the text's edge whatever the cells; the look draws the
    // text's dip at each pixel from its own zone (`shoal`), its one depth there, so the water's
    // edge over the text is as sharp as the letters and never steps with the grid (Olex
    // 2026-12-17: Oryx's rough edges "of depth map", then a double ring). Over a floor the
    // cell's mass is of the thinner water there, so what it holds past its rest raises the
    // surface only that share as high.
    let room = 1.0 - cover_at(s) * u.k3.z;
    let past = stands.x / u.k3.x * room;
    let thick = thick_of(past);
    let b = clamp(floor(64.0 + 191.0 * thick), 64.0, 255.0) / 255.0;
    // Alpha: whole but where there is a thin film, then that film's thickness against what was laid, a
    // 127th each, 0 to 254. Whole otherwise: the look draws the shallows' dip from the app's own zone (`shoal`),
    // and an app's bitmap scales every colour by its alpha (Android's `setPixels` premultiplies):
    // the floor's cover here made Swipely read the depth and slope as next to none under its
    // icons, a ring of depth round each (Olex 2026-12-17, build 619: "banding like before").
    let film = clamp(floor(127.0 * (1.0 + film_deep(stands.x / u.k3.x) + stands.y) + 0.5), 0.0, 254.0) / 255.0;
    textureStore(o_height, c, vec4<f32>(tilt, b, select(1.0, film, u.film.x > 0.5)));
}
