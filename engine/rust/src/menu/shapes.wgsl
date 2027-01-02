// The shapes' distances, for the menu's goo (goo.wgsl) and its flat drawing (flat.wgsl): put in
// front of both. Types as goo.wgsl lists them.
//
// Some distances (smin, the rounded box, arc, ring, pie, round cone) are adapted from Inigo Quilez's
// published SDF functions, MIT License, Copyright (c) Inigo Quilez: permission is granted, free of
// charge, to any person obtaining a copy of this software and associated documentation files, to
// deal in the Software without restriction, including the rights to use, copy, modify, merge,
// publish, distribute, sublicense, and/or sell copies, subject to this notice being included in all
// copies or substantial portions. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND.

@group(0) @binding(6) var linearClamp: sampler;
@group(0) @binding(8) var maskMap: texture_2d<f32>;
@group(0) @binding(9) var domeMap: texture_2d<f32>;

// The outlines' distances (`outlines::distances`) and their domes (`look::dome`), a tile each side by
// side: the icon mask's, the rounded square's, the squircle's; MASK_N texels a side over MASK_E radii
// each way of the middle.
const MASK_N: f32 = 128.0;
const MASK_E: f32 = 1.5;

fn join_share(d: f32, e: f32, r: f32) -> f32 {
    return clamp(0.5 + 0.5 * (e - d) / r, 0.0, 1.0);
}
// The smooth minimum of `d` and `e`, at `h` their share.
fn join_at(d: f32, e: f32, h: f32, r: f32) -> f32 {
    return mix(e, d, h) - r * h * (1.0 - h);
}
fn smin(d: f32, e: f32, r: f32) -> f32 { return join_at(d, e, join_share(d, e, r), r); }

// Whether a shape of type t is a disc: what a squash and a lobed rim bend.
fn is_disc(t: f32) -> bool { return t < 2.5 || (t > 8.5 && t < 9.5); }

// How much a squash `s` (drawn out past 0, flattened below) stretches a disc.
fn squash_by(s: f32) -> f32 { return select(1.0 / (1.0 - s), 1.0 + s, s > 0.0); }

// q on the plain disc, its squash `s` along `angle` undone (xy), and how much a distance found there
// counts (z).
fn unsquashed(q: vec2f, s: f32, angle: f32) -> vec3f {
    if (s == 0.0) { return vec3f(q, 1.0); }
    let c = cos(angle);
    let n = sin(angle);
    let kk = squash_by(s);
    let r = vec2f((c * q.x + n * q.y) / kk, (-n * q.x + c * q.y) * kk);
    return vec3f(c * r.x - n * r.y, n * r.x + c * r.y, min(kk, 1.0 / kk));
}

// q as if a disc's rim were as far out, each way, as its lobes push it (xy), and how much steeper
// than a distance its field is then (z). cos and sin of 3a and 4a come from the direction itself.
fn unlobed(q: vec2f, l: vec4f) -> vec3f {
    let l2 = dot(q, q);
    if (l2 <= 0.000001) { return vec3f(q, 1.0); }
    let e = q * inverseSqrt(l2);
    let c2 = e.x * e.x - e.y * e.y;
    let d2 = 2.0 * e.x * e.y;
    let c3 = c2 * e.x - d2 * e.y;
    let d3 = d2 * e.x + c2 * e.y;
    let c4 = c2 * c2 - d2 * d2;
    let d4 = 2.0 * d2 * c2;
    let m = max(1.0 + l.x * c3 + l.y * d3 + l.z * c4 + l.w * d4, 0.2);
    let g = (3.0 * (l.y * c3 - l.x * d3) + 4.0 * (l.w * c4 - l.z * d4)) / m;
    return vec3f(q / m, m * inverseSqrt(1.0 + g * g));
}

// Where q (px, of a shape of radius r) sits on its map: the mask's texels, and how far past it (radii).
fn on_mask(q: vec2f, r: f32) -> vec3f {
    let u = q / max(r, 0.001);
    let c = clamp(u, vec2f(-MASK_E + 0.05), vec2f(MASK_E - 0.05));
    return vec3f((c / MASK_E * 0.5 + 0.5) * MASK_N, length(u - c));
}

// The tile of a disc of type t.
fn tile_of(t: f32) -> f32 { return select(select(2.0, 1.0, t < 1.5), 0.0, t > 8.5); }

// The outline's distance (radii) at `at` on the tile of type t.
fn mask_at(at: vec2f, t: f32) -> f32 {
    let g = at + vec2f(tile_of(t) * MASK_N, 0.0);
    return textureSampleLevel(maskMap, linearClamp, g / vec2f(3.0 * MASK_N, MASK_N), 0.0).r;
}

