// The menu's goo: a panel, its icon backgrounds and its accents (the goo dot, its drop, strands,
// rings, soft glows) as signed distance fields, drawn in one pass. Shapes of a group melt into each
// other (a smooth minimum of radius `k`), and the panel melts round the icon backgrounds that grow
// out of it. How the goo is lit and coloured is the look's (goo.wgsl), put in at "// @look".
//
// Each shape is five vec4f ("Shape" in engine/API.md, "The menu"):
//   [0] centre x, centre y, a, b
//   [1] c, d, e, f
//   [2] type, reach (how far it is drawn from its centre), group, extra
//   [3] its colour, unpremultiplied
//   [4] more parameters (a magnified band's; an accent's skin glow)
// Types: 0 circle (a radius); 1 rounded box (a, b half sizes, c corner); 2 squircle (a radius);
// 3 arc band with round ends, 4 with flat ends (a radius, b half thickness, c d the rotation that
// turns its middle onto +y, e f sine and cosine of half its sweep); 5 ring (a radius, b half
// thickness); 6 pie (a radius, c d rotation, e f half sweep, extra: a hole of that radius); 7 round
// cone, from a circle of radius a round the centre to one of radius b round (c, d); 8 magnified
// band, panels only (`mband`): a radius, b half thickness, c d the angle of its middle and half its
// sweep, e f the finger, [4] the magnification, its reach, how far a grown point moves out, and 1
// for round ends plus twice how many px it widens per unit of growth; 9 the icon mask (a radius);
// 10 magnified strip, panels only (`mstrip`): a half the length between its round ends' middles, b half
// thickness, c d the way it runs, e the finger's place along it from its middle, f how many px it widens
// per unit of growth, [4] the magnification, its reach, and how far a grown point moves across it.
// Groups: 0 panel (extra 1: a link of a chain, joined to the others with no melting), 1 icon
// background ([4].x 1: seated on its panel), 2 accent (2.25: the liquid's own; extra its level's
// opacity; [4] its skin glow's strength, thickness in px, and colour packed 8 bits a channel),
// 3 ring accent (extra half its width), 4 soft accent (extra the solid share), 5 hole (no accent
// draws inside it).

struct Pass {
    screen: vec4f,   // the surface's size (px), one over it
    melt: vec4f,     // k (px), blend (px, 0 off), edgeSoft, dotSoft (px, 0 crisp)
    cells: vec4f,    // the liquid grid's cells across
    dip: vec4f,      // the icons' dip: its first spot's corner (px), spots a px, 1 when on
    dipN: vec4f,     // its spots across and down
    rimAt: vec4f,    // the one accent disc whose rim rings in lobes: centre, radius, 1 on
    rim: vec4f,      // how far three lobes (x cos 3a, y sin 3a) and four (z, w) push its edge out
    shapes: array<vec4f, 320>,
};
@group(0) @binding(1) var<uniform> P: Pass;
@group(0) @binding(2) var liqMap: texture_2d<f32>;
@group(0) @binding(3) var inkMap: texture_2d<f32>;
@group(0) @binding(4) var hgtMap: texture_2d<f32>;
@group(0) @binding(5) var glintMap: texture_2d<f32>;
@group(0) @binding(7) var dipMap: texture_2d<f32>;

const FAR: f32 = 1e5;

// Which shapes this tile can meet, a bit each: the only ones it works out.
var<private> near_shapes: vec2u;
// What this tile draws: 0 all of it, 1 the panel's share, 2 the rest, 3 only the accents' glow. 1 and 2
// one over the other, with anything between, are all of it.
var<private> part: f32;

// Takes the first shape out of `left`; -1 when none is.
fn next_shape(left: ptr<function, vec2u>) -> i32 {
    let l = *left;
    if (l.x != 0u) {
        (*left).x = l.x & (l.x - 1u);
        return i32(countTrailingZeros(l.x));
    }
    if (l.y != 0u) {
        (*left).y = l.y & (l.y - 1u);
        return 32 + i32(countTrailingZeros(l.y));
    }
    return -1;
}

fn shape(i: i32, row: i32) -> vec4f { return P.shapes[i * 5 + row]; }

fn eval_map(m: texture_2d<f32>, g: vec2f) -> vec4f {
    return textureSampleLevel(m, linearClamp, g / vec2f(textureDimensions(m)), 0.0);
}

