// A liquid in an app's shape, whole: the app calls liquidAt and gives nothing (`engine::link::goo`
// binds it all, as the shader's second and third groups). Places are px from the top left of the
// shape's box.
struct Liquid {
    skin: vec4f,      // the skin glow's strength, its shell (px), how opaque the skin is, how far shapes melt (px)
    water: vec4f,     // the liquid's colour (sRGB) and its dye
    glow: vec4f,      // the skin glow's colour
    on: vec4f,        // whether there are maps to read (1), how stirred the liquid is as a whole
};
@group(2) @binding(1) var<uniform> LIQUID: Liquid;
@group(2) @binding(2) var<uniform> SHAPE: vec4f;        // its box (width, height, px), half its thickness (px)
@group(2) @binding(3) var edgeMap: texture_2d<f32>;     // how far inside the shape's edge, px, below 0 outside
@group(2) @binding(4) var zoneMap: texture_2d<f32>;     // the text's shallows' zone, its top left on the box's

fn mapsOn() -> bool { return LIQUID.on.x > 0.5; }

// How far past the shape's box the edge's map reaches at each side, px (`PAST` in `link::goo`).
const EDGE_PAST: f32 = 24.0;

// How far p is inside the shape's edge, px: below 0 outside.
fn edgeAt(p: vec2f) -> f32 {
    // (The map's size is worked out, not asked of it: Windows' older shader compiler, FXC, gives up
    // on a shader that asks for it at every reading beside the liquid's own maps.)
    let size = ceil(max(SHAPE.xy, vec2f(0.0))) + 2.0 * EDGE_PAST;
    let at = p + EDGE_PAST - 0.5;
    let c = clamp(at, vec2f(0.0), size - 1.0);
    let f = floor(c);
    let t = c - f;
    let i = vec2i(f);
    let j = min(i + 1, vec2i(size) - 1);
    let a = mix(textureLoad(edgeMap, i, 0).r, textureLoad(edgeMap, vec2i(j.x, i.y), 0).r, t.x);
    let b = mix(textureLoad(edgeMap, vec2i(i.x, j.y), 0).r, textureLoad(edgeMap, j, 0).r, t.x);
    return mix(a, b, t.y) - distance(at, c);
}

// How deep p is under the edge, px, the creases rounded where two edges meet (`soft` px wide), for
// light that shines in from the edge: along a straight edge, and at the edge itself, the true depth.
fn depthAt(p: vec2f, soft: f32) -> f32 {
    let d = max(edgeAt(p), 0.0);
    if (soft <= 0.0) { return d; }
    var sum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let w = (1.0 - 0.4 * f32(abs(x))) * (1.0 - 0.4 * f32(abs(y)));
            sum += w * max(edgeAt(p + 0.8 * soft * vec2f(f32(x), f32(y))), 0.0);
        }
    }
    return min(d, sum / 6.76);
}

fn fieldAt(p: vec2f) -> f32 { return -edgeAt(p); }
fn accentTaps(p: vec2f, e: f32, r: f32) -> vec4f {
    return vec4f(fieldAt(p + vec2f(e, 0.0)), fieldAt(p - vec2f(e, 0.0)), fieldAt(p + vec2f(0.0, e)), fieldAt(p - vec2f(0.0, e)));
}

// How much of the text's zone lies at p, 0..1, none past it.
fn zoneTexel(i: vec2i) -> f32 {
    if (any(i < vec2i(0)) || any(i >= vec2i(textureDimensions(zoneMap)))) { return 0.0; }
    return textureLoad(zoneMap, i, 0).r;
}
fn shoalAt(p: vec2f) -> f32 {
    let f = floor(p - 0.5);
    let t = p - 0.5 - f;
    let i = vec2i(f);
    let a = mix(zoneTexel(i), zoneTexel(i + vec2i(1, 0)), t.x);
    let b = mix(zoneTexel(i + vec2i(0, 1)), zoneTexel(i + vec2i(1, 1)), t.x);
    return mix(a, b, t.y);
}

// How stirred the liquid is at p (0 still, around 1 churning), for light of the app's own that
// follows it; LIQUID.on.y is the whole liquid's.
fn stirAt(p: vec2f) -> f32 {
    if (!mapsOn()) { return 0.0; }
    return flowStirAt(gridAt((p - U.flowK.xy) / max(U.flowK.z, 1.0)));
}

// The liquid at p, lit and coloured as the settings say: premultiplied sRGB, clear outside.
fn liquidAt(p: vec2f) -> vec4f {
    let da = fieldAt(p);
    let wide = SHAPE.z;
    let mid = 0.5 * SHAPE.xy;
    // The line its round ends are drawn round: the box, half its thickness in from each side.
    let ce = clamp(p, min(vec2f(wide), mid), max(SHAPE.xy - wide, mid));
    let o = look(p, vec4f(0.0), da, LIQUID.water, LIQUID.skin.z, 1.0, LIQUID.skin.y, LIQUID.skin.x, LIQUID.glow, ce, wide, wide, 1.0, cover(da, 0.0), max(LIQUID.skin.w, 0.001), U.flowK.xy, false);
    if (o.a <= 0.0) { return vec4f(0.0); }
    let a = clamp(o.a, 0.0, 1.0);
    return vec4f(clamp(o.rgb / o.a, vec3f(0.0), vec3f(1.0)) * a, a);
}
