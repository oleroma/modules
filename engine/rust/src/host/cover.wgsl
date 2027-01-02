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

// How much of the way out the colour is taken at most, and at how many places from there in.
const COVER_RIM: f32 = 0.985;
const COVER_PLACES: i32 = 3;

// The picture's colour where the jet leaves, its places from deeper in averaged. (The picture is as it is
// unturned: the body's turn is undone.)
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    let q = p - u_sim.k5.xy;
    let r = length(q);
    let far = (r - u_sim.k7.y) / max(u_sim.k13.y, 1e-3);
    // (Only where jets pour.)
    if (far < -SIM_RIM_INSIDE || far > SIM_RIM_REACH || r < 1e-3) {
        return vec4<f32>(0.0);
    }
    let c = cos(u_cover.k.z);
    let s = sin(u_cover.k.z);
    let on = vec2<f32>(c * q.x + s * q.y, c * q.y - s * q.x) / r;
    let deep = clamp(COVER_RIM - u_cover.k.y, 0.0, COVER_RIM);
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < COVER_PLACES; k++) {
        let out = mix(deep, COVER_RIM, f32(k) / f32(COVER_PLACES - 1));
        sum += sim_picture(0.5 + 0.5 * out * on);
    }
    let picked = sum / f32(COVER_PLACES);
    return vec4<f32>(picked.rgb, u_cover.k.x * picked.a);
}