// What the look reads of the liquid's grid and maps.
fn flowN2() -> vec2f { return vec2f(P.cells.x); }
fn reach2() -> vec2f { return vec2f(U.flowS.z); }
fn gridAt(q: vec2f) -> vec2f {
    let g = (q + U.flowS.z) * (0.5 * P.cells.x / U.flowS.z) + 1.0;
    return clamp(g, vec2f(0.5), vec2f(P.cells.x + 1.5));
}
fn cellR() -> f32 { return 2.0 * U.flowS.z / max(P.cells.x, 1.0); }
fn glintN2() -> vec2f { return vec2f(128.0); }
fn glintCell() -> f32 { return 2.0 * U.flowS.z / 128.0; }
fn liqAt(g: vec2f) -> vec4f { return eval_map(liqMap, g); }
fn hgtAt(g: vec2f) -> vec4f { return eval_map(hgtMap, g); }
fn inkAt(g: vec2f) -> vec4f { return eval_map(inkMap, g); }
fn glintAt(c: vec2f) -> vec4f {
    let n = vec2i(textureDimensions(glintMap));
    return textureLoad(glintMap, clamp(vec2i(floor(c)), vec2i(0), n - 1), 0);
}
fn mapsOn() -> bool { return true; }
fn shoalAt(p: vec2f) -> f32 {
    if (P.dip.w < 0.5) { return 0.0; }
    let s = clamp((p - P.dip.xy) * P.dip.z, vec2f(0.5), max(P.dipN.xy - 0.5, vec2f(0.5)));
    return eval_map(dipMap, s).r;
}

// The panel melts round icon backgrounds seated on it that reach out of it; ones well inside it
// leave its edge smooth instead of raising a bump over each.
fn melt(dp: f32, dd: f32, r: f32) -> f32 {
    let w = clamp(1.0 + 4.0 * (dp - dd) / r, 0.0, 1.0);
    return mix(min(dp, dd), smin(dp, dd, r), w);
}

// How many times as big an item `d` from the finger is: `mag` right under it, easing to 1 at `reach`.
fn swell(d: f32, reach: f32, mag: f32) -> f32 {
    let t = d / max(reach, 0.001);
    if (mag <= 1.0 || t >= 1.0) { return 1.0; }
    return 1.0 + (mag - 1.0) * (1.0 + cos(3.14159265 * t)) * 0.5;
}

// A band magnified as its items are, point by point: at each angle a point of its middle line moves
// out as an item there would, and is as thick there as that item's outline grows.
struct Band { mid: vec2f, r: f32, half: f32, a: f32, ap: f32, finger: vec2f, mag: f32, reach: f32, out: f32, wrap: f32 };

// The band's middle line's point at angle a (xy) and its half thickness (z).
fn band_point(b: Band, a: f32) -> vec3f {
    let dir = vec2f(cos(a), sin(a));
    let m = swell(length(b.mid + dir * b.r - b.finger), b.reach, b.mag);
    return vec3f(b.mid + dir * (b.r + (m - 1.0) * b.out), b.half + (m - 1.0) * b.wrap);
}

// How far p is from the band's circle at angle a.
fn band_gap(b: Band, a: f32, p: vec2f) -> f32 {
    let c = band_point(b, b.a + clamp(a, -b.ap, b.ap));
    return length(p - c.xy) - c.z;
}

// Flat ends: as thick and as far out as at its own angle.
fn band_flat(b: Band, rel: f32, rr: f32) -> f32 {
    let cl = clamp(rel, -b.ap, b.ap);
    let c = band_point(b, b.a + cl);
    let d = abs(rr - length(c.xy - b.mid)) - c.z;
    if (rel == cl) { return d; }
    return max(d, rr * sin(min(abs(rel - cl), 1.5707963)));
}

// The nearest of the band's circles between angles lo and hi, then narrowed round the nearest.
fn band_search(b: Band, lo: f32, hi: f32, p: vec2f) -> f32 {
    var da = (hi - lo) / 8.0;
    var best = lo;
    var d = FAR;
    for (var j = 0; j < 9; j++) {
        let a = lo + da * f32(j);
        let g = band_gap(b, a, p);
        if (g < d) { d = g; best = a; }
    }
    for (var j = 0; j < 4; j++) {
        da *= 0.5;
        let g0 = band_gap(b, best - da, p);
        let g1 = band_gap(b, best + da, p);
        if (g0 < d && g0 <= g1) { d = g0; best -= da; } else if (g1 < d) { d = g1; best += da; }
    }
    return d;
}

