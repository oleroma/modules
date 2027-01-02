// How far each pixel is inside an outline, px (below 0 outside): the edge map liquid.wgsl reads.
// POINTS[0].xy moves the outline onto the map; then its corners, in order round.
@group(0) @binding(0) var<storage, read> POINTS: array<vec2f>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = pos.xy - POINTS[0];
    let n = arrayLength(&POINTS) - 1u;
    var near = 1e12;
    var inside = false;
    var a = POINTS[n];
    for (var k = 1u; k <= n; k++) {
        let b = POINTS[k];
        let ab = b - a;
        let ap = p - a;
        let off = ap - ab * clamp(dot(ap, ab) / max(dot(ab, ab), 1e-12), 0.0, 1.0);
        near = min(near, dot(off, off));
        if ((a.y <= p.y) != (b.y <= p.y) && p.x < a.x + ab.x * (p.y - a.y) / ab.y) {
            inside = !inside;
        }
        a = b;
    }
    let d = sqrt(near);
    return vec4f(select(-d, d, inside), 0.0, 0.0, 1.0);
}
