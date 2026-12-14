// The liquid's own part of the fluid's shader (engine/rust/src/gpu/liquid.rs). The liquid fills
// its shape to the brim: every open cell holds one unit of it, so the gas grid reads the
// liquid's depth (1 at rest, more where squeezing piles it). What the app fed each cell (`sim_feed`):
// x how solid (a wall), y and z what pushes the flow this step (design units a second).
//
// What the water is made of (`sim_mixture`, maps.wgsl's cs_maps, a step late): x its weight
// (density less 1, g/cm³), y its surface tension (10 mN/m), z how oily, w its viscosity's log
// over the base liquid's.
struct LiquidIn {
    // x: how fast the gas is topped up to one unit (a share a second; Step::fade alike)
    k: vec4<f32>,
    // x: half its waves' speed squared (design units² a second²: a heavier spot's water presses
    // its neighbours by that times how much heavier), y: how hard a surface tension's slope pulls
    // the layer (design units a second² for 10 mN/m a design unit)
    k2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u_liquid: LiquidIn;

// The cell of the box grid at `p` (design units).
fn liquid_cell(p: vec2<f32>) -> vec2<i32> {
    return vec2<i32>(floor((p - u_sim.rect.xy) / u_sim.grid.w));
}

// What cell `c` is made of, or `own` past the liquid (a wall, or off the grid).
fn liquid_made(c: vec2<i32>, own: vec4<f32>) -> vec4<f32> {
    let n = vec2<i32>(textureDimensions(t_feed));
    if (any(c < vec2<i32>(0)) || any(c >= n) || textureLoad(t_feed, c, 0).x > 0.5) {
        return own;
    }
    return sim_mixture(c);
}

// How what the water is made of pushes it, design units a second²: where it is heavier it
// presses outward along the floor (the depth-averaged layer's own weight, Ripa's model: − g h ∇ρ
// / 2ρ, g h its waves' speed squared), and its surface is pulled toward where its surface tension
// is higher (Marangoni: the surface's pull over the layer's mass, ∇σ / ρ h), so soap spreads.
fn liquid_push(p: vec2<f32>) -> vec2<f32> {
    let c = liquid_cell(p);
    let here = liquid_made(c, vec4<f32>(0.0));
    let x = vec2<i32>(1, 0);
    let y = vec2<i32>(0, 1);
    let gx = liquid_made(c + x, here) - liquid_made(c - x, here);
    let gy = liquid_made(c + y, here) - liquid_made(c - y, here);
    let h = 2.0 * u_sim.grid.w;
    let weight = -u_liquid.k2.x * vec2<f32>(gx.x, gy.x) / (h * max(1.0 + here.x, 0.1));
    let tension = u_liquid.k2.y * vec2<f32>(gx.y, gy.y) / h;
    return weight + tension;
}

fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let f = sim_feed(p);
    let dt = max(u_sim.grid.z, 1e-6);
    // Topped up to one unit at `u_liquid.k.x` a second, as it fades (Step::fade): at once, so
    // the gas, packed by the squeeze, is the depth.
    let level = u_liquid.k.x;
    return vec4<f32>((1.0 - exp(-level * dt)) / dt, f.yz / dt + liquid_push(p), f.x);
}

// How many times thicker than the base liquid cell `c` is: its liquids' viscosities mixed by
// their logarithms (Arrhenius).
fn gas_thickness(c: vec2<i32>) -> f32 {
    return exp(clamp(sim_mixture(c).w, -20.0, 20.0));
}