fn mband(i: i32, p: vec2f) -> f32 {
    let s0 = shape(i, 0);
    let s1 = shape(i, 1);
    let s4 = shape(i, 4);
    let wrap = floor(s4.w / 2.0);
    let b = Band(s0.xy, s0.z, s0.w, s1.x, s1.y, s1.zw, s4.x, s4.y, s4.z, wrap);
    let q = p - b.mid;
    let rr = length(q);
    let grow = max(b.mag - 1.0, 0.0);
    // Far from the ring it can bend to, a lower bound is enough: nothing melts there.
    let bound = abs(rr - (b.r + 0.5 * grow * b.out)) - (0.5 * grow * abs(b.out) + b.half + grow * wrap);
    if (bound > P.melt.x + 2.0) { return bound; }
    let turn = atan2(q.y, q.x) - b.a;
    let rel = atan2(sin(turn), cos(turn));
    if (s4.w - wrap * 2.0 <= 0.5) { return band_flat(b, rel, rr); }
    let span = min((b.half + grow * (wrap + abs(b.out))) / max(rr, 1.0) + 0.05, 1.5);
    let lo = max(rel - span, -b.ap - 0.01);
    let hi = min(rel + span, b.ap + 0.01);
    // Where nothing the search could look at is magnified, the band is a plain arc: its nearest
    // circle is the one at the nearest angle. Every angle the search tries lies within `dev` of it.
    let at = clamp(rel, -b.ap, b.ap);
    let cn = b.mid + vec2f(cos(b.a + at), sin(b.a + at)) * b.r;
    let dev = max(abs(clamp(lo, -b.ap, b.ap) - at), abs(clamp(hi, -b.ap, b.ap) - at)) + abs(hi - lo) * 0.125 + 0.02;
    if (grow <= 0.0 || length(cn - b.finger) - b.r * dev >= max(b.reach, 0.001)) {
        return length(p - cn) - b.half;
    }
    return band_search(b, lo, hi, p);
}

// How far q is from strip i's circle at `t` along it, q along and across it from its middle.
fn strip_gap(s1: vec4f, s4: vec4f, half: f32, t: f32, q: vec2f) -> f32 {
    let g = swell(abs(t - s1.z), s4.y, s4.x) - 1.0;
    return length(q - vec2f(t, g * s4.z)) - half - g * s1.w;
}

// A straight strip magnified as its items are: a circle at every point of it, moved across and grown as
// an item there would be.
fn mstrip(i: i32, p: vec2f) -> f32 {
    let s0 = shape(i, 0);
    let s1 = shape(i, 1);
    let s4 = shape(i, 4);
    let w = p - s0.xy;
    let q = vec2f(dot(w, s1.xy), dot(w, vec2f(-s1.y, s1.x)));
    let grow = max(s4.x - 1.0, 0.0);
    let at = clamp(q.x, -s0.z, s0.z);
    // Far from all it can bend through, a lower bound is enough: nothing melts there.
    let across = q.y - clamp(q.y, min(grow * s4.z, 0.0), max(grow * s4.z, 0.0));
    let bound = length(vec2f(q.x - at, across)) - s0.w - grow * s1.w;
    if (bound > P.melt.x + 2.0) { return bound; }
    // The nearest circle lies no further along than it can have moved and grown.
    let span = s0.w + grow * (s1.w + abs(s4.z)) + 1.0;
    if (grow <= 0.0 || abs(at - s1.z) >= s4.y + span) { return length(vec2f(q.x - at, q.y)) - s0.w; }
    let lo = max(at - span, -s0.z);
    var da = (min(at + span, s0.z) - lo) / 8.0;
    var best = at;
    var d = strip_gap(s1, s4, s0.w, at, q);
    for (var j = 0; j < 9; j++) {
        let t = lo + da * f32(j);
        let g = strip_gap(s1, s4, s0.w, t, q);
        if (g < d) { d = g; best = t; }
    }
    for (var j = 0; j < 5; j++) {
        da *= 0.5;
        let t0 = max(best - da, -s0.z);
        let t1 = min(best + da, s0.z);
        let g0 = strip_gap(s1, s4, s0.w, t0, q);
        let g1 = strip_gap(s1, s4, s0.w, t1, q);
        if (g0 < d && g0 <= g1) { d = g0; best = t0; } else if (g1 < d) { d = g1; best = t1; }
    }
    return d;
}

