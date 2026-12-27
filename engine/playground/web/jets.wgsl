// The gas's source for engine::gpu: Vinyl's jets (oleroma/Wall, wallpapers/vinyl/shaders/gas.wgsl)
// round the lab's record, with three things of the lab's own: its jets in their place (`u_labs`), a
// pointer that stirs the air, and the colours of the record's label poured with the gas.
// `gas::GasScene::uniforms` fills this block.
struct LabGas {
    // the record's centre and diameter in design units (CSS px), live 0..1
    disc: vec4<f32>,
    // amount, push, bursts, flicker
    jets: vec4<f32>,
    // stir, the gas's clock (seconds), jet thickness, whose jets: 0 Vinyl's, 1 the lab's
    more: vec4<f32>,
    // the pointer in the air: where it is and how fast it moves (design units a second)
    hand: vec4<f32>,
    // how much of the gas is coloured 0..1, how far the record has turned (radians)
    colour: vec4<f32>,
    // the lab's jets (src/jets.rs): what leaves the rim, `RIM` places clockwise from the left,
    // two in each: gas and push out, push clockwise and nothing, as half floats
    rim: array<vec4<u32>, 512>,
};
const RIM: u32 = 1024u;
@group(0) @binding(0) var<uniform> u_lab: LabGas;
fn u_cx() -> f32 { return u_lab.disc.x; }
fn u_cy() -> f32 { return u_lab.disc.y; }
fn u_d() -> f32 { return u_lab.disc.z; }
fn u_live() -> f32 { return u_lab.disc.w; }
fn u_amount() -> f32 { return u_lab.jets.x; }
fn u_push() -> f32 { return u_lab.jets.y; }
fn u_bursts() -> f32 { return u_lab.jets.z; }
fn u_flicker() -> f32 { return u_lab.jets.w; }
fn u_stir() -> f32 { return u_lab.more.x; }
fn wall_t() -> f32 { return u_lab.more.y; }
fn u_thick() -> f32 { return u_lab.more.z; }
fn u_labs() -> bool { return u_lab.more.w > 0.5; }

// How wide the pointer's push is (design units) and how hard, a second.
const HAND_WIDE: f32 = 26.0;
const HAND_PUSH: f32 = 24.0;

fn hand(p: vec2<f32>) -> vec2<f32> {
    let d = (p - u_lab.hand.xy) / HAND_WIDE;
    return u_lab.hand.zw * HAND_PUSH * exp(-dot(d, d));
}

// Where the corona's gas comes from and what moves it, for the gas simulated over the screen's
// still air. The record is a solid body moving through it. Gas bursts out of the rim in many narrow jets that flare and die away on
// their own clocks, all round it; each is pushed straight out and wobbles a little sideways, so
// the jets roll up into curls at their edges and thin out as they spread, like flares on the sun.
//
// u_cx/cy/d() the record's centre and diameter in design units · u_live() 0 at rest to 1 playing
// u_amount() how much gas the jets carry, 0 to about 2 · u_push() how hard they shoot out, 0 to 1
// u_bursts() how many jets round the rim · u_flicker() how fast they flare and die, a second
// u_stir() how much they wobble sideways, 0 to 1 · u_thick() how wide each jet is, 0 to 1

fn gas_hash(c: vec2<i32>) -> f32 {
    var v = vec2<u32>(bitcast<u32>(c.x), bitcast<u32>(c.y)) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    return f32(v.x & 0xffffu) / 65535.0;
}

// Value noise round the rim (it joins up every `period` across) and over time.
fn gas_noise(x: f32, t: f32, period: i32) -> f32 {
    let i = vec2<i32>(i32(floor(x)), i32(floor(t)));
    let f = fract(vec2<f32>(x, t));
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let x0 = ((i.x % period) + period) % period;
    let x1 = (x0 + 1) % period;
    let a = gas_hash(vec2<i32>(x0, i.y));
    let b = gas_hash(vec2<i32>(x1, i.y));
    let c = gas_hash(vec2<i32>(x0, i.y + 1));
    let d = gas_hash(vec2<i32>(x1, i.y + 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The lab's jets at one place on the rim, and between places (`around`: turns from the left, 0 to 1).
fn rim_at(i: u32) -> vec3<f32> {
    let two = u_lab.rim[(i % RIM) / 2u];
    let one = select(two.xy, two.zw, i % 2u == 1u);
    return vec3<f32>(unpack2x16float(one.x), unpack2x16float(one.y).x);
}
fn rim_jets(around: f32) -> vec3<f32> {
    let x = fract(around) * f32(RIM);
    let i = u32(x);
    return mix(rim_at(i), rim_at(i + 1u), fract(x));
}

fn gas_source(p: vec2<f32>) -> vec4<f32> {
    let radius = max(u_d() * 0.5, 1.0);
    let q = (p - vec2<f32>(u_cx(), u_cy())) / radius;
    let r = length(q);
    let solid = 1.0 - smoothstep(0.97, 0.995, r);
    if (r > 1.12) {
        return vec4<f32>(0.0, hand(p), solid);
    }
    let dir = q / max(r, 1e-4);
    let turn = atan2(dir.y, dir.x) / 6.2831853 + 0.5;
    // Just outside the rim.
    let band = exp(-max(r - 1.0, 0.0) / 0.035) * smoothstep(0.985, 1.0, r);
    let live = clamp(u_live(), 0.0, 1.0);
    let sideways = vec2<f32>(-dir.y, dir.x);
    if (u_labs()) {
        let jet = rim_jets(turn);
        let blown = (dir * jet.y + sideways * jet.z) * band * live * radius * 40.0;
        return vec4<f32>(band * live * jet.x * 7.0, blown + hand(p), solid);
    }
    let n = max(i32(round(u_bursts())), 3);
    let around = turn * f32(n);
    let t = wall_t() * max(u_flicker(), 0.0);
    // Each jet flares and dies on its own: the noise round the rim, sharpened so only its peaks
    // shoot, which come and go over time (a second, finer noise splits jets into strands).
    let flare = gas_noise(around, t, n);
    let fine = gas_noise(around * 3.0 + 17.0, t * 1.7 + 50.0, n * 3);
    // Thicker jets let more of the noise's hump through: at 0.5 the peaks above 0.3.
    let low = 0.6 * (1.0 - clamp(u_thick(), 0.0, 1.0));
    let jet = smoothstep(low, min(low + 0.55, 0.95), flare) * (0.4 + 0.6 * fine);
    let wobble = gas_noise(around * 2.0 + 5.0, t * 2.3 + 90.0, n * 2) - 0.5;
    let gas = band * live * max(u_amount(), 0.0) * (0.05 + jet) * 7.0;
    let shoot = dir * band * live * jet * u_push() * radius * 40.0;
    let side = sideways * band * live * u_stir() * radius * 20.0 * wobble;
    return vec4<f32>(gas, shoot + side + hand(p), solid);
}

// The label's colours (`label_colour`, shared with the picture), poured by the jets over them.
fn gas_colour(p: vec2<f32>) -> vec4<f32> {
    let q = p - vec2<f32>(u_cx(), u_cy());
    return vec4<f32>(label_colour(atan2(q.y, q.x) - u_lab.colour.y), u_lab.colour.x);
}
