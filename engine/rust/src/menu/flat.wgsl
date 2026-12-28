// What of the menu isn't goo, back to front over it: shapes filled and outlined (backplates, icon
// backgrounds, rings, label pills, dots), backplates' shadows, the swipe line, soft accents, and
// pictures (icons, letters, labels, and a dimmed level drawn on a picture of its own). Each is one
// quad; shapes.wgsl holds the shapes' distances. Colours come unpremultiplied and leave premultiplied.

struct Quad {
    @location(0) box: vec4f,     // the quad: left, top, right, bottom (px on the screen)
    @location(1) a: vec4f,       // the four rows depend on the kind: see each function
    @location(2) b: vec4f,
    @location(3) c: vec4f,
    @location(4) colour: vec4f,
    @location(5) colour2: vec4f,
    @location(6) what: vec4f,    // the kind, the shape's type, and two more of the kind's own
    @location(7) shift: vec4f,   // moves the quad on its target (px): a dimmed level's picture starts at its corner
};
struct Drawn {
    @builtin(position) at: vec4f,
    @location(0) p: vec2f,
    @location(1) @interpolate(flat) box: vec4f,
    @location(2) @interpolate(flat) a: vec4f,
    @location(3) @interpolate(flat) b: vec4f,
    @location(4) @interpolate(flat) c: vec4f,
    @location(5) @interpolate(flat) colour: vec4f,
    @location(6) @interpolate(flat) colour2: vec4f,
    @location(7) @interpolate(flat) what: vec4f,
};
// The target's size (px), one over it.
@group(0) @binding(0) var<uniform> screen: vec4f;
@group(1) @binding(0) var picture: texture_2d<f32>;

const SHAPE: f32 = 0.0;
const SHADOW: f32 = 1.0;
const LINE: f32 = 2.0;
const GLOW: f32 = 3.0;
const INNER: f32 = 4.0;
const PICTURE: f32 = 5.0;

@vertex
fn vs(@builtin(vertex_index) i: u32, q: Quad) -> Drawn {
    let p = mix(q.box.xy, q.box.zw, vec2f(f32(i & 1u), f32(i >> 1u)));
    let ndc = (p + q.shift.xy) * screen.zw * 2.0 - 1.0;
    return Drawn(vec4f(ndc.x, -ndc.y, 0.0, 1.0), p, q.box, q.a, q.b, q.c, q.colour, q.colour2, q.what);
}

fn premul(c: vec4f, cov: f32) -> vec4f { return vec4f(c.rgb, 1.0) * (c.a * cov); }

// A shape (a: centre, a, b; b: c, d, e, f, as goo.wgsl's; c.x: half the outline's width, 0 filled).
fn shape_at(q: Drawn) -> vec4f {
    let s2 = vec4f(q.what.y, 0.0, 0.0, 0.0);
    var d = dist_at(q.a, q.b, s2, vec3f(q.p - q.a.xy, 1.0));
    if (q.c.x > 0.0) { d = abs(d) - q.c.x; }
    return premul(q.colour, clamp(0.5 - d, 0.0, 1.0));
}

// The error function, to within 2e-7 of it (Abramowitz and Stegun, 7.1.26).
fn erf(x: vec2f) -> vec2f {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-a * a);
    return sign(x) * y;
}

// How dark the blur (a Gaussian, `sigma` px) of a rounded box is at q from its middle: `half` its
// half sizes, `corner` its corners' radius. Exact along x; summed along y.
fn blurred_box(q: vec2f, half: vec2f, corner: f32, sigma: f32) -> f32 {
    let lo = clamp(-3.0 * sigma, q.y - half.y, q.y + half.y);
    let hi = clamp(3.0 * sigma, q.y - half.y, q.y + half.y);
    const N = 12;
    let step = (hi - lo) / f32(N);
    var sum = 0.0;
    for (var i = 0; i < N; i++) {
        let y = lo + step * (f32(i) + 0.5);
        let over = min(half.y - corner - abs(q.y - y), 0.0);
        let w = half.x - corner + sqrt(max(corner * corner - over * over, 0.0));
        let e = erf((q.x + vec2f(-w, w)) * (0.70710678 / sigma));
        sum += 0.5 * (e.y - e.x) * exp(-y * y / (2.0 * sigma * sigma));
    }
    return clamp(sum * step / (sigma * 2.50662827), 0.0, 1.0);
}

