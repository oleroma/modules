//! The playground's settings: what the sliders change. Each is one of the apps' own settings (as
//! oryx-win's `Physics` and `Gel` have them, with their defaults: Olex's swipely settings of
//! 2026-11-30), so a value found here means the same there. The engine's hidden numbers (tune.json)
//! are listed by the engine itself (`engine::tune::knobs_json`), not here.
//!
//! The liquid runs on the processor (as the apps run it today) or on the graphics chip
//! (`engine::gpu::liquid`, the physically based one), and both read the same six settings, each
//! a real quantity in real units, none doing what another does: the grid's Feature size and
//! Detail, and the liquid's Viscosity, Flow index, Layer depth and Gravity. So the same settings
//! are the same liquid wherever it runs.

/// One slider.
pub struct Setting {
    pub group: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    /// The slider's step (0: smooth).
    pub step: f32,
    pub about: &'static str,
}

macro_rules! settings {
    ($( $id:ident = $group:literal $name:literal $label:literal $def:expr, $lo:expr, $hi:expr, $step:expr, $about:literal; )*) => {
        /// Each setting's place in [`SETTINGS`].
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        pub enum S { $($id),* }
        pub static SETTINGS: &[Setting] = &[
            $( Setting { group: $group, name: $name, label: $label, default: $def, min: $lo, max: $hi, step: $step, about: $about } ),*
        ];
    };
}

