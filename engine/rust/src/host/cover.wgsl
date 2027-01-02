// The engine's own source for a gas: the body is solid (`Step::body`), and the gas its jets blow takes the
// colour of the picture on it, which turns with it. Nothing else is poured.
struct Cover {
    // how much of the gas is coloured 0..1, how far in from the edge the colour is taken 0..1, how far
    // the body has turned (radians, clockwise on the screen)
    k: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u_cover: Cover;

// How open the body's edge is, its radii: solid within the first, open past the second.
const COVER_SOLID: f32 = 0.97;
const COVER_OPEN: f32 = 0.995;

fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let radius = u_sim.k7.y;
    if (radius <= 0.0) {
        return vec4<f32>(0.0);
    }
    // (Where the body ends the frame: the solver asks there, `sim_source`.)
    let r = distance(p, u_sim.k5.xy + u_sim.k12.zw) / radius;
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - smoothstep(COVER_SOLID, COVER_OPEN, r));
}

fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    let q = p - u_sim.k5.xy;
    let way = q / max(length(q), 1e-4);
    let c = cos(u_cover.k.z);
    let s = sin(u_cover.k.z);
    let on = vec2<f32>(c * way.x + s * way.y, c * way.y - s * way.x);
    let picked = sim_picture(0.5 + 0.5 * (1.0 - u_cover.k.y) * on);
    return vec4<f32>(picked.rgb, u_cover.k.x * picked.a);
}
