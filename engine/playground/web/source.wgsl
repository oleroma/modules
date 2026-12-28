// What the page adds to the gas besides the engine's jets: the record is a solid, a pointer stirs the
// air, and the colours of the record's label come with the gas. `gas::GasScene::uniforms` fills this
// block.
struct LabGas {
    // the record's centre and diameter in design units (CSS px)
    disc: vec4<f32>,
    // the pointer in the air: where it is and how fast it moves (design units a second)
    hand: vec4<f32>,
    // how much of the gas is coloured 0..1, how far the record has turned (radians)
    colour: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u_lab: LabGas;

// How wide the pointer's push is (design units) and how hard, a second.
const HAND_WIDE: f32 = 26.0;
const HAND_PUSH: f32 = 24.0;

fn hand(p: vec2<f32>) -> vec2<f32> {
    let d = (p - u_lab.hand.xy) / HAND_WIDE;
    return u_lab.hand.zw * HAND_PUSH * exp(-dot(d, d));
}

fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let radius = max(u_lab.disc.z * 0.5, 1.0);
    let solid = 1.0 - smoothstep(0.97, 0.995, length(p - u_lab.disc.xy) / radius);
    return vec4<f32>(0.0, hand(p), solid);
}

// The label's colours (`label_colour`, shared with the picture), poured by the jets over them.
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    let q = p - u_lab.disc.xy;
    return vec4<f32>(label_colour(atan2(q.y, q.x) - u_lab.colour.y), u_lab.colour.x);
}