settings! {
    FEATURE = "Grid" "feature" "Feature size" 14.0, 4.0, 60.0, 0.1,
        "How big what touches the liquid is, px (1 px is 0.159 mm): how far a finger and a pour reach, and the scale of the sparkles and the shine. It never changes the grid or the liquid itself.";
    DETAIL = "Grid" "detail" "Detail" 1.82, 0.5, 8.0, 0.01,
        "How fine the liquid is worked out, px a cell (smaller is finer and costs more). It doesn't change the liquid, only how sharply it is drawn; held between Feature size / 40 and Feature size / 3.1, and coarser when the shape would need too many cells (the stats show the detail in use).";
    NU = "Liquid" "nu" "Viscosity" 0.012, 0.005, 5000.0, 0.0,
        "How thick the liquid is, mm² a second: water 1, olive oil 90, honey a few thousand; below 1 thinner than water. A thick liquid's eddies die sooner (one a millimetre wide lasts a tenth of a second in water, seconds only in a liquid a hundred times thinner) and the glass under it holds it harder.";
    FLOW = "Liquid" "flow" "Flow index" 2.0, 0.5, 2.0, 0.01,
        "1 plain (as water or oil); more thickens when stirred hard (as wet starch), less thins (as paint).";
    DEPTH = "Liquid" "depth" "Layer depth" 1.5, 0.2, 30.0, 0.1,
        "How deep the liquid is at rest, mm: the glass under it slows a thin layer (by 3 × viscosity / depth², and a liquid that thickens when stirred the harder the faster it slides), and a deeper layer's waves run faster.";
    GRAVITY = "Liquid" "gravity" "Gravity" 0.003, 0.001, 1.0, 0.0,
        "How hard the liquid is pulled flat, as a share of Earth's gravity: with Layer depth it sets how fast its waves run, √(9.81 m/s² × this × depth). At 1 a real layer, almost flat; at 0.003 soft, heaping high where pushed and sloshing slowly.";
    TURBULENCE = "Liquid" "turbulence" "Turbulence" 1.0, 0.0, 5.0, 0.01,
        "How hard the layer's own 3D eddies (as big as it is deep) break its flow up, so big swirls fray instead of living on: 1 is real physics (the textbook model, Elder's), 0 a purely 2D flow, more is a cheat.";
    BACKSCATTER = "Liquid" "backscatter" "Backscatter" 0.3, 0.0, 2.0, 0.01,
        "How much of what Turbulence takes comes back as small swirls where the flow tears, so it stays lively: a model (stochastic backscatter), real turbulence gives some back, how much is a guess; 0 none, 1 all it took, more a cheat.";
    SPARKLES = "Sparkles" "sparkles" "Brightness" 1.4, 0.0, 3.0, 0.01,
        "How bright the sparkles are.";
    SPARKLE_COUNT = "Sparkles" "sparkle_count" "How many" 2500.0, 0.0, 8000.0, 50.0,
        "How many sparkles ride the liquid.";
    SPARKLE_SIZE = "Sparkles" "sparkle_size" "Size" 1.21, 0.3, 3.0, 0.01,
        "How big each sparkle is.";
    TWINKLE = "Sparkles" "twinkle" "Twinkle" 1.0, 0.0, 1.0, 0.01,
        "How far the liquid tumbles each flake from lying flat.";
    FLAKE_GLOW = "Sparkles" "flake_glow" "Glow" 3.0, 0.0, 6.0, 0.01,
        "How much light they give off themselves.";
    LIQUID_HUE = "Liquid colour" "liquid_hue" "Hue" 303.2, 0.0, 360.0, 1.0,
        "The water's own colour, degrees round the colour wheel (Oryx's pink 303; swipely: each item's colour).";
    LIQUID_SATURATION = "Liquid colour" "liquid_saturation" "Saturation" 0.584, 0.0, 1.0, 0.01,
        "How strong the water's own colour is (Oryx's pink 0.58; 0 white).";
    LIQUID_DYE = "Liquid colour" "liquid_dye" "Strength" 0.46, 0.0, 1.0, 0.01,
        "How much dye the base liquid holds: 0 clear water. The base liquid and every pour are fluids of one kind: where a pour goes it takes the base's place, and the two blend by how much of the water each is.";
    GLOW_LIQUID = "Liquid colour" "glow_liquid" "Glow" 1.29, 0.0, 4.0, 0.01,
        "How much the base liquid's dye glows: it is fluorescent, and gives off light in its colour as much as there is of it (0 none; with Strength 0 there is no dye to glow).";
    INK_HUE = "Ink" "ink_hue" "Hue" -1.0, -1.0, 360.0, 1.0,
        "The colour each pour takes, degrees (as a swipely item's own ink); -1 a new colour every pour. Each pour keeps its own colour.";
    INK_SATURATION = "Ink" "ink_saturation" "Saturation" 0.93, 0.0, 2.0, 0.01,
        "How vivid the poured colour is (0 white).";
    INK_STRENGTH = "Ink" "ink_strength" "Strength" 1.0, 0.0, 1.0, 0.01,
        "How much dye a pour holds, as the base liquid's Strength: 0 pours clear water, which washes the base's colour away where it goes.";
    GLOW_INK = "Ink" "glow_ink" "Glow" 1.29, 0.0, 4.0, 0.01,
        "How much the poured fluid's dye glows: each in its own colour, as much as there is of it (0 none).";
    INK_POUR = "Ink" "ink_pour" "Pour" 1.0, 0.0, 2.0, 0.01,
        "How fast a pour comes in where you tap.";
    INK_SPREAD = "Ink" "ink_spread" "Spread" 1.0, 0.0, 3.0, 0.01,
        "How fast the poured fluid blurs into the liquid round it.";
    INK_FADE = "Ink" "ink_fade" "Fade" 0.0, 0.0, 60.0, 0.1,
        "How long a pour takes to turn back into base liquid, seconds (0 never: it only spreads).";
    GLOW_DEPTH = "Glow" "glow_depth" "From depth" 1.0, 0.0, 1.0, 0.01,
        "How much the glow follows the liquid's depth: 1 brighter where it heaps up and dimmer where it thins, as a real fluorescent layer; 0 even, whatever the depth.";
    GLOW_STIR = "Glow" "glow_stir" "From stirring" 3.0, 0.0, 6.0, 0.01,
        "How much brighter it glows where the water is stretched and sheared, as glowing plankton lights up where the sea is churned: what the water went through over the last half second, levelling off.";
    GLOW_SPEED = "Glow" "glow_speed" "From speed" 0.0, 0.0, 6.0, 0.01,
        "How much brighter it glows where the liquid moves fast, levelling off: a look, not physics (0 none).";
    CLOUD = "Body" "cloud" "Milky" 0.0, 0.0, 1.0, 0.01,
        "How milky the gel is.";
    FULLNESS = "Body" "fullness" "Fullness" 1.0, 0.0, 1.0, 0.01,
        "How full the gel's dome is.";
    FLOW_CLEAR = "Body" "flow_clear" "Flow clearness" -1.0, -1.0, 1.0, 0.01,
        "How moving liquid changes its colour's thickness (-1 thicker, 1 clearer).";
    CLEAR_THIN = "Body" "clear_thin" "Clear where thin" 3.0, 0.0, 3.0, 0.01,
        "How see-through the gel is where it is thin, in the lamp's light (needs Lamp).";
    SKIN_TIGHT = "Skin" "skin_tight" "Tightness" 0.5, 0.0, 1.0, 0.01,
        "How tight the membrane over the gel is.";
    GLOW = "Skin" "glow" "Skin glow" 0.88, 0.0, 2.0, 0.01,
        "How bright the glowing shell at the skin is.";
    GLOW_THICKNESS = "Skin" "glow_thickness" "Skin glow thickness" 0.005, 0.001, 0.1, 0.001,
        "How thick that shell is, as a share of the dot's radius.";
    GLOW_CLARITY = "Skin" "glow_clarity" "Skin glow clarity" 1.0, 0.0, 1.0, 0.01,
        "How clear the shell is (less is hazier along the edge).";
    BLOOM = "Skin" "bloom" "Edge bloom" 0.0, 0.0, 1.0, 0.01,
        "How much the edge blooms.";
    LAMP = "Light" "lamp" "Lamp" 0.0, 0.0, 100.0, 1.0,
        "How bright the lamp is, % (0 off: the goo shows only its own light).";
    LAMP_DIRECTION = "Light" "lamp_direction" "Direction" 359.0, 0.0, 359.0, 1.0,
        "Where the lamp stands round the dot, degrees.";
    LAMP_HEIGHT = "Light" "lamp_height" "Height" 13.0, 0.0, 90.0, 1.0,
        "How high the lamp stands, degrees.";
    AMBIENT = "Light" "ambient" "Room light" 0.0, 0.0, 100.0, 1.0,
        "How much light the room gives, %.";
    REFLECT = "Light" "reflect" "Metal" 1.0, 0.0, 1.0, 0.01,
        "How metallic its reflections are (needs Lamp).";
    FLAKE_REFLECT = "Light" "flake_reflect" "Sparkle mirror" 1.0, 0.0, 1.0, 0.01,
        "How much the sparkles mirror the lamp (needs Lamp).";
    SHAPE = "Shape" "shape" "Shape" 3.0, 0.0, 3.0, 1.0,
        "Circle, rounded square, pill, or Oryx's input as it opens (680 × 56 px, corners 28 px: Size leaves it as it is).";
    ZOOM = "Shape" "zoom" "Zoom" 1.0, 1.0, 8.0, 1.0,
        "Blows up the finished picture, each pixel a square this many across, as a photo editor zooms: the liquid, its grid and the picture stay at real size.";
    POOL = "Shape" "pool" "Size" 0.55, 0.2, 1.0, 0.01,
        "How much of the page the shape fills.";
    CARRY = "Moving" "carry" "Slosh when moved" 1.5, 0.0, 3.0, 0.01,
        "How hard moving the shape sloshes the liquid (Oryx's setting, 150%).";
    MOVE_SWIRLS = "Moving" "move_swirls" "Swirls when moved" 0.0, 0.0, 3.0, 0.01,
        "Random swirls all through the liquid while it moves (Oryx's first liquid's way).";
    SHAKE = "Moving" "shake" "Snap kick" 1.0, 0.0, 3.0, 0.01,
        "How hard letting go throws the liquid, as a tab switch does in Oryx.";
    SNAP_HZ = "Moving" "snap_hz" "Snap-back speed" 3.0, 0.5, 10.0, 0.1,
        "How fast the shape springs back when you let go, swings a second.";
    SNAP_BOUNCE = "Moving" "snap_bounce" "Snap-back bounce" 0.35, 0.0, 0.9, 0.01,
        "How much it overshoots and wobbles on the way back (0 none).";
    STIRRED = "Moving" "stirred" "Kept stirred" 0.0, 0.0, 1.0, 0.01,
        "Something keeps the liquid stirred, as Oryx does while an answer is written: it drifts more.";
    STREAM = "Moving" "stream" "Stream strength" 1.0, 0.0, 3.0, 0.01,
        "How hard the right-button stream pushes out of the middle.";
    SURFACE = "Surface" "surface" "Surface pattern" 0.0, 0.0, 7.0, 1.0,
        "Swipely's surface relief: 0 none, 1 ripples, 2 frosted, 3 hammered, 4 cells, 5 caustics, 6 flow, 7 bubbles.";
    SURFACE_STRENGTH = "Surface" "surface_strength" "Surface strength" 0.5, 0.0, 1.0, 0.01,
        "How deep the pattern is (swipely's 50%).";
    SURFACE_SIZE = "Surface" "surface_size" "Surface size" 1.0, 0.25, 3.0, 0.01,
        "How big the pattern is, in ripples.";
    SURFACE_FINGER = "Surface" "surface_finger" "Rings under the stream" 1.0, 0.0, 1.0, 1.0,
        "The pattern rings out where the right button presses, as under swipely's finger (1 on).";
    TEXT_SIZE = "Text" "text_size" "Text size" 20.0, 10.0, 90.0, 1.0,
        "How big the letters in the shape are, px (smaller when they wouldn't fit).";
    TYPING = "Text" "typing" "Typing push" 1.0, 0.0, 3.0, 0.01,
        "How hard each typed character pushes the liquid at the caret and swirls it (Oryx's, 1 as made).";
    SHALLOW = "Text" "shallow" "Text depth" 0.4, 0.0, 1.0, 0.01,
        "How deep the water is round the text, of its full depth: 1 unchanged, 0 none (the water keeps out of the text's zone, its edges soft). Thin water rubs hard on the floor, so the less there is the more the flow goes round (Oryx's default 40 %).";
    SHALLOW_MARGIN = "Text" "shallow_margin" "Margin" 6.0, 0.0, 40.0, 1.0,
        "How far round the text the shallows reach, px, easing back to full depth across it.";
    SHALLOW_DRAG = "Text" "shallow_drag" "Drag" 0.5, 0.0, 1.0, 0.01,
        "How hard the thin water over the letters rubs on them, so the flow slows there and curls round them.";
    SHALLOW_SOFT = "Text" "shallow_soft" "Edge softness" 0.3, 0.0, 1.0, 0.01,
        "How gently the water deepens from the text's depth to the liquid's across the margin: 0 a hard step at the margin's end, 1 easing all the way from the text out.";
    SHALLOW_RISE = "Text" "shallow_rise" "Rise time" 0.15, 0.0, 1.0, 0.01,
        "How long a new letter takes to push the water away, seconds.";
}