// Round cone (after Inigo Quilez): the hull of two circles.
fn cone(s0: vec4f, ba: vec2f, q: vec2f) -> f32 {
    let l2 = max(dot(ba, ba), 0.0001);
    let rr = s0.z - s0.w;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let y = dot(q, ba);
    let z = y - l2;
    let xv = q * l2 - ba * y;
    let x2 = dot(xv, xv);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let kk = sign(rr) * rr * rr * x2;
    if (sign(z) * a2 * z2 > kk) { return sqrt(x2 + z2) * il2 - s0.w; }
    if (sign(y) * a2 * y2 < kk) { return sqrt(x2 + y2) * il2 - s0.z; }
    return (sqrt(x2 * a2 * il2) + y * rr) * il2 - s0.z;
}

// |x|^4 + |y|^4 = r^4, divided by its gradient's length for a near true distance.
fn squircle(radius: f32, q: vec2f) -> f32 {
    let r = max(radius, 0.001);
    let u = abs(q) / r;
    let u2 = u * u;
    let n = sqrt(sqrt(u2.x * u2.x + u2.y * u2.y));
    if (n < 0.0001) { return -r; }
    let g = sqrt(u2.x * u2.x * u2.x + u2.y * u2.y * u2.y) / (n * n * n);
    return (n - 1.0) * r / max(g, 0.5);
}

// A disc's distance at q: a circle, a rounded box, a squircle or the icon mask.
fn disc(s0: vec4f, s1: vec4f, t: f32, q: vec2f) -> f32 {
    if (t > 8.5) {
        // Past the map's edge, the distance to its edge on top: a bound, far from the shape.
        let m = on_mask(q, s0.z);
        return (mask_at(m.xy, t) + m.z) * max(s0.z, 0.001);
    }
    if (t < 0.5) { return length(q) - s0.z; }
    if (t < 1.5) {
        let d = abs(q) - s0.zw + s1.x;
        return min(max(d.x, d.y), 0.0) + length(max(d, vec2f(0.0))) - s1.x;
    }
    return squircle(s0.z, q);
}

// An arc's, a sector's or a pie's distance at q.
fn sweep(s0: vec4f, s1: vec4f, s2: vec4f, q: vec2f) -> f32 {
    let t = s2.x;
    // Rotated: the shape's middle on +y.
    let w = vec2f(abs(s1.x * q.x - s1.y * q.y), s1.y * q.x + s1.x * q.y);
    let sc = s1.zw;
    let past = sc.y * w.x - sc.x * w.y;
    if (t < 3.5) {
        return select(abs(length(w) - s0.z), length(w - sc * s0.z), past > 0.0) - s0.w;
    }
    if (t < 4.5) {
        let v = vec2f(past, sc.x * w.x + sc.y * w.y);
        return max(abs(length(v) - s0.z) - s0.w, length(vec2f(v.x, max(0.0, abs(s0.z - v.y) - s0.w))) * sign(v.x));
    }
    let m = length(w - sc * clamp(dot(w, sc), 0.0, s0.z));
    let d = max(length(w) - s0.z, m * sign(past));
    return select(d, max(d, s2.w - length(q)), s2.w > 0.0);
}

// The shape's distance at u (`unbent`).
fn dist_at(s0: vec4f, s1: vec4f, s2: vec4f, u: vec3f) -> f32 {
    let t = s2.x;
    if (is_disc(t)) { return disc(s0, s1, t, u.xy) * u.z; }
    if (t > 6.5) { return cone(s0, s1.xy - s0.xy, u.xy); }
    if (t > 4.5 && t < 5.5) { return abs(length(u.xy) - s0.z) - s0.w; }
    return sweep(s0, s1, s2, u.xy);
}

// The dome's height at `at` on the tile of type t (the look's `domeHeight`): the texels are read exactly and blended here (16
// bits over two channels, which a chip's own blend can't keep).
fn dome_texel(i: vec2f) -> f32 {
    let n = vec2i(textureDimensions(domeMap));
    let t = textureLoad(domeMap, clamp(vec2i(i), vec2i(0), n - 1), 0);
    return (t.r * 256.0 + t.g) * (255.0 / 65535.0) * 1.25 - 0.25;
}
fn dome_at(on_tile: vec2f, t: f32) -> f32 {
    let at = on_tile + vec2f(tile_of(t) * MASK_N, 0.0);
    let i = floor(at - 0.5);
    let f = at - 0.5 - i;
    let top = mix(dome_texel(i), dome_texel(i + vec2f(1.0, 0.0)), f.x);
    let bot = mix(dome_texel(i + vec2f(0.0, 1.0)), dome_texel(i + 1.0), f.x);
    return mix(top, bot, f.y);
}