// p from the middle of the shape, on the plain shape: its squash and its rim's lobes undone (xy),
// and how much a distance found there counts (z).
fn unbent(s0: vec4f, s1: vec4f, s2: vec4f, p: vec2f) -> vec3f {
    if (!is_disc(s2.x)) { return vec3f(p - s0.xy, 1.0); }
    let q = unsquashed(p - s0.xy, s1.z, s1.w);
    if (P.rimAt.w > 0.5 && s2.z > 1.5 && s2.z < 2.5 && all(s0.xyz == P.rimAt.xyz)) {
        let l = unlobed(q.xy, P.rim);
        return vec3f(l.xy, q.z * l.z);
    }
    return q;
}

fn dist(i: i32, p: vec2f) -> f32 {
    let s0 = shape(i, 0);
    let s1 = shape(i, 1);
    let s2 = shape(i, 2);
    return dist_at(s0, s1, s2, unbent(s0, s1, s2, p));
}

// How deep a point u (`unbent`) is under an accent's dome, where its distance is d: a circle's and a
// cone's are their distance, any other shape's is read from its dome.
fn depth_at(s0: vec4f, s2: vec4f, u: vec3f, d: f32) -> f32 {
    let t = s2.x;
    if (d >= 0.0 || t < 0.5 || !is_disc(t)) { return d; }
    return domeDepth(d, dome_at(on_mask(u.xy, s0.z).xy, t), s0.z * u.z);
}

fn depth(i: i32, p: vec2f) -> f32 {
    let s0 = shape(i, 0);
    let s1 = shape(i, 1);
    let s2 = shape(i, 2);
    let u = unbent(s0, s1, s2, p);
    return depth_at(s0, s2, u, dist_at(s0, s1, s2, u));
}

// The accents' melted depth (under their domes) at the four points e right, left, below and above p.
fn accentTaps(p: vec2f, e: f32, r: f32) -> vec4f {
    var at = array<vec2f, 4>(p + vec2f(e, 0.0), p - vec2f(e, 0.0), p + vec2f(0.0, e), p - vec2f(0.0, e));
    var d = vec4f(FAR);
    var left = near_shapes;
    for (var i = next_shape(&left); i >= 0; i = next_shape(&left)) {
        let s2 = shape(i, 2);
        if (s2.z < 1.5 || s2.z > 2.5) { continue; }
        let c = shape(i, 0).xy;
        for (var j = 0; j < 4; j++) {
            if (length(at[j] - c) - s2.y <= d[j] + r) { d[j] = smin(d[j], depth(i, at[j]), r); }
        }
    }
    return d;
}

// @look

// The groups' melted fields at a pixel, with what melts along: their colours, and what the look
// reads of the accents.
struct Fields {
    dp: f32, dc: f32, cp: vec4f, cc: vec4f,            // panel, its chain
    dd: f32, dds: f32, ddf: f32, cd: vec4f,            // icon backgrounds: all, seated, free
    da: f32, dg: f32, ca: vec4f, pa: f32, ow: f32,     // accents: distance, depth, colour, opacity, the liquid's own share
    ia: f32, sa: f32, ga: vec4f, ce: vec2f, rr: f32, wl: f32,  // their skin glow, centre, radius, half width here
    dr: f32, cr: vec4f, soft: vec4f, dh: f32,          // rings, soft accents, holes
};

fn add_soft(f: ptr<function, Fields>, i: i32, p: vec2f) {
    let s0 = shape(i, 0);
    let col = shape(i, 3);
    let t = length(p - s0.xy) / max(s0.z, 0.001);
    let a = col.a * clamp((1.0 - t) / max(1.0 - shape(i, 2).w, 0.001), 0.0, 1.0);
    (*f).soft = vec4f(col.rgb * a, a) + (*f).soft * (1.0 - a);
}