// A backplate's shadow (rows as `shape_at`, c.x: its blur): a box's, a circle's, or a band's, which
// is a box with round ends laid along its arc.
fn shadow_at(q: Drawn) -> vec4f {
    var at = q.p - q.a.xy;
    var half = q.a.zw;
    var corner = q.b.x;
    let t = q.what.y;
    if (t < 0.5) {
        half = q.a.zz;
        corner = q.a.z;
    } else if (t > 2.5) {
        let up = vec2f(q.b.x * at.x - q.b.y * at.y, q.b.y * at.x + q.b.x * at.y);
        half = vec2f(q.a.z * atan2(q.b.z, q.b.w) + q.a.w, q.a.w);
        corner = q.a.w;
        at = vec2f(q.a.z * atan2(up.x, up.y), length(up) - q.a.z);
    }
    return premul(q.colour, blurred_box(at, half, corner, q.c.x));
}

// A line with round ends (a: from, to; c.x: half its width), its colour going from one to the other.
fn line_at(q: Drawn) -> vec4f {
    let ba = q.a.zw - q.a.xy;
    let pa = q.p - q.a.xy;
    let t = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    let d = length(pa - ba * t) - q.c.x;
    return mix(premul(q.colour, 1.0), premul(q.colour2, 1.0), t) * clamp(0.5 - d, 0.0, 1.0);
}

// A disc's distance in radii at u (radii from its middle).
fn unit_disc(u: vec2f, t: f32) -> f32 {
    if (t < 0.5) { return length(u) - 1.0; }
    let m = on_mask(u, 1.0);
    return mask_at(m.xy, t) + m.z;
}

// How far a soft accent reaches past its outline (radii), and over how much it fades.
const GLOW_REACH: f32 = 0.45;
const GLOW_FADE: f32 = 0.7975;

// A soft accent (a: centre, radius; b: its lobes; c: its squash and angle): solid inside, fading out
// past the outline, squashed and lobed as the goo dot on it is.
fn glow_at(q: Drawn) -> vec4f {
    let u = unsquashed((q.p - q.a.xy) / q.a.z, q.c.x, q.c.y);
    let l = unlobed(u.xy, q.b);
    let d = unit_disc(l.xy, q.what.y) * u.z * l.z;
    return premul(q.colour, clamp((GLOW_REACH - d) / GLOW_FADE, 0.0, 1.0));
}

// The light of a skin `shell` thick (radii) where its dome faces the eye by `c0`: how bright (x) and
// how much it covers (y). As the look's shellGlow: `focus` keeps it to the edges, `clarity` is how
// much of its own light it swallows along the limb.
fn shell_light(c0: f32, shell: f32, focus: f32, clarity: f32) -> vec2f {
    let slant = select(pow(c0, max(focus, 0.0)), c0, abs(focus - 1.0) < 0.0001);
    let x = sqrt(0.5 * clamp(shell, 0.001, 1.0)) / slant;
    var s = min(x, 1.0);
    if (focus > 1.0) {
        let xs = min(x, 16.0);
        s = mix(s, xs / pow(1.0 + xs * xs * xs * xs, 0.25), clamp(focus - 1.0, 0.0, 1.0));
    }
    if (clarity < 0.001) { return vec2f(s, 0.0); }
    let cov = 1.0 - exp(-clarity * s);
    return vec2f(cov / (1.0 - exp(-clarity)), cov);
}

