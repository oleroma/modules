//! The playground's settings: what the sliders change. Each is one of the apps' own settings (as
//! oryx-win's `Physics` and `Gel` have them, with their defaults: Olex's swipely settings of
//! 2026-11-30), so a value found here means the same there. The engine's hidden numbers (tune.json)
//! are listed by the engine itself (`engine::tune::knobs_json`), not here.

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
    DENSITY = "Liquid" "density" "Density" 1.37, 0.5, 3.0, 0.01,
        "How heavy the liquid is, times water's.";
    VISCOSITY = "Liquid" "viscosity" "Viscosity" -35.0, -100.0, 100.0, 1.0,
        "How thick it is, in log steps: 0 water, 100 honey, below 0 thinner than water.";
    FLOW = "Liquid" "flow" "Flow index" 2.0, 0.5, 2.0, 0.01,
        "1 plain; more thickens when stirred hard, less thins.";
    TEMPERATURE = "Liquid" "temperature" "Temperature" 100.0, 0.0, 100.0, 1.0,
        "How warm it is, °C: warmer is thinner.";
    EDDIES = "Liquid" "eddies" "Eddies" 2.0, 0.0, 2.0, 0.01,
        "How much of the swirling its density and thinness give it.";
    SLIP = "Liquid" "slip" "Slip" 1.0, 0.0, 1.0, 0.01,
        "How freely it slides against the edge.";
    COMPRESS = "Liquid" "compress" "Squeeze" 1.0, 0.0, 1.0, 0.01,
        "How soft it is to squeeze: lets it heap up and fall back.";
    SEE_THROUGH = "Liquid" "see_through" "See-through where thin" 1.0, 0.0, 1.0, 0.01,
        "How much of the water's thickness is its own depth.";
    EDGE_SOFT = "Liquid" "edge_soft" "Soft swirls" 1.0, 0.0, 1.0, 0.01,
        "How softly fast swirls ease into what the picture shows (0: hard-edged patches).";
    DETAIL = "Liquid" "detail" "Detail" 40.0, 16.0, 80.0, 1.0,
        "The liquid's grid cells across one dot (2 ripples): finer is sharper and costs more.";
    RATE = "Liquid" "rate" "Steps a second" 120.0, 30.0, 240.0, 1.0,
        "How many times a second the liquid moves on.";
    SPARKLES = "Sparkles" "sparkles" "Brightness" 1.4, 0.0, 3.0, 0.01,
        "How bright the sparkles are.";
    SPARKLE_COUNT = "Sparkles" "sparkle_count" "How many" 2500.0, 0.0, 8000.0, 50.0,
        "How many sparkles ride the liquid.";
    SPARKLE_SIZE = "Sparkles" "sparkle_size" "Size" 1.21, 0.3, 3.0, 0.01,
        "How big each sparkle is.";
    TWINKLE = "Sparkles" "twinkle" "Twinkle" 1.0, 0.0, 1.0, 0.01,
        "How far the liquid tumbles each flake from lying flat.";
    FLAKE_GLOSS = "Sparkles" "flake_gloss" "Gloss" 0.72, 0.0, 1.0, 0.01,
        "How glossy the flakes are.";
    FLAKE_REFLECT = "Sparkles" "flake_reflect" "Mirror" 1.0, 0.0, 1.0, 0.01,
        "How much they mirror the light.";
    FLAKE_GLOW = "Sparkles" "flake_glow" "Glow" 3.0, 0.0, 6.0, 0.01,
        "How much light they give off themselves.";
    LIQUID_HUE = "Ink" "liquid_hue" "Liquid hue" 303.2, 0.0, 360.0, 1.0,
        "The water's own colour, degrees round the colour wheel (Oryx's pink 303; swipely: each item's colour).";
    LIQUID_SATURATION = "Ink" "liquid_saturation" "Liquid saturation" 0.584, 0.0, 1.0, 0.01,
        "How strong the water's own colour is (Oryx's pink 0.58; 0 white).";
    INK_HUE = "Ink" "ink_hue" "Ink hue" -1.0, -1.0, 360.0, 1.0,
        "The colour each pour takes, degrees (as a swipely item's own ink); -1 a new colour every pour.";
    INK_POUR = "Ink" "ink_pour" "Pour" 1.0, 0.0, 2.0, 0.01,
        "How fast a new colour pours in where you tap.";
    INK_SPREAD = "Ink" "ink_spread" "Spread" 1.0, 0.0, 3.0, 0.01,
        "How fast the ink blurs into the liquid round it.";
    INK_SATURATION = "Ink" "ink_saturation" "Saturation" 0.93, 0.0, 2.0, 0.01,
        "How vivid the ink is.";
    LIQUID_GLOW = "Look" "liquid_glow" "Liquid glow" 1.29, 0.0, 3.0, 0.01,
        "How much the liquid glows from inside.";
    FLOW_GLOW = "Look" "flow_glow" "Flow glow" 3.0, 0.0, 6.0, 0.01,
        "How much faster-moving liquid glows brighter.";
    FLOW_CLEAR = "Look" "flow_clear" "Flow clearness" -1.0, -1.0, 1.0, 0.01,
        "How moving liquid changes its colour's thickness (-1 thicker, 1 clearer).";
    CLEAR_THIN = "Look" "clear_thin" "Clear where thin" 3.0, 0.0, 3.0, 0.01,
        "How see-through the gel is where it is thin.";
    CLOUD = "Look" "cloud" "Milky" 0.0, 0.0, 1.0, 0.01,
        "How milky the gel is.";
    GLOSS = "Look" "gloss" "Gloss" 0.0, 0.0, 1.0, 0.01,
        "How glossy the gel's skin is.";
    REFLECT = "Look" "reflect" "Metal" 1.0, 0.0, 1.0, 0.01,
        "How metallic its reflections are.";
    SKIN_TIGHT = "Look" "skin_tight" "Skin tightness" 0.5, 0.0, 1.0, 0.01,
        "How tight the membrane over the gel is.";
    FULLNESS = "Look" "fullness" "Fullness" 1.0, 0.0, 1.0, 0.01,
        "How full the gel's dome is.";
    GLOW = "Look" "glow" "Skin glow" 0.88, 0.0, 2.0, 0.01,
        "How bright the glowing shell at the skin is.";
    GLOW_THICKNESS = "Look" "glow_thickness" "Skin glow thickness" 0.005, 0.001, 0.1, 0.001,
        "How thick that shell is, as a share of the dot's radius.";
    GLOW_CLARITY = "Look" "glow_clarity" "Skin glow clarity" 1.0, 0.0, 1.0, 0.01,
        "How clear the shell is (less is hazier along the edge).";
    EDGE_FOCUS = "Look" "edge_focus" "Edge focus" 3.37, 0.0, 4.0, 0.01,
        "How tightly the glow hugs the edge.";
    BLOOM = "Look" "bloom" "Edge bloom" 0.0, 0.0, 1.0, 0.01,
        "How much the edge blooms.";
    LAMP = "Lamp" "lamp" "Lamp" 0.0, 0.0, 100.0, 1.0,
        "How bright the lamp is, % (0 off: the goo shows only its own light).";
    LAMP_DIRECTION = "Lamp" "lamp_direction" "Direction" 359.0, 0.0, 359.0, 1.0,
        "Where the lamp stands round the dot, degrees.";
    LAMP_HEIGHT = "Lamp" "lamp_height" "Height" 13.0, 0.0, 90.0, 1.0,
        "How high the lamp stands, degrees.";
    AMBIENT = "Lamp" "ambient" "Room light" 0.0, 0.0, 100.0, 1.0,
        "How much light the room gives, %.";
    SHAPE = "Shape" "shape" "Shape" 3.0, 0.0, 3.0, 1.0,
        "Circle, rounded square, pill, or Oryx's input as it opens (680 × 56 px, corners 28 px: Size leaves it as it is).";
    ZOOM = "Shape" "zoom" "Zoom" 1.0, 1.0, 8.0, 1.0,
        "Blows up the finished picture, each pixel a square this many across, as a photo editor zooms: the liquid, its grid and the picture stay at real size.";
    POOL = "Shape" "pool" "Size" 0.55, 0.2, 1.0, 0.01,
        "How much of the page the shape fills.";
    RIPPLE = "Shape" "ripple" "Ripple size" 14.0, 6.0, 200.0, 1.0,
        "The engine's unit of length, px: how big the ripples, eddies and sparkles are (the radius of the swipely dot they'd fit). Oryx's 14. As big as a circle: swipely's dot.";
    FULL_DETAIL = "Shape" "full_detail" "Full detail up to" 200.0, 60.0, 800.0, 10.0,
        "A shape bigger than a square this many px across gets coarser cells, so it costs no more (Oryx's setting).";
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
        "How big the pattern is, in ripples; the slosh moves it a surface this big at a time.";
    SURFACE_FINGER = "Surface" "surface_finger" "Rings under the stream" 1.0, 0.0, 1.0, 1.0,
        "The pattern rings out where the right button presses, as under swipely's finger (1 on).";
    TEXT_SIZE = "Text" "text_size" "Text size" 20.0, 10.0, 90.0, 1.0,
        "How big the letters in the shape are, px (smaller when they wouldn't fit).";
    TYPING = "Text" "typing" "Typing push" 1.0, 0.0, 3.0, 0.01,
        "How hard each typed character pushes the liquid at the caret and swirls it (Oryx's, 1 as made).";
    SHALLOW = "Text" "shallow" "Shallows" 0.4, 0.0, 1.0, 0.01,
        "How deep the water stays over the letters: 1 off (full depth), 0 as thin as it gets (Oryx's default 40 %).";
    SHALLOW_DRAG = "Text" "shallow_drag" "Drag" 0.5, 0.0, 1.0, 0.01,
        "How hard the thin water over the letters rubs on them, so the flow slows there and curls round them.";
    SHALLOW_SOFT = "Text" "shallow_soft" "Softness" 0.3, 0.0, 1.0, 0.01,
        "How blurred the shallows' edges are for the liquid.";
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

/// Every setting as JSON: a list of {group, name, label, default, min, max, step, about}.
pub fn json() -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let items: Vec<String> = SETTINGS
        .iter()
        .map(|s| {
            format!(
                "{{\"group\":\"{}\",\"name\":\"{}\",\"label\":\"{}\",\"default\":{},\"min\":{},\"max\":{},\"step\":{},\"about\":\"{}\"{}}}",
                esc(s.group),
                esc(s.name),
                esc(s.label),
                s.default,
                s.min,
                s.max,
                s.step,
                esc(s.about),
                if s.name == "shape" { ",\"options\":[\"Circle\",\"Square\",\"Pill\",\"Oryx\"]" } else { "" }
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}