fn add_panel(f: ptr<function, Fields>, i: i32, p: vec2f, lb: f32, r: f32) {
    let s2 = shape(i, 2);
    if (s2.w > 0.5) {
        if (lb >= (*f).dc) { return; }
        let d = dist(i, p);
        if (d < (*f).dc) { (*f).dc = d; (*f).cc = shape(i, 3); }
        return;
    }
    if (lb >= (*f).dp + r) { return; }
    var d = 0.0;
    if (s2.x > 9.5) { d = mstrip(i, p); } else if (s2.x > 7.5 && s2.x < 8.5) { d = mband(i, p); } else { d = dist(i, p); }
    let h = join_share((*f).dp, d, r);
    (*f).dp = join_at((*f).dp, d, h, r);
    (*f).cp = mix(shape(i, 3), (*f).cp, h);
}

fn add_background(f: ptr<function, Fields>, i: i32, p: vec2f, lb: f32, r: f32) {
    let seat = shape(i, 4).x > 0.5;
    if (lb >= (*f).dd + r && lb >= select((*f).ddf, (*f).dds, seat) + r) { return; }
    let d = dist(i, p);
    let h = join_share((*f).dd, d, r);
    (*f).dd = join_at((*f).dd, d, h, r);
    (*f).cd = mix(shape(i, 3), (*f).cd, h);
    if (seat) { (*f).dds = smin((*f).dds, d, r); } else { (*f).ddf = smin((*f).ddf, d, r); }
}