// An inner glow (a: centre, radius, thickness in radii; b: strength, edge focus, clarity, bloom; c:
// the finger, and how much it dims the side it is on): a glowing shell over the shape's dome.
fn inner_at(q: Drawn) -> vec4f {
    let at = q.p - q.a.xy;
    let r = q.a.z;
    let u = at / r;
    let d = unit_disc(u, q.what.y);
    // How far out on its dome: 0 its top, 1 its limb.
    var out = clamp(length(u), 0.0, 1.0);
    if (q.what.y > 0.5 && d < 0.0) {
        out = sqrt(clamp(1.0 - dome_at(on_mask(u, 1.0).xy, q.what.y), 0.0, 1.0));
    }
    let edge = clamp(0.5 - d * r, 0.0, 1.0);
    let light = shell_light(max(sqrt(max(1.0 - out * out, 0.0)), 0.0001), q.a.w, q.b.y, q.b.z);
    var k = q.b.x;
    if (q.c.z > 0.0) {
        let to = q.c.xy - q.a.xy;
        let facing = select(0.5, 0.5 + 0.5 * dot(normalize(to), normalize(at)), length(to) > 0.5 && length(at) > 0.5);
        k *= mix(1.0, 0.15 + 1.7 * (1.0 - facing) * (1.0 - facing), q.c.z);
    }
    // More light than the colour holds spills into the other channels: the edge burns toward white.
    let v = q.colour.rgb * (light.x * max(k, 0.0));
    let ex = max(v - 1.0, vec3f(0.0));
    let c = min(v, vec3f(1.0));
    var rgb = (c + (1.0 - c) * (1.0 - exp(-1.5 * (ex.r + ex.g + ex.b)))) * edge;
    if (q.b.w > 0.0 && d > 0.0) {
        rgb += q.colour.rgb * ((1.0 - edge) * q.b.w * 0.6 * min(q.b.x, 1.5) * exp(-d / 0.21));
    }
    return vec4f(rgb, max(light.y * edge, max(rgb.r, max(rgb.g, rgb.b))));
}

// A picture (a: its rect; b: the part of it shown, texels, all of it when 0; colour's alpha: how opaque; colour2:
// what it is tinted toward, its alpha how strongly; what.y: 1 a stencil, only its alpha counts and
// `colour` fills it).
fn picture_at(q: Drawn) -> vec4f {
    let size = vec2f(textureDimensions(picture));
    let t = (q.p - q.a.xy) / (q.a.zw - q.a.xy);
    let shown = select(q.b, vec4f(0.0, 0.0, size), q.b.z <= 0.0);
    let at = clamp(mix(shown.xy, shown.zw, t), shown.xy + 0.5, shown.zw - 0.5);
    let texel = textureSampleLevel(picture, linearClamp, at / size, 0.0);
    let inside = clamp(min(q.p - q.a.xy, q.a.zw - q.p) + 0.5, vec2f(0.0), vec2f(1.0));
    let cov = inside.x * inside.y;
    if (q.what.y > 0.5) { return premul(q.colour, cov * texel.a); }
    let tinted = vec4f(mix(texel.rgb, q.colour2.rgb * texel.a, q.colour2.a), texel.a);
    return tinted * (q.colour.a * cov);
}

@fragment
fn fs(q: Drawn) -> @location(0) vec4f {
    let kind = q.what.x;
    var o = vec4f(0.0);
    if (kind == SHAPE) {
        o = shape_at(q);
    } else if (kind == PICTURE) {
        o = picture_at(q);
    } else if (kind == SHADOW) {
        o = shadow_at(q);
    } else if (kind == LINE) {
        o = line_at(q);
    } else if (kind == GLOW) {
        o = glow_at(q);
    } else {
        o = inner_at(q);
    }
    let a = clamp(o.a, 0.0, 1.0);
    return vec4f(clamp(o.rgb, vec3f(0.0), vec3f(a)), a);
}
