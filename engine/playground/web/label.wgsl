// The record's label: four colours round it, each running into the next (linear), at angle `a`
// (radians) on the record.
fn label_colour(a: f32) -> vec3<f32> {
    let at = fract(a / 6.2831853 + 1.0) * 4.0;
    let c = array<vec3<f32>, 4>(
        vec3<f32>(1.0, 0.16, 0.03),
        vec3<f32>(0.9, 0.02, 0.35),
        vec3<f32>(0.05, 0.12, 1.0),
        vec3<f32>(0.02, 0.75, 0.6),
    );
    let i = i32(floor(at)) % 4;
    return mix(c[i], c[(i + 1) % 4], smoothstep(0.0, 1.0, fract(at)));
}