// The accent's half width at p: a cone's where p is along it, a squashed disc's across.
fn half_width(s0: vec4f, s1: vec4f, t: f32, p: vec2f) -> f32 {
    if (t > 6.5 && t < 7.5) {
        let ba = s1.xy - s0.xy;
        return mix(s0.z, s0.w, clamp(dot(p - s0.xy, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0));
    }
    if (s1.z != 0.0 && is_disc(t)) {
        let kq = squash_by(s1.z);
        return s0.z * min(kq, 1.0 / kq);
    }
    return s0.z;
}

fn add_accent(f: ptr<function, Fields>, i: i32, p: vec2f, r: f32) {
    let s0 = shape(i, 0);
    let s1 = shape(i, 1);
    let s2 = shape(i, 2);
    let s4 = shape(i, 4);
    let u = unbent(s0, s1, s2, p);
    let d = dist_at(s0, s1, s2, u);
    (*f).dg = smin((*f).dg, depth_at(s0, s2, u, d), r);
    let h = join_share((*f).da, d, r);
    (*f).da = join_at((*f).da, d, h, r);
    (*f).wl = mix(half_width(s0, s1, s2.x, p), (*f).wl, h);
    (*f).ca = mix(shape(i, 3), (*f).ca, h);
    (*f).pa = mix(s2.w, (*f).pa, h);
    (*f).ow = mix(select(0.0, 1.0, s2.z > 2.1), (*f).ow, h);
    (*f).ia = mix(s4.y, (*f).ia, h);
    (*f).sa = mix(s4.x, (*f).sa, h);
    (*f).ce = mix(s0.xy, (*f).ce, h);
    (*f).rr = mix(s0.z, (*f).rr, h);
    let hi = floor(s4.zw / 256.0);
    let lo = s4.zw - hi * 256.0;
    (*f).ga = mix(vec4f(hi.x, lo.x, hi.y, lo.y) / 255.0, (*f).ga, h);
}

// What this part can't show isn't worked out: the panel's field is read only by the panel's own
// share and by a melted dot, the accents' in the panel's share only by a melted one.
fn fields(p: vec2f, r: f32) -> Fields {
    var f: Fields;
    f.dp = FAR; f.dc = FAR; f.dd = FAR; f.dds = FAR; f.ddf = FAR;
    f.da = FAR; f.dg = FAR; f.dr = FAR; f.dh = FAR;
    let want_panel = part < 1.5 || P.melt.y > 0.5;
    let want_accent = part < 0.5 || part > 1.5 || P.melt.y > 0.5;
    var left = near_shapes;
    for (var i = next_shape(&left); i >= 0; i = next_shape(&left)) {
        let s2 = shape(i, 2);
        let lb = length(p - shape(i, 0).xy) - s2.y;
        if (s2.z < 0.5) {
            if (want_panel) { add_panel(&f, i, p, lb, r); }
        } else if (s2.z < 1.5) {
            add_background(&f, i, p, lb, r);
        } else if (s2.z < 2.5) {
            if (want_accent && lb < f.da + r) { add_accent(&f, i, p, r); }
        } else if (s2.z < 3.5) {
            if (lb - s2.w < f.dr) {
                let e = abs(dist(i, p)) - s2.w;
                if (e < f.dr) { f.dr = e; f.cr = shape(i, 3); }
            }
        } else if (s2.z < 4.5) {
            if (lb < 0.0) { add_soft(&f, i, p); }
        } else if (lb < f.dh) {
            f.dh = min(f.dh, dist(i, p));
        }
    }
    if (f.dc < 1e4) {
        let h = join_share(f.dp, f.dc, r);
        f.dp = join_at(f.dp, f.dc, h, r);
        f.cp = mix(f.cc, f.cp, h);
    }
    return f;
}

// The panel over `o`; also the accent's share of the blob's colour (x) and its coverage (y) where the two melt.
fn panel(f: ptr<function, Fields>, r: f32, melted: bool, o: ptr<function, vec4f>) -> vec2f {
    // Free backgrounds melt as goo does, all round: `melt`'s cut-off would put corners in the neck.
    var db = smin(melt((*f).dp, (*f).dds, r), (*f).ddf, r);
    var soft = P.melt.z;
    var share = 0.0;
    if (melted) {
        // One smooth logistic: all the accent's well inside it, none well inside the panel past it,
        // over the blend width, so the colours bleed into each other with no crease.
        let x = clamp(((*f).da - max(db, 0.0)) / max(P.melt.y / 3.0, 0.001), -30.0, 30.0);
        share = 1.0 / (1.0 + exp(x));
        // The union melts no wider than a fixed radius: a wide blend spreads the colours, not the shape.
        db = smin(db, (*f).da, min(P.melt.y, 96.0));
        soft = mix(P.melt.z, P.melt.w, share);
    }
    let cov = cover(db, soft);
    // Melted, the panel covers only its share, so that the accent over it makes the blob exactly as
    // opaque as that coverage: no denser halo where the edge blurs.
    var pc = cov;
    if (melted) { pc = select(cov * (1.0 - share) / max(1.0 - share * cov, 0.001), 0.0, share > 0.999); }
    *o = over(*o, (*f).cp, pc);
    return vec2f(share, cov);
}

fn goo(p: vec2f) -> vec4f {
    let r = max(P.melt.x, 0.001);
    var f = fields(p, r);
    var o = vec4f(0.0);
    let melted = P.melt.y > 0.5 && f.dp < 1e4 && f.da < 1e4;
    var share = vec2f(0.0);
    if (f.dp < 1e4) { share = panel(&f, r, melted, &o); }
    if (part > 0.5 && part < 1.5) { return o; }
    if (part > 1.5) { o = vec4f(0.0); }
    o = f.soft + o * (1.0 - f.soft.a);
    o = over(o, f.cd, cover(f.dd, P.melt.w));
    // A hole leaves the accent out: a later pass draws that dot again, and the two would stack.
    var hk = 1.0;
    if (f.dh < 1e4) { hk = 1.0 - cover(f.dh, P.melt.w); }
    let ac = select(cover(f.da, P.melt.w), share.x * share.y, melted) * hk;
    o = look(p, o, f.dg, f.ca, f.pa, f.ow, f.ia, f.sa, f.ga, f.ce, f.rr, f.wl, hk, ac, r, f.ce, part > 2.5);
    if (part > 2.5) { return o; }
    return over(o, f.cr, clamp(0.5 - f.dr, 0.0, 1.0));
}

struct Tile {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) near: vec2u,
    @location(1) @interpolate(flat) part: f32,
};

// A tile: its corners (px: left, top, right, bottom) and the shapes it can meet.
@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) box: vec4f, @location(1) near: vec2u, @location(2) part: f32) -> Tile {
    let c = mix(box.xy, box.zw, vec2f(f32(i & 1u), f32(i >> 1u)));
    let ndc = c * P.screen.zw * 2.0 - 1.0;
    return Tile(vec4f(ndc.x, -ndc.y, 0.0, 1.0), near, part);
}

@fragment
fn fs(t: Tile) -> @location(0) vec4f {
    near_shapes = t.near;
    part = t.part;
    let o = goo(t.at.xy);
    let a = clamp(o.a, 0.0, 1.0);
    return vec4f(clamp(o.rgb, vec3f(0.0), vec3f(a)), a);
}