impl S {
    pub fn of(i: usize) -> Option<S> {
        (i < SETTINGS.len()).then(|| {
            // SAFETY: S is repr(usize) with one variant per SETTINGS entry, in order.
            unsafe { std::mem::transmute::<usize, S>(i) }
        })
    }
}

/// Goo lab's own controls, not the goo's: no app profile holds them.
pub const LAB_ONLY: [&str; 7] = [
    "shape",
    "zoom",
    "pool",
    "snap_hz",
    "snap_bounce",
    "stream",
    "text_size",
];

/// Whether setting `name` is one of Goo lab's own controls ([`LAB_ONLY`]).
pub fn lab_only(name: &str) -> bool {
    LAB_ONLY.contains(&name)
}

/// Settings whose slider runs evenly over the value's logarithm (they span decades).
const LOG: [&str; 2] = ["nu", "gravity"];

/// Whether setting `name`'s slider runs over its logarithm.
pub fn log_scale(name: &str) -> bool {
    LOG.contains(&name)
}

/// Every setting as JSON: a list of {group, name, label, default, min, max, step, about, log
/// (its slider runs over its logarithm)}.
pub fn json() -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let items: Vec<String> = SETTINGS
        .iter()
        .map(|s| {
            format!(
                "{{\"group\":\"{}\",\"name\":\"{}\",\"label\":\"{}\",\"default\":{},\"min\":{},\"max\":{},\"step\":{},\"about\":\"{}\",\"log\":{}{}}}",
                esc(s.group),
                esc(s.name),
                esc(s.label),
                s.default,
                s.min,
                s.max,
                s.step,
                esc(s.about),
                log_scale(s.name),
                if s.name == "shape" { ",\"options\":[\"Circle\",\"Square\",\"Pill\",\"Oryx\"]" } else { "" }
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Whether setting `i` does anything with the settings `vals`, wherever the liquid runs: what
/// only shows in the lamp's light is hidden while the lamp is off, and a surface pattern's
/// strength, size and rings while there's no pattern.
pub fn shown(i: usize, vals: &[f32]) -> bool {
    let lamp = vals[S::LAMP as usize] > 0.0;
    let pattern = vals[S::SURFACE as usize].round() > 0.0;
    match SETTINGS[i].name {
        "lamp_direction" | "lamp_height" | "reflect" | "flake_reflect" | "clear_thin" => lamp,
        "surface_strength" | "surface_size" | "surface_finger" => pattern,
        _ => true,
    }
}
