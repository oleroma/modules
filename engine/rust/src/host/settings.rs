//! The playground's settings: what the sliders change. Each is one of the apps' own settings (as
//! oryx-win's `Physics` and `Gel` have them, with their defaults: Olex's swipely settings of
//! 2026-11-30), so a value found here means the same there. The engine's hidden numbers (tune.json)
//! are listed by the engine itself (`engine::tune::knobs_json`), not here.
//!
//! The liquid runs on the processor (as the apps run it today) or on the graphics chip
//! (`engine::gpu::liquid`, the physically based one), and both read the same settings, each
//! a real quantity, none doing what another does: the level's
//! Cell size (Performance), and the liquid's Viscosity, Flow index, Layer depth and Gravity. So the same settings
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
    ($( $id:ident = $group:literal $name:literal $label:literal $def:expr, $lo:expr, $hi:expr, $step:expr, $about:expr; )*) => {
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

/// What each setting's own music control says: what it follows, and by how much.
const FOLLOWS_ABOUT: &str = "What in the music moves the setting above it: how loud it all is, or its lows (kick drum, bass), mids (voices, chords) or highs (cymbals, hats) alone. None: the music leaves it.";
const BY_ABOUT: &str = "How far the music moves it: at a full beat the setting is times 1 and this much more (1 doubles it), or below 0 divided by as much (-1 halves it). In silence it is as set; a setting at 0 stays at 0.";

settings! {
    NU = "Liquid" "nu" "Viscosity" 0.012, 0.005, 5000.0, 0.0,
        "How thick the liquid is, mm² a second: water 1, olive oil 90, honey a few thousand; below 1 thinner than water. A thick liquid's eddies die sooner (one a millimetre wide lasts a tenth of a second in water, seconds only in a liquid a hundred times thinner) and the glass under it holds it harder.";
    NU_FOLLOWS = "Liquid" "nu_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    NU_BY = "Liquid" "nu_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    FLOW = "Liquid" "flow" "Flow index" 2.0, 0.5, 2.0, 0.01,
        "1 plain (as water or oil); more thickens when stirred hard (as wet starch), less thins (as paint).";
    DEPTH = "Liquid" "depth" "Layer depth" 1.5, 0.2, 30.0, 0.1,
        "How deep the liquid is at rest, mm: the glass under it slows a thin layer (by 3 × viscosity / depth², and a liquid that thickens when stirred the harder the faster it slides), and its own eddies are as big as it is deep (Turbulence). A gas has no layer under it.";
    COMPRESSIBLE = "Liquid" "compressible" "Compressible" 1.0, 0.0, 1.0, 1.0,
        "Whether the fluid can be squeezed. On: it piles up and thins out in waves as fast as Wave speed says. Off: it never piles up, whatever Wave speed says, and only flows and swirls (the same as Wave speed at its last stop).";
    WAVE = "Liquid" "wave" "Wave speed" 6.64, 2.0, 500.0, 0.0,
        "How fast its pressure waves run, mm a second. Slow: the fluid piles up where the flow gathers it, opens holes and sloshes. Fast: it pushes back at once and stays level. Oryx's liquid runs at 6.6, Swipely's at 21, a real layer 1.5 mm deep at √(g × depth) = 121. The slider's last stop is incompressible (endlessly fast waves): it never piles up. Past 120 the two look nearly alike.";
    TURBULENCE = "Liquid" "turbulence" "Turbulence" 1.0, 0.0, 5.0, 0.01,
        "How hard the layer's own 3D eddies (as big as it is deep) break its flow up, so big swirls fray instead of living on: 1 is real physics (the textbook model, Elder's), 0 a purely 2D flow, more is a cheat.";
    TURBULENCE_FOLLOWS = "Liquid" "turbulence_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    TURBULENCE_BY = "Liquid" "turbulence_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACKSCATTER = "Liquid" "backscatter" "Backscatter" 0.3, 0.0, 2.0, 0.01,
        "How much of what Turbulence takes comes back as small swirls where the flow tears, so it stays lively: a model (stochastic backscatter), real turbulence gives some back, how much is a guess; 0 none, 1 all it took, more a cheat. The swirls are as wide as the layer is deep (Layer depth), as a layer's own eddies are, but at least 3 cells, the finest the grid can turn.";
    BACKSCATTER_FOLLOWS = "Liquid" "backscatter_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACKSCATTER_BY = "Liquid" "backscatter_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    DRAG = "Liquid" "drag" "Drag" 0.0, 0.0, 10.0, 0.01,
        "How fast the flow slows by itself besides what its floor takes, a second (0 none): as air or a gas slows.";
    DRAG_FOLLOWS = "Liquid" "drag_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    DRAG_BY = "Liquid" "drag_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    SWIRL = "Liquid" "swirl" "Swirl" 0.0, 0.0, 8.0, 0.01,
        "How hard the flow's own whirls are kept spinning (vorticity confinement: a cheat that puts back the curl the grid smears out), so it rolls into lasting curls; 0 none.";
    SWIRL_FOLLOWS = "Liquid" "swirl_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    SWIRL_BY = "Liquid" "swirl_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    SWIRL_SIZE = "Liquid" "swirl_size" "Swirl size" 0.29, 0.29, 20.0, 0.01,
        "How wide the whirls Swirl keeps spinning are, mm: a size, so a smaller Cell size draws the same whirls sharper. (A grid can't hold a whirl smaller than a cell: on cells bigger than this they are a cell wide.)";
    SWIRL_ENERGY = "Liquid" "swirl_energy" "Swirl energy" 1.0, 0.0, 1.0, 0.01,
        "How much of the energy the flow's drag and viscosity take Swirl may put back, 0 to 1.";
    FLOW_SPEED = "Gas" "flow_speed" "Flow speed" 100.0, 5.0, 100.0, 1.0,
        "How fast a gas's time runs, %: below 100 it is in slow motion. It takes the same shapes, but its jets blow, it drifts, curls and fades that much slower, as smoke hanging in still air (no thicker: Viscosity stops the curls instead). The solid in it moves and turns as fast as ever.";
    FLOW_SPEED_FOLLOWS = "Gas" "flow_speed_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    FLOW_SPEED_BY = "Gas" "flow_speed_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    RISE = "Rise" "rise" "Rise" 0.0, -250.0, 250.0, 1.0,
        "How hard the fluid is pulled along the screen, mm a second² for each unit of it (below 0 the other way): smoke rising in air, or a liquid sliding as its glass tilts (with Rise across and down following the phone's gravity); round a ring, outward.";
    RISE_FOLLOWS = "Rise" "rise_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    RISE_BY = "Rise" "rise_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    RISE_X = "Rise" "rise_x" "Rise across" 0.0, -1.0, 1.0, 0.01,
        "Which way it is pulled, across the screen (with Rise down; both 0: up the grid).";
    RISE_Y = "Rise" "rise_y" "Rise down" 0.0, -1.0, 1.0, 0.01,
        "Which way it is pulled, down the screen (with Rise across).";
    GRIP = "Solid" "grip" "Grip" 0.0, 0.0, 20.0, 0.01,
        "How fast flow along a solid's edge slows to the solid's own motion, a second (0 it slides freely): a record in a gas, a liquid's vessel walls.";
    GRIP_FOLLOWS = "Solid" "grip_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    GRIP_BY = "Solid" "grip_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    CLING = "Solid" "cling" "Cling" 0.0, 0.0, 60.0, 0.1,
        "How fast what it carries settles toward the solid, mm a second at its edge (as fog settles), gathering in a layer round it.";
    CLING_FOLLOWS = "Solid" "cling_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    CLING_BY = "Solid" "cling_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    SPIN = "Solid" "spin" "Spin" 0.0, -360.0, 360.0, 1.0,
        "How fast the solid spins, degrees a second (above 0 clockwise), dragging the fluid round by Grip: a record in its gas, a liquid's vessel turning round its middle.";
    JETS = "Jets" "jet_count" "Jets at once" 0.0, 0.0, 120.0, 1.0,
        "How many jets blow at the same time out of the edge of the solid in the gas (a record's rim); 0 none. The music's notes blow more of them (Jets from notes).";
    JET_RANDOM_COUNT = "Jets" "jet_random_count" "Random number" 0.0, 0.0, 100.0, 1.0,
        "How far the number of jets wanders by chance, %: at 100 from none to twice as many, with as many on average. It takes about a jet's life to change.";
    JETS_FOLLOWS = "Jets" "jet_count_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JETS_BY = "Jets" "jet_count_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_POWER = "Jets" "jet_power" "Strength" 50.0, 0.0, 400.0, 1.0,
        "How hard each jet pushes the gas out, %.";
    JET_RANDOM_POWER = "Jets" "jet_random_power" "Random strength" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in strength, %: at 100 most are weaker than Strength and a few up to four times as strong.";
    JET_POWER_FOLLOWS = "Jets" "jet_power_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_POWER_BY = "Jets" "jet_power_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_GAS = "Jets" "jet_gas" "Gas" 50.0, 0.0, 200.0, 1.0,
        "How much gas each jet carries, %. How hard it blows stays as it is.";
    JET_RANDOM_GAS = "Jets" "jet_random_gas" "Random gas" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in how much gas they carry, %: at 100 most carry less than Gas and a few up to four times as much.";
    JET_GAS_FOLLOWS = "Jets" "jet_gas_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_GAS_BY = "Jets" "jet_gas_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_WIDTH = "Jets" "jet_width" "Width" 7.0, 2.0, 60.0, 0.5,
        "How much of the edge each jet takes, degrees (all the way round is 360).";
    JET_RANDOM_WIDTH = "Jets" "jet_random_width" "Random width" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets are in width, %: at 100 from a tenth to nearly twice Width.";
    JET_WIDTH_FOLLOWS = "Jets" "jet_width_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_WIDTH_BY = "Jets" "jet_width_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_THIN_FASTER = "Jets" "jet_thin_faster" "Thinner is faster" 0.0, 0.0, 100.0, 1.0,
        "How much faster a jet thinner than Width comes out, and a thicker one slower, as water from a narrower nozzle, %: 0 all as fast, 50 every jet has the same thrust, 100 every jet has the same flow, so one half as wide is twice as fast.";
    JET_STRANDS = "Jets" "jet_strands" "Strands" 1.0, 1.0, 6.0, 1.0,
        "How many strands each jet comes out in, side by side within its width. A strand is never thinner than 1.5 degrees.";
    JET_HAZE = "Jets" "jet_haze" "Gas between the jets" 5.0, 0.0, 50.0, 1.0,
        "Gas that seeps from the whole edge without being blown, %.";
    JET_HAZE_FOLLOWS = "Jets" "jet_haze_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_HAZE_BY = "Jets" "jet_haze_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_DICE = "Jets" "jet_dice" "Dice" 1.0, 1.0, 99.0, 1.0,
        "Another number throws the dice of everything random about the jets again: other places and strengths, just as random.";
    JET_LIFE = "Jet life" "jet_life" "Life" 2.0, 0.2, 20.0, 0.1,
        "How long a jet blows before it dies and the next one starts, seconds. At the last stop the jets never die. A note's jet lives as long as the note.";
    JET_RANDOM_LIFE = "Jet life" "jet_random_life" "Random life" 0.0, 0.0, 100.0, 1.0,
        "How unlike the jets' lives are in length, %: at 100 from a tenth to nearly twice Life.";
    JET_LIFE_FOLLOWS = "Jet life" "jet_life_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_LIFE_BY = "Jet life" "jet_life_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_RISE = "Jet life" "jet_rise" "Swell" 30.0, 0.0, 50.0, 1.0,
        "How much of its life a jet takes to reach full strength, %: 0 bursts out at once.";
    JET_FALL = "Jet life" "jet_fall" "Die away" 50.0, 0.0, 50.0, 1.0,
        "How much of its life a jet takes to fade out at the end, %: 0 stops at once.";
    JET_WAVES = "Jet life" "jet_waves" "Firing waves" 0.0, -8.0, 8.0, 1.0,
        "The order jets start in. 0: all together. 1: one after another, once round clockwise in one life. 3: at three places at a time. Below 0: anticlockwise.";
    JET_RANDOM_START = "Jet life" "jet_random_start" "Random start" 0.0, 0.0, 100.0, 1.0,
        "When a new jet starts, %: 0 in the order Firing waves sets, 100 at any moment, now several at once and now none for a while.";
    JET_TRAVEL = "Jet place and direction" "jet_travel" "Travel" 0.0, -60.0, 60.0, 1.0,
        "How fast the jets move along the edge while they blow, turns a minute (below 0: anticlockwise). At the solid's own speed they turn with it.";
    JET_RANDOM_PLACE = "Jet place and direction" "jet_random_place" "Random place" 0.0, 0.0, 100.0, 1.0,
        "Where a new jet starts, %: 0 evenly spaced, 100 anywhere on the edge. A note's jet starts anywhere.";
    JET_TRAVEL_FOLLOWS = "Jet place and direction" "jet_travel_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_TRAVEL_BY = "Jet place and direction" "jet_travel_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_LEAN = "Jet place and direction" "jet_lean" "Lean" 0.0, -80.0, 80.0, 1.0,
        "Which way the jets point, degrees from straight out (above 0: clockwise).";
    JET_RANDOM_LEAN = "Jet place and direction" "jet_random_lean" "Random lean" 0.0, 0.0, 80.0, 1.0,
        "How far a jet may point to either side of Lean, degrees.";
    JET_LEAN_FOLLOWS = "Jet place and direction" "jet_lean_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_LEAN_BY = "Jet place and direction" "jet_lean_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_SWAY = "Jet place and direction" "jet_sway" "Sway" 15.0, 0.0, 80.0, 1.0,
        "How far each jet swings to each side, degrees.";
    JET_SWAY_FOLLOWS = "Jet place and direction" "jet_sway_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    JET_SWAY_BY = "Jet place and direction" "jet_sway_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    JET_SWAY_TIME = "Jet place and direction" "jet_sway_time" "Sway time" 2.0, 0.2, 20.0, 0.1,
        "How long one swing there and back takes, seconds.";
    JET_SWAY_OFFSET = "Jet place and direction" "jet_sway_offset" "Sway offset" 0.0, 0.0, 180.0, 1.0,
        "How far each jet's swing is behind its neighbour's, degrees of a swing: 0 all swing together, 180 neighbours swing opposite ways. Rounded so that it closes all the way round.";
    JET_RANDOM_SWAY = "Jet place and direction" "jet_random_sway" "Random offset" 0.0, 0.0, 100.0, 1.0,
        "How far out of step the jets swing, %: 0 as Sway offset sets, 100 each on its own.";
    NOTE_LOWS = "Jets from notes" "note_lows" "Lows" 0.0, 0.0, 1000.0, 5.0,
        "Each low note and hit in the music (kick drum, bass) opens a jet of its own somewhere on the edge, which blows as hard as that sound is loud at that moment and closes when it ends: how hard at its loudest, % of Strength, and with as much more gas; 0 none. In all else it is a jet as the others are.";
    NOTE_LOWS_WIDTH = "Jets from notes" "note_lows_width" "Lows width" 270.0, 10.0, 1000.0, 5.0,
        "How wide the lows' jets are, % of Width. Pitches between lows, mids and highs are as wide as they are high.";
    NOTE_LOWS_JETS = "Jets from notes" "note_lows_jets" "Lows jets" 1.0, 1.0, 12.0, 1.0,
        "The most jets one low sound blows: each sound throws the dice for a number from 1 to this. Each jet is as hard as one alone, starts somewhere of its own, and has its own throw of every Random slider (lean, strength, gas, width, swing).";
    NOTE_MIDS = "Jets from notes" "note_mids" "Mids" 0.0, 0.0, 1000.0, 5.0,
        "The same for the mids (voices, chords, snare): how hard their jets blow, % of Strength; 0 none.";
    NOTE_MIDS_WIDTH = "Jets from notes" "note_mids_width" "Mids width" 100.0, 10.0, 1000.0, 5.0,
        "How wide the mids' jets are, % of Width.";
    NOTE_MIDS_JETS = "Jets from notes" "note_mids_jets" "Mids jets" 1.0, 1.0, 12.0, 1.0,
        "The most jets one sound among the mids blows, a number by chance from 1 to this.";
    NOTE_HIGHS = "Jets from notes" "note_highs" "Highs" 0.0, 0.0, 1000.0, 5.0,
        "The same for the highs (cymbals, hats): how hard their jets blow, % of Strength; 0 none.";
    NOTE_HIGHS_WIDTH = "Jets from notes" "note_highs_width" "Highs width" 35.0, 10.0, 1000.0, 5.0,
        "How wide the highs' jets are, % of Width.";
    NOTE_HIGHS_JETS = "Jets from notes" "note_highs_jets" "Highs jets" 1.0, 1.0, 12.0, 1.0,
        "The most jets one high sound blows, a number by chance from 1 to this.";
    NOTE_APART = "Jets from notes" "note_apart" "Keep apart" 60.0, 0.0, 100.0, 5.0,
        "How far from the jets that blow (or did a moment ago) a note's jet opens, %: 0 anywhere by chance, 100 always where it is furthest from them all, between them by chance among the places that are clear enough.";
    NOTE_ROOM = "Jets from notes" "note_room" "Room in sight" 0.0, 0.0, 50.0, 0.5,
        "A note's jet counts as in sight where at least this much of the gas in front of it is on the screen, mm. Each sound's first jet opens in sight, and of its others as many as that part of the edge has when all of it shows. 0: anywhere on the edge, seen or not.";
    NOTE_FALL = "Jets from notes" "note_fall" "Die away after a note" 0.12, 0.02, 2.0, 0.01,
        "How long a note's jet takes to die away after its sound has ended, seconds.";
    NOTE_LOUD = "Track volume" "note_loud" "Louder is stronger" 100.0, 0.0, 200.0, 5.0,
        "How much harder the jet of a note that is loud in the track blows than a quiet one's, %: 100 as much as it is louder, by the loudest of its kind lately; 0 all alike; more, and the quiet ones blow hardly at all. How loud the phone or computer plays doesn't matter here.";
    NOTE_LOUD_GAS = "Track volume" "note_loud_gas" "Louder has more gas" 100.0, 0.0, 200.0, 5.0,
        "How much more gas a loud note's jet carries than a quiet one's, %: 0 all alike; 100 as much as it is louder.";
    NOTE_LOUD_WIDTH = "Track volume" "note_loud_width" "Louder is wider" 0.0, 0.0, 200.0, 5.0,
        "How much wider a loud note's jet is than a quiet one's, %: 0 all alike; 100 as much as it is louder. The loudest have the widths of Jets from notes, the others less.";
    DEVICE_VOLUME = "Device volume" "device_volume" "Device volume drives" 0.0, 0.0, 1.0, 1.0,
        "Whether how far up the phone's or computer's volume is moves the jets, all of them, as the sliders below say. Off, it moves none of them. At volume 0 an app on a phone hears no music, so no note blows a jet either way.";
    DEVICE_POWER = "Device volume" "device_power" "Stronger" 100.0, 0.0, 300.0, 5.0,
        "How much harder the jets blow with the volume all the way up, %: 100 twice as hard; halfway up, by half of this.";
    DEVICE_GAS = "Device volume" "device_gas" "More gas" 100.0, 0.0, 300.0, 5.0,
        "How much more gas the jets carry with the volume all the way up, %.";
    DEVICE_WIDTH = "Device volume" "device_width" "Wider" 0.0, 0.0, 300.0, 5.0,
        "How much wider the jets are with the volume all the way up, %.";
    LOWS_TO = "Listening" "lows_to" "Lows up to" 200.0, 60.0, 500.0, 5.0,
        "Sounds below this pitch are lows, Hz, for everything that follows the music.";
    HIGHS_FROM = "Listening" "highs_from" "Highs from" 3000.0, 1000.0, 8000.0, 50.0,
        "Sounds above this pitch are highs, Hz, for everything that follows the music.";
    QUIETEST = "Listening" "quietest" "Quietest heard" -24.0, -60.0, -6.0, 1.0,
        "The quietest sound that counts, dB below the loudest lately.";
    SPARKLES = "Sparkles" "sparkles" "Brightness" 1.4, 0.0, 3.0, 0.01,
        "How bright the sparkles are.";
    SPARKLE_COUNT = "Sparkles" "sparkle_count" "How many" 2500.0, 0.0, 8000.0, 50.0,
        "How many sparkles ride the liquid at a level whose share of them is 1: each level carries its share (Performance).";
    SPARKLE_SIZE = "Sparkles" "sparkle_size" "Size" 1.21, 0.3, 3.0, 0.01,
        "How big each sparkle is.";
    TWINKLE = "Sparkles" "twinkle" "Twinkle" 1.0, 0.0, 1.0, 0.01,
        "How far the liquid tumbles each flake from lying flat.";
    FLAKE_GLOW = "Sparkles" "flake_glow" "Glow" 3.0, 0.0, 6.0, 0.01,
        "How much light they give off themselves.";
    LIQUID_HUE = "Base liquid" "liquid_hue" "Hue" 303.2, 0.0, 360.0, 1.0,
        "The colour of the liquid the shape holds, degrees round the colour wheel (Oryx's pink 303; swipely: each item's colour). The base liquid is a bucket like the others: what you pour takes its place by its share of the water, and what is left of it changes as you change it.";
    LIQUID_SATURATION = "Base liquid" "liquid_saturation" "Vividness" 0.584, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue (Oryx's pink 0.58).";
    LIQUID_BRIGHTNESS = "Base liquid" "liquid_brightness" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    LIQUID_DYE = "Base liquid" "liquid_dye" "Dye" 46.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink (its colour, solid).";
    GLOW_LIQUID = "Base liquid" "glow_liquid" "Glow" 1.29, 0.0, 4.0, 0.01,
        "How much its dye glows: it is fluorescent and gives off light in its colour as much as there is of it (0 none; with Dye 0 there is no dye to glow).";
    B1_HUE = "Bucket 1" "b1_hue" "Hue" 190.0, 0.0, 360.0, 1.0,
        "Bucket 1's colour, degrees round the colour wheel. As made: Plain ink.";
    B1_VIVID = "Bucket 1" "b1_vivid" "Vividness" 0.8, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B1_BRIGHT = "Bucket 1" "b1_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B1_DYE = "Bucket 1" "b1_dye" "Dye" 70.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B1_GLOW = "Bucket 1" "b1_glow" "Glow" 1.3, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B1_RANDOM = "Bucket 1" "b1_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B2_HUE = "Bucket 2" "b2_hue" "Hue" 38.0, 0.0, 360.0, 1.0,
        "Bucket 2's colour, degrees round the colour wheel. As made: Amber ink.";
    B2_VIVID = "Bucket 2" "b2_vivid" "Vividness" 0.9, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B2_BRIGHT = "Bucket 2" "b2_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B2_DYE = "Bucket 2" "b2_dye" "Dye" 85.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B2_GLOW = "Bucket 2" "b2_glow" "Glow" 0.4, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B2_RANDOM = "Bucket 2" "b2_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B3_HUE = "Bucket 3" "b3_hue" "Hue" 110.0, 0.0, 360.0, 1.0,
        "Bucket 3's colour, degrees round the colour wheel. As made: Green ink.";
    B3_VIVID = "Bucket 3" "b3_vivid" "Vividness" 0.75, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B3_BRIGHT = "Bucket 3" "b3_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B3_DYE = "Bucket 3" "b3_dye" "Dye" 55.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B3_GLOW = "Bucket 3" "b3_glow" "Glow" 2.2, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B3_RANDOM = "Bucket 3" "b3_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B4_HUE = "Bucket 4" "b4_hue" "Hue" 280.0, 0.0, 360.0, 1.0,
        "Bucket 4's colour, degrees round the colour wheel. As made: Violet ink.";
    B4_VIVID = "Bucket 4" "b4_vivid" "Vividness" 0.6, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B4_BRIGHT = "Bucket 4" "b4_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B4_DYE = "Bucket 4" "b4_dye" "Dye" 40.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B4_GLOW = "Bucket 4" "b4_glow" "Glow" 1.0, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B4_RANDOM = "Bucket 4" "b4_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B5_HUE = "Bucket 5" "b5_hue" "Hue" 0.0, 0.0, 360.0, 1.0,
        "Bucket 5's colour, degrees round the colour wheel. As made: Red ink.";
    B5_VIVID = "Bucket 5" "b5_vivid" "Vividness" 0.85, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B5_BRIGHT = "Bucket 5" "b5_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B5_DYE = "Bucket 5" "b5_dye" "Dye" 70.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B5_GLOW = "Bucket 5" "b5_glow" "Glow" 0.5, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B5_RANDOM = "Bucket 5" "b5_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B6_HUE = "Bucket 6" "b6_hue" "Hue" 140.0, 0.0, 360.0, 1.0,
        "Bucket 6's colour, degrees round the colour wheel. As made: Green ink.";
    B6_VIVID = "Bucket 6" "b6_vivid" "Vividness" 0.75, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B6_BRIGHT = "Bucket 6" "b6_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B6_DYE = "Bucket 6" "b6_dye" "Dye" 70.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B6_GLOW = "Bucket 6" "b6_glow" "Glow" 0.5, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B6_RANDOM = "Bucket 6" "b6_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B7_HUE = "Bucket 7" "b7_hue" "Hue" 225.0, 0.0, 360.0, 1.0,
        "Bucket 7's colour, degrees round the colour wheel. As made: Blue ink.";
    B7_VIVID = "Bucket 7" "b7_vivid" "Vividness" 0.8, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B7_BRIGHT = "Bucket 7" "b7_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B7_DYE = "Bucket 7" "b7_dye" "Dye" 70.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B7_GLOW = "Bucket 7" "b7_glow" "Glow" 0.5, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B7_RANDOM = "Bucket 7" "b7_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    B8_HUE = "Bucket 8" "b8_hue" "Hue" 55.0, 0.0, 360.0, 1.0,
        "Bucket 8's colour, degrees round the colour wheel. As made: Yellow ink.";
    B8_VIVID = "Bucket 8" "b8_vivid" "Vividness" 0.9, 0.0, 1.0, 0.01,
        "How vivid its colour is: 0 white, 1 the pure hue.";
    B8_BRIGHT = "Bucket 8" "b8_bright" "Brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright its colour is: 1 the colour in full, less darker, 0 black.";
    B8_DYE = "Bucket 8" "b8_dye" "Dye" 70.0, 0.0, 100.0, 1.0,
        "How much dye it holds, %: 0 clear water, 100 full ink.";
    B8_GLOW = "Bucket 8" "b8_glow" "Glow" 0.5, 0.0, 4.0, 0.01,
        "How much its dye glows (fluorescent; 0 none).";
    B8_RANDOM = "Bucket 8" "b8_random" "Random colours" 0.0, 0.0, 1.0, 1.0,
        "On: each pour from it takes a new hue, as far from its last as can be, and keeps the rest of the bucket. Off: its own Hue.";
    BUCKETS = "Pouring" "buckets" "Buckets" 4.0, 1.0, 8.0, 1.0,
        "How many buckets there are (Goo lab adds and takes them away): taking one away turns its liquid in the water back into base liquid.";
    INK_BUCKET = "Pouring" "ink_bucket" "From bucket" 1.0, 1.0, 8.0, 1.0,
        "Which bucket a tap pours from.";
    INK_POUR = "Pouring" "ink_pour" "Pour" 1.0, 0.0, 2.0, 0.01,
        "How fast a pour comes in where you tap.";
    POUR_WIDTH = "Pouring" "pour_width" "Pour width" 7.7, 3.0, 40.0, 0.1,
        "How wide a pour comes in, in cells of the grid (7.7 cells of 1.82 px are 14 px): on the screen it is this many times the level's Cell size.";
    INK_SPREAD = "Pouring" "ink_spread" "Spread" 0.44, 0.0, 5.0, 0.01,
        "How fast what's poured blurs into what's round it, mm² a second.";
    INK_SPREAD_FOLLOWS = "Pouring" "ink_spread_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    INK_SPREAD_BY = "Pouring" "ink_spread_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    INK_FADE = "Pouring" "ink_fade" "Fade" 0.0, 0.0, 60.0, 0.1,
        "How long what's poured takes to turn back into base liquid, seconds (0 never: it only spreads).";
    INK_FADE_FOLLOWS = "Pouring" "ink_fade_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    INK_FADE_BY = "Pouring" "ink_fade_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    COLOUR_MIX = "Pouring" "colour_mix" "Colour mixing" 0.0, 0.0, 10.0, 0.01,
        "How fast the colours a gas carries mix besides its Spread, mm² a second.";
    COVER_COLOUR = "Pouring" "cover_colour" "Cover colour" 0.0, 0.0, 100.0, 1.0,
        "How much of what the jets blow takes the colour of the picture on the solid (a record's cover) under each jet, %: 0 off, the gas is all of its own colour.";
    COVER_DEEPER = "Pouring" "cover_deeper" "Colour from deeper in" 3.0, 0.0, 50.0, 1.0,
        "How far in from the solid's edge that colour is taken, % of the way to its middle: 0 the picture's very edge, more where the edge is all one colour.";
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
        "How tight the membrane over the gel is. It adds to Gel body's Surface tension, as a real skin does.";
    FILM_OPACITY = "Skin" "film_opacity" "Film opacity" 0.0, 0.0, 100.0, 1.0,
        "How solid the skin's own film is, %: it lies under the liquid over the whole shape, so it shows as far as the liquid lets it through, and alone where the liquid is dry. 0 no film, you see straight through; 100 solid.";
    FILM_HUE = "Skin" "film_hue" "Film hue" 303.2, 0.0, 360.0, 1.0,
        "The film's colour, degrees round the colour wheel. No light changes it; reflections and glow lie over it.";
    FILM_SATURATION = "Skin" "film_saturation" "Film vividness" 0.584, 0.0, 1.0, 0.01,
        "How vivid the film's colour is: 0 white (or grey, by Film brightness), 1 the pure hue.";
    FILM_BRIGHTNESS = "Skin" "film_brightness" "Film brightness" 1.0, 0.0, 1.0, 0.01,
        "How bright the film's colour is: 1 in full, less darker, 0 black.";
    IRI_LIGHT = "Thin film" "iri_light" "Film light" 0.0, 0.0, 30.0, 0.1,
        "How bright the room is that a thin film on the skin mirrors, as on a soap bubble or oil on water: 0 no film, 1 white as the page. A real film mirrors only a few percent, so its colours show in a bright room.";
    IRI_THICKNESS = "Thin film" "iri_thickness" "Thickness" 450.0, 0.0, 1500.0, 5.0,
        "How thick the film is, nm: its thickness is its colour. Under 30 black, to 200 silver and gold, to 700 vivid, past 1000 pale pink and green.";
    IRI_INDEX = "Thin film" "iri_index" "Refractive index" 1.33, 1.05, 2.5, 0.01,
        "What the film is made of: soap water 1.33, oil 1.47, glass 1.5, titanium oxide 2.4. Higher mirrors more, and shifts its colours less as it turns away.";
    IRI_DEPTH = "Thin film" "iri_depth" "Follow depth" 40.0, 0.0, 100.0, 1.0,
        "How much the film takes the liquid's depth as it is stirred, %: thin where the liquid spread thin, thick where it heaped up.";
    IRI_STRETCH = "Thin film" "iri_stretch" "Stretching" 0.5, 0.0, 4.0, 0.01,
        "How much stirring stretches the film thinner, so its colours swirl with the flow (0 not at all).";
    IRI_CARRIED = "Thin film" "iri_carried" "Carried by the liquid" 0.0, 0.0, 100.0, 1.0,
        "How much of the film's pattern the liquid carries along, %: 100 fine swirls that stay when it stops, 0 broad pools that show how deep the liquid is right now and calm down with it.";
    IRI_EVENS = "Thin film" "iri_evens" "Evens out" 0.0, 0.0, 60.0, 0.5,
        "How long the film's swirls take to even out once the liquid is calm, seconds (0 never: they stay until it is stirred again).";
    IRI_DRAIN = "Thin film" "iri_drain" "Drainage" 30.0, 0.0, 100.0, 1.0,
        "How far its own weight has drained it, %: thinner at the top and thicker at the bottom, in bands; at 100 nothing is left at the very top.";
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
    GEL_STIFFNESS = "Gel body" "gel_stiffness" "Stiffness" 400.0, 25.0, 400.0, 1.0,
        "How fast the gel body rings as it snaps from item to item, % (5 swings a second at 100 % with a liquid as heavy as water, slower with a heavier one: Density), as a spring with a weight on it.";
    GEL_SOFTNESS = "Gel body" "gel_softness" "Softness" 32.0, 0.0, 100.0, 1.0,
        "How much it squashes and stretches, %: drawn out along its path while it moves and flattened on landing, its area kept.";
    GEL_ELASTICITY = "Gel body" "gel_elasticity" "Elasticity" 38.0, 0.0, 100.0, 1.0,
        "How far it swings past the item and back, %. Elasticity and Softness at 0 keep it still.";
    GEL_DAMPING = "Gel body" "gel_damping" "Damping" 151.0, 10.0, 300.0, 1.0,
        "How soon its wobble settles, % (160 ms to 1/e at 100 %).";
    GEL_DENSITY = "Gel body" "gel_density" "Density" 137.0, 30.0, 300.0, 1.0,
        "How heavy the liquid in it is, % of water: a heavier one rings slower and holds its skin's pull less.";
    GEL_TENSION = "Gel body" "gel_tension" "Surface tension" 72.0, 0.0, 100.0, 1.0,
        "How hard the skin holds the body together, %: it rings its edge faster and keeps a drop toward the finger short and round. Skin › Tightness adds to it.";
    GEL_THROW = "Gel body" "gel_throw" "Throw from finger speed" 100.0, 0.0, 100.0, 1.0,
        "How much of each snap's kick comes from how fast the finger moves along the items, %: a medium swipe kicks as hard as always, a slow one softer, a fast one harder; 0 every snap the same.";
    GEL_MOMENTUM = "Gel body" "gel_momentum" "Momentum" 100.0, 0.0, 100.0, 1.0,
        "How much of the swing still going each new snap keeps, %: snaps in a row the same way build up, back and forth they cancel; 0 every snap starts fresh.";
    GEL_BUILD = "Gel body" "gel_build" "Max build-up" 400.0, 100.0, 400.0, 1.0,
        "How far snaps in a row may build the swing up, % of one snap.";
    GEL_RIM = "Gel body" "gel_rim" "Rim wobble" 100.0, 0.0, 100.0, 1.0,
        "Each snap also rings the edge in three and four lobes, as a bubble's or a jelly's, %; a thicker liquid settles them sooner.";
    GEL_LIQUID_RIM = "Gel body" "gel_liquid_rim" "Liquid pushes rim" 40.0, 0.0, 100.0, 1.0,
        "The liquid inside pushes its shell back, as water in a balloon, %: sloshing on after a snap it swings the body after it, and the edge bulges where it presses.";
    CARRY = "Moving" "carry" "Slosh when moved" 1.5, 0.0, 3.0, 0.01,
        "How hard moving the shape sloshes the liquid (Oryx's setting, 150%).";
    MOVE_SWIRLS = "Moving" "move_swirls" "Swirls when moved" 0.0, 0.0, 3.0, 0.01,
        "Random swirls all through the liquid while it moves (Oryx's first liquid's way).";
    SHAKE = "Moving" "shake" "Snap kick" 1.0, 0.0, 3.0, 0.01,
        "How hard each snap throws the liquid: a tab switch in Oryx, the dot snapping to an item in Swipely (1 as made, 0 none).";
    SNAP_SWIRL = "Moving" "snap_swirl" "Snap swirl size" 3.85, 3.0, 40.0, 0.05,
        "How wide the random swirls are that a throw leaves (a snap, a tab switch, a burst, Swirls when moved), in cells of the grid (3.85 cells of 1.82 px are 7 px): on the screen it is this many times the level's Cell size. They stir as much of the liquid at any size: small ones are many, big ones few. How hard they turn is Snap kick's.";
    FINGER_WIDTH = "Moving" "finger_width" "Finger width" 7.7, 3.0, 40.0, 0.1,
        "How wide a push at one spot is (a finger's, a typed character's at the caret, the stream's), across at half its strength, in cells of the grid (7.7 cells of 1.82 px are 14 px): on the screen it is this many times the level's Cell size. How hard it pushes is Finger grip's, Typing push's and Stream strength's.";
    FINGER_GRIP = "Moving" "finger_grip" "Finger grip" 0.8, 0.0, 2.0, 0.01,
        "How firmly a finger (or pointer) on the liquid drags it along as it moves: 1 its whole speed, against the liquid's weight; 0 a finger only parts it.";
    DRIFT = "Moving" "drift" "Drift" 0.0, 0.0, 4.0, 0.01,
        "A cheat: a slow wander that keeps the liquid moving while nothing touches it. 0 is a real liquid, which settles when left alone; Kept stirred adds to it.";
    STIRRED = "Moving" "stirred" "Kept stirred" 0.0, 0.0, 1.0, 0.01,
        "Something keeps the liquid stirred, as Oryx does while an answer is written: it drifts more (Drift).";
    STREAM = "Moving" "stream" "Stream strength" 1.0, 0.0, 3.0, 0.01,
        "How hard the right-button stream pushes out of the middle.";
    SURFACE = "Surface" "surface" "Surface pattern" 0.0, 0.0, 7.0, 1.0,
        "Swipely's surface relief: 0 none, 1 ripples, 2 frosted, 3 hammered, 4 cells, 5 caustics, 6 flow, 7 bubbles.";
    SURFACE_STRENGTH = "Surface" "surface_strength" "Surface strength" 0.5, 0.0, 1.0, 0.01,
        "How deep the pattern is (swipely's 50%).";
    SURFACE_SIZE = "Surface" "surface_size" "Surface size" 1.0, 0.25, 3.0, 0.01,
        "How big the pattern is, times 14 px.";
    SURFACE_FINGER = "Surface" "surface_finger" "Rings under the stream" 1.0, 0.0, 1.0, 1.0,
        "The pattern rings out where the right button presses, as under swipely's finger (1 on).";
    TEXT_SIZE = "Text" "text_size" "Text size" 20.0, 10.0, 90.0, 1.0,
        "How big the letters in the shape are, px (smaller when they wouldn't fit).";
    TYPING = "Text" "typing" "Typing push" 1.0, 0.0, 3.0, 0.01,
        "How hard each typed character pushes the liquid at the caret and swirls it (Oryx's, 1 as made).";
    SHALLOW = "Shallows" "shallow" "Depth" 0.4, 0.0, 1.0, 0.01,
        "How deep the water is over the app's text or icons, of its full depth: 1 unchanged (off), 0 none. The liquid passes there only as much as that depth lets it: at 0 none, so it goes round them; shallow, it rubs hard on the floor and squeezes in only where it's pushed hard. Drawn as a dip at every pixel.";
    SHALLOW_MERGE = "Shallows" "shallow_merge" "Merge" 6.0, 0.0, 40.0, 0.5,
        "How far the letters or an icon's picture join up, px: the shape grown by this much and shrunk back by as much, so the gaps between strokes and the holes in them close up to twice it across while its outline stays where it was (Olex 2026-12-16; one setting since 2026-12-17). 0 follows the shape exactly.";
    SHALLOW_MARGIN = "Shallows" "shallow_margin" "Margin" 6.0, 0.0, 40.0, 1.0,
        "How far round the shape (the letters or icon, merged) the shallows reach whole, px (screen-independent: dp on a phone); Depth slope takes them back to full depth past it.";
    SHALLOW_SOFT = "Shallows" "shallow_soft" "Depth slope" 0.3, 0.0, 1.0, 0.01,
        "How gently the floor slopes from the shallows' depth back to the liquid's full depth past the margin, for the flow and the drawn dip alike: 0 a hard step, 1 sloping over as far again as the shape's radius (an icon's, or half the letters' height).";
    SHALLOW_RISE = "Shallows" "shallow_rise" "Rise time" 0.0, 0.0, 3.0, 0.01,
        "How long the shallows take to come in when the liquid starts (a new swipe, or the launcher opening), s: the liquid first sloshes over everything, then the floor under the text or icons rises over this time and squeezes the water out (about two thirds of the way in this time, the rest soon after). Each newly active icon (Swipely's item) starts at full depth and sinks over it again; text, once in, follows the typing at once. 0: there at once.";
    POWER = "Performance" "power" "Power" 0.0, 0.0, 5.0, 1.0,
        "Which level below the engine runs at: Follow system (battery saver on: Battery saver; the system's performance mode: Smooth; else Balanced), or one level always. Light (for small panels on battery) and Ultra (for a device that needn't spare anything) are only ever picked here.";
    BRAKE = "Performance" "brake" "Bigger cells when slow" 1.0, 0.0, 1.0, 1.0,
        "When the device can't hold even 24 frames a second, the cells get bigger (one step, until the app starts again). Off: they stay as Cell size says, and the frame rate drops further.";
    LIGHT_FPS = "Performance" "light_fps" "Light: frame rate" 30.0, 24.0, 240.0, 1.0,
        "The most frames a second at this level (the screen's own rate caps it). The engine drops below it only when the device can't keep up, never under 24.";
    LIGHT_STEPS = "Performance" "light_steps" "Light: liquid steps" 30.0, 10.0, 240.0, 1.0,
        "The most times a second the liquid moves on at this level: at or above the frame rate, every frame; below it, frames in between show the liquid as it was.";
    LIGHT_DETAIL = "Performance" "light_detail" "Light: cell size" 4.0, 0.5, 8.0, 0.01,
        "How big a cell of the grid the liquid is worked out on is at this level, px: smaller is finer and costs more (half as big, four times the cells). It alone sets the grid, up to Most cells. The liquid stays the same, drawn sharper or softer, but Finger width, Pour width and Snap swirl size are counted in these cells and follow it.";
    LIGHT_MOST_CELLS = "Performance" "light_most_cells" "Light: most cells" 250000.0, 20000.0, 1000000.0, 10000.0,
        "The most cells the grid may have at this level: a shape so big that Cell size would need more gets bigger cells instead (the size in use shows by Cell size). On the processor at most 40,000, whatever this says.";
    LIGHT_SPARKLES = "Performance" "light_sparkles" "Light: sparkles" 0.0, 0.0, 1.0, 0.01,
        "The share of the sparkles the liquid carries at this level (0: none, and nothing is spent on them).";
    SAVER_FPS = "Performance" "saver_fps" "Battery saver: frame rate" 30.0, 24.0, 240.0, 1.0,
        "The most frames a second at this level (the screen's own rate caps it). The engine drops below it only when the device can't keep up, never under 24.";
    SAVER_STEPS = "Performance" "saver_steps" "Battery saver: liquid steps" 30.0, 10.0, 240.0, 1.0,
        "The most times a second the liquid moves on at this level: at or above the frame rate, every frame; below it, frames in between show the liquid as it was.";
    SAVER_DETAIL = "Performance" "saver_detail" "Battery saver: cell size" 2.6, 0.5, 8.0, 0.01,
        "How big a cell of the grid the liquid is worked out on is at this level, px: smaller is finer and costs more (half as big, four times the cells). It alone sets the grid, up to Most cells. The liquid stays the same, drawn sharper or softer, but Finger width, Pour width and Snap swirl size are counted in these cells and follow it.";
    SAVER_MOST_CELLS = "Performance" "saver_most_cells" "Battery saver: most cells" 250000.0, 20000.0, 1000000.0, 10000.0,
        "The most cells the grid may have at this level: a shape so big that Cell size would need more gets bigger cells instead (the size in use shows by Cell size). On the processor at most 40,000, whatever this says.";
    SAVER_SPARKLES = "Performance" "saver_sparkles" "Battery saver: sparkles" 0.5, 0.1, 1.0, 0.01,
        "The share of the sparkles the liquid carries at this level.";
    BALANCED_FPS = "Performance" "balanced_fps" "Balanced: frame rate" 240.0, 24.0, 240.0, 1.0,
        "The most frames a second at this level (the screen's own rate caps it). The engine drops below it only when the device can't keep up, never under 24.";
    BALANCED_STEPS = "Performance" "balanced_steps" "Balanced: liquid steps" 240.0, 10.0, 240.0, 1.0,
        "The most times a second the liquid moves on at this level: at or above the frame rate, every frame; below it, frames in between show the liquid as it was.";
    DETAIL = "Performance" "detail" "Balanced: cell size" 1.82, 0.5, 8.0, 0.01,
        "How big a cell of the grid the liquid is worked out on is at this level, px: smaller is finer and costs more (half as big, four times the cells). It alone sets the grid, up to Most cells. The liquid stays the same, drawn sharper or softer, but Finger width, Pour width and Snap swirl size are counted in these cells and follow it.";
    BALANCED_MOST_CELLS = "Performance" "balanced_most_cells" "Balanced: most cells" 250000.0, 20000.0, 1000000.0, 10000.0,
        "The most cells the grid may have at this level: a shape so big that Cell size would need more gets bigger cells instead (the size in use shows by Cell size). On the processor at most 40,000, whatever this says.";
    BALANCED_SPARKLES = "Performance" "balanced_sparkles" "Balanced: sparkles" 1.0, 0.1, 1.0, 0.01,
        "The share of the sparkles the liquid carries at this level.";
    SMOOTH_FPS = "Performance" "smooth_fps" "Smooth: frame rate" 240.0, 24.0, 240.0, 1.0,
        "The most frames a second at this level (the screen's own rate caps it). The engine drops below it only when the device can't keep up, never under 24.";
    SMOOTH_STEPS = "Performance" "smooth_steps" "Smooth: liquid steps" 240.0, 10.0, 240.0, 1.0,
        "The most times a second the liquid moves on at this level: at or above the frame rate, every frame; below it, frames in between show the liquid as it was.";
    SMOOTH_DETAIL = "Performance" "smooth_detail" "Smooth: cell size" 1.3, 0.5, 8.0, 0.01,
        "How big a cell of the grid the liquid is worked out on is at this level, px: smaller is finer and costs more (half as big, four times the cells). It alone sets the grid, up to Most cells. The liquid stays the same, drawn sharper or softer, but Finger width, Pour width and Snap swirl size are counted in these cells and follow it.";
    SMOOTH_MOST_CELLS = "Performance" "smooth_most_cells" "Smooth: most cells" 250000.0, 20000.0, 1000000.0, 10000.0,
        "The most cells the grid may have at this level: a shape so big that Cell size would need more gets bigger cells instead (the size in use shows by Cell size). On the processor at most 40,000, whatever this says.";
    SMOOTH_SPARKLES = "Performance" "smooth_sparkles" "Smooth: sparkles" 1.0, 0.1, 1.0, 0.01,
        "The share of the sparkles the liquid carries at this level.";
    ULTRA_FPS = "Performance" "ultra_fps" "Ultra: frame rate" 240.0, 24.0, 240.0, 1.0,
        "The most frames a second at this level (the screen's own rate caps it). The engine drops below it only when the device can't keep up, never under 24.";
    ULTRA_STEPS = "Performance" "ultra_steps" "Ultra: liquid steps" 240.0, 10.0, 240.0, 1.0,
        "The most times a second the liquid moves on at this level: at or above the frame rate, every frame; below it, frames in between show the liquid as it was.";
    ULTRA_DETAIL = "Performance" "ultra_detail" "Ultra: cell size" 0.8, 0.5, 8.0, 0.01,
        "How big a cell of the grid the liquid is worked out on is at this level, px: smaller is finer and costs more (half as big, four times the cells). It alone sets the grid, up to Most cells. The liquid stays the same, drawn sharper or softer, but Finger width, Pour width and Snap swirl size are counted in these cells and follow it.";
    ULTRA_MOST_CELLS = "Performance" "ultra_most_cells" "Ultra: most cells" 1000000.0, 20000.0, 1000000.0, 10000.0,
        "The most cells the grid may have at this level: a shape so big that Cell size would need more gets bigger cells instead (the size in use shows by Cell size). On the processor at most 40,000, whatever this says.";
    ULTRA_SPARKLES = "Performance" "ultra_sparkles" "Ultra: sparkles" 1.0, 0.0, 3.0, 0.01,
        "The share of the sparkles the liquid carries at this level: 1 as many as Smooth, 3 three times as many.";
    BACK_LIGHT = "Light behind" "back_light" "Brightness" 0.0, 0.0, 1000.0, 5.0,
        "How bright a lamp behind the solid in the gas (a record) is, %: its beams leave the solid's edge and show only where they meet gas. 0 off.";
    BACK_LIGHT_FOLLOWS = "Light behind" "back_light_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACK_LIGHT_BY = "Light behind" "back_light_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACK_HUE = "Light behind" "back_hue" "Hue" 40.0, 0.0, 360.0, 1.0,
        "The lamp's colour, degrees round the colour wheel.";
    BACK_VIVID = "Light behind" "back_vivid" "Vividness" 25.0, 0.0, 100.0, 1.0,
        "How vivid that colour is, %: 0 white, 100 the pure hue.";
    BACK_REACH = "Light behind" "back_reach" "Reach through gas" 3.0, 0.5, 300.0, 0.5,
        "How far the light gets through thick gas before a third of it is left, mm. Short: clouds glow on the side the light comes from and throw dark shadows. Long: it shines through them all.";
    BACK_INSIDE = "Light behind" "back_inside" "Glow inside" 70.0, 0.0, 98.0, 1.0,
        "How much of the light the gas stops is passed on inside it, %, and lights the gas round it: thick clouds glow from within, and shadows fill with soft light. 0: only what the beams hit shows.";
    BACK_RELIEF = "Light behind" "back_relief" "Gas depth" 6.0, 0.0, 20.0, 0.1,
        "How far the thickest gas stands off the screen, mm, for the light to shade it round: bright on the side toward the record, dark on the far one. 0 flat. (A cheat: the gas itself is flat.)";
    BACK_DUST = "Light behind" "back_dust" "Dust in the air" 2.0, 0.0, 30.0, 0.5,
        "Fine dust all through the air, % of thick gas: the beams show in it even where there is no gas, with the shadows the clouds throw. 0: light shows only on the gas.";
    BACK_DUST_FOLLOWS = "Light behind" "back_dust_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACK_DUST_BY = "Light behind" "back_dust_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACK_DICE = "Light behind" "back_dice" "Dice" 1.0, 1.0, 99.0, 1.0,
        "Another number throws the beams', the bumps' and the zones' dice again: other places and strengths, just as random.";
    BACK_BETWEEN = "Rim light" "back_between" "Even rim light" 8.0, 0.0, 100.0, 1.0,
        "Light all the way round the edge, besides the beams, % of Brightness. With Beams at once at 0 it is the only light.";
    BACK_BETWEEN_FOLLOWS = "Rim light" "back_between_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACK_BETWEEN_BY = "Rim light" "back_between_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACK_UNEVEN = "Rim light" "back_uneven" "Uneven brightness" 0.0, 0.0, 100.0, 1.0,
        "How unlike the rim light is in brightness round the edge, %: 0 the same all round, 100 zones from dark to three times as bright that melt into each other.";
    BACK_ZONES = "Rim light" "back_zones" "Bright zones" 3.0, 1.0, 8.0, 1.0,
        "About how many brighter zones Uneven brightness makes round the edge; no two are alike.";
    BACK_ZONE_CHANGE = "Rim light" "back_zone_change" "Zone drift" 2.0, 0.0, 30.0, 0.5,
        "How fast those zones drift and turn into others, about how many times a minute; 0 they stand still.";
    BACK_FALLOFF = "Rim light" "back_falloff" "Falloff" 300.0, 1.0, 300.0, 1.0,
        "How far from the edge the light has faded to half, mm: small, a thin glow close to the edge; big, it fills the screen. At the last stop it only thins out as it spreads.";
    BACK_UNEVEN_REACH = "Rim light" "back_uneven_reach" "Uneven rim light" 0.0, 0.0, 100.0, 1.0,
        "How far the rim light's outer edge bulges out and dents in, %: 0 a clean ring, 100 up to nearly twice as far as Falloff in one place and a fifth of it in another, with smooth ways between. Nothing while Falloff is at its last stop.";
    BACK_BUMP_SIZE = "Rim light" "back_bump_size" "Bump size" 8.0, 1.0, 100.0, 0.5,
        "How big those bulges are, mm: small, a frayed edge; big, a few wide swells.";
    BACK_BUMP_DETAIL = "Rim light" "back_bump_detail" "Bump detail" 25.0, 0.0, 100.0, 1.0,
        "How much finer bumps ride on the big ones, %: 0 round and smooth, 100 ragged like a flame.";
    BACK_BUMP_SPEED = "Rim light" "back_bump_speed" "Bump speed" 20.0, 0.0, 200.0, 1.0,
        "How fast the bulges swell, sink and turn into others, times a minute; 0 they stand still.";
    BACK_BEAMS = "Light beams" "back_beams" "Beams at once" 9.0, 0.0, 60.0, 1.0,
        "How many beams the lamp throws at the same time.";
    BACK_RANDOM_START = "Light beams" "back_random_start" "Random start" 100.0, 0.0, 100.0, 1.0,
        "When a new beam comes, %: 0 all together, 100 at any moment.";
    BACK_BEAMS_FOLLOWS = "Light beams" "back_beams_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACK_BEAMS_BY = "Light beams" "back_beams_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACK_RANDOM_LIGHT = "Light beams" "back_random_light" "Random brightness" 100.0, 0.0, 100.0, 1.0,
        "How unlike the beams are in brightness, %: at 100 most are dimmer than Brightness and a few up to four times as bright.";
    BACK_WIDTH = "Light beams" "back_width" "Width" 22.0, 2.0, 120.0, 1.0,
        "How wide each beam is, degrees (all the way round is 360).";
    BACK_RANDOM_WIDTH = "Light beams" "back_random_width" "Random width" 70.0, 0.0, 100.0, 1.0,
        "How unlike the beams are in width, %: at 100 from a tenth to nearly twice Width.";
    BACK_WIDTH_FOLLOWS = "Light beams" "back_width_follows" "Music" 0.0, 0.0, 4.0, 1.0, FOLLOWS_ABOUT;
    BACK_WIDTH_BY = "Light beams" "back_width_by" "By how much" 0.6, -3.0, 3.0, 0.05, BY_ABOUT;
    BACK_LIFE = "Light beams" "back_life" "Life" 3.0, 0.1, 20.0, 0.1,
        "How long a beam shines before it is gone, seconds: short flickers, long drifts.";
    BACK_TRAVEL = "Light beams" "back_travel" "Travel" 0.0, -60.0, 60.0, 1.0,
        "How fast the beams sweep round, turns a minute (below 0: anticlockwise).";
    BACK_RANDOM_PLACE = "Light beams" "back_random_place" "Random place" 100.0, 0.0, 100.0, 1.0,
        "Where a new beam comes, %: 0 evenly spaced, 100 anywhere round the edge.";
    FREEZE = "Pause" "freeze" "Freeze on pause" 0.0, 0.0, 1.0, 1.0,
        "On: while the solid in the gas is paused (a record that stops), the gas turns so thick that its swirls freeze where they are. It can still be stirred, as thick cold honey: it parts before a solid that moves, flows round it and closes behind it, and stops when it stops. Off: the gas drifts on and fades away.";
    FREEZE_TIME = "Pause" "freeze_time" "Freezing time" 1.5, 0.05, 5.0, 0.05,
        "How long the gas takes to freeze through after the pause, seconds.";
    FREEZE_THAW = "Pause" "freeze_thaw" "Thawing time" 0.8, 0.05, 5.0, 0.05,
        "How long it takes to be a gas again once the solid goes on, seconds.";
    FREEZE_NU = "Pause" "freeze_nu" "Frozen viscosity" 100000.0, 10.0, 1e8, 0.0,
        "How thick the frozen gas is, mm² a second: low, hot honey, a solid that moves swings much of the gas along and it creeps on after; high, very cold honey, hardly more moves than what makes way for the solid, and it stops dead.";
}

/// Each bucket's settings, in order from its Hue (Bucket 1's at [`S::B1_HUE`], the next's after).
pub const BUCKET_SETTINGS: usize = 6;
/// Where a bucket's Random colours sits among its settings (after its Hue).
pub const RANDOM: usize = 5;
/// The most buckets there may be (each has its settings, Bucket 1 to 8).
pub const MOST_BUCKETS: usize = 8;

impl S {
    pub fn of(i: usize) -> Option<S> {
        (i < SETTINGS.len()).then(|| {
            // SAFETY: S is repr(usize) with one variant per SETTINGS entry, in order.
            unsafe { std::mem::transmute::<usize, S>(i) }
        })
    }
}

/// Goo lab's own controls, not the goo's: no app profile holds them.
pub const LAB_ONLY: [&str; 5] = ["shape", "zoom", "pool", "stream", "text_size"];

/// Whether setting `name` is one of Goo lab's own controls ([`LAB_ONLY`]), or one of the
/// buckets': how many there are (Pouring › Buckets), which one pours (From bucket) and each
/// one's own (Bucket 1 to 8). The buckets are Goo lab's, to test liquids mixing (Olex
/// 2026-12-18: "its just a feature to test liquid mixing in goolab"): an app has its one
/// liquid (Base liquid), and what it pours is that liquid in the item's own colour.
pub fn lab_only(name: &str) -> bool {
    LAB_ONLY.contains(&name) || name == "buckets" || name == "ink_bucket" || bucket_own(name)
}

/// Whether setting `name` is one of a bucket's own ("b1_hue" to "b8_random").
fn bucket_own(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 3 && b[0] == b'b' && (b'1'..=b'8').contains(&b[1]) && b[2] == b'_'
}

/// The names of a setting's values, when it is a choice (its value is the place in the list): the
/// one list every app's settings page shows, so a new choice reaches the apps with the engine.
pub fn options(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "shape" => Some(&["Circle", "Square", "Pill", "Oryx"]),
        "surface" => Some(&[
            "None", "Ripples", "Frosted", "Hammered", "Cells", "Caustics", "Flow", "Bubbles",
        ]),
        "power" => Some(super::perf::POWER_OPTIONS),
        name if FOLLOWS
            .iter()
            .any(|f| SETTINGS[f.source as usize].name == name) =>
        {
            Some(super::follow::Source::NAMES)
        }
        _ => None,
    }
}

/// What the slider's last stop is called, where it stands for more than its number: apps write it in
/// place of the value there.
pub fn last_stop(name: &str) -> Option<&'static str> {
    match name {
        "wave" => Some("Incompressible"),
        "jet_life" => Some("For ever"),
        "back_falloff" => Some("None"),
        _ => None,
    }
}

/// The settings a liquid layer has no use for: nothing it carries settles onto a solid inside
/// it (Cling: it has none, only its vessel's walls), and its colours are its buckets' own, mixed
/// by Spread (Colour mixing is a gas's: its colour rides apart from how much gas there is), nor does its time run
/// slower (Flow speed: what moves it, the finger and its shape, moves in ours), nor
/// are there jets, which blow from that solid ([`JETS`]). A
/// gas uses them ([`super::gas`]). Every other setting works the same in both (Olex 2026-12-18:
/// "nothing that controls simulation should be app specific").
pub const NOT_LIQUID: [S; 5] = [
    S::CLING,
    S::COLOUR_MIX,
    S::COVER_COLOUR,
    S::COVER_DEEPER,
    S::FLOW_SPEED,
];

/// The jets' settings ([`super::jets`]), as an app shows them: each with its randomness after it.
pub const JETS: [S; 48] = [
    S::JETS,
    S::JET_RANDOM_COUNT,
    S::JET_POWER,
    S::JET_RANDOM_POWER,
    S::JET_GAS,
    S::JET_RANDOM_GAS,
    S::JET_WIDTH,
    S::JET_RANDOM_WIDTH,
    S::JET_THIN_FASTER,
    S::JET_STRANDS,
    S::JET_HAZE,
    S::JET_DICE,
    S::JET_LIFE,
    S::JET_RANDOM_LIFE,
    S::JET_RISE,
    S::JET_FALL,
    S::JET_WAVES,
    S::JET_RANDOM_START,
    S::JET_TRAVEL,
    S::JET_RANDOM_PLACE,
    S::JET_LEAN,
    S::JET_RANDOM_LEAN,
    S::JET_SWAY,
    S::JET_SWAY_TIME,
    S::JET_SWAY_OFFSET,
    S::JET_RANDOM_SWAY,
    S::NOTE_LOWS,
    S::NOTE_LOWS_WIDTH,
    S::NOTE_LOWS_JETS,
    S::NOTE_MIDS,
    S::NOTE_MIDS_WIDTH,
    S::NOTE_MIDS_JETS,
    S::NOTE_HIGHS,
    S::NOTE_HIGHS_WIDTH,
    S::NOTE_HIGHS_JETS,
    S::NOTE_APART,
    S::NOTE_ROOM,
    S::NOTE_FALL,
    S::NOTE_LOUD,
    S::NOTE_LOUD_GAS,
    S::NOTE_LOUD_WIDTH,
    S::DEVICE_VOLUME,
    S::DEVICE_POWER,
    S::DEVICE_GAS,
    S::DEVICE_WIDTH,
    S::LOWS_TO,
    S::HIGHS_FROM,
    S::QUIETEST,
];

/// The settings of the light behind a gas's solid ([`super::backlight`]), as an app shows them.
pub const BACKLIGHT: [S; 25] = [
    S::BACK_LIGHT,
    S::BACK_HUE,
    S::BACK_VIVID,
    S::BACK_REACH,
    S::BACK_INSIDE,
    S::BACK_RELIEF,
    S::BACK_DUST,
    S::BACK_DICE,
    S::BACK_BETWEEN,
    S::BACK_UNEVEN,
    S::BACK_ZONES,
    S::BACK_ZONE_CHANGE,
    S::BACK_FALLOFF,
    S::BACK_UNEVEN_REACH,
    S::BACK_BUMP_SIZE,
    S::BACK_BUMP_DETAIL,
    S::BACK_BUMP_SPEED,
    S::BACK_BEAMS,
    S::BACK_RANDOM_START,
    S::BACK_RANDOM_LIGHT,
    S::BACK_WIDTH,
    S::BACK_RANDOM_WIDTH,
    S::BACK_LIFE,
    S::BACK_TRAVEL,
    S::BACK_RANDOM_PLACE,
];

/// Each setting that is left to chance in part, and how much of it is: its randomness.
pub const RANDOMNESS: [(S, S); 12] = [
    (S::JETS, S::JET_RANDOM_COUNT),
    (S::JET_POWER, S::JET_RANDOM_POWER),
    (S::JET_GAS, S::JET_RANDOM_GAS),
    (S::JET_WIDTH, S::JET_RANDOM_WIDTH),
    (S::JET_LIFE, S::JET_RANDOM_LIFE),
    (S::JET_WAVES, S::JET_RANDOM_START),
    (S::JET_TRAVEL, S::JET_RANDOM_PLACE),
    (S::JET_LEAN, S::JET_RANDOM_LEAN),
    (S::JET_SWAY_OFFSET, S::JET_RANDOM_SWAY),
    (S::BACK_WIDTH, S::BACK_RANDOM_WIDTH),
    (S::BACK_TRAVEL, S::BACK_RANDOM_PLACE),
    (S::BACK_BEAMS, S::BACK_RANDOM_START),
];

/// A setting of a gas that may follow the music ([`super::follow`]): which, what it follows
/// ([`Source`]'s number) and by how much.
#[derive(Clone, Copy, Debug)]
pub struct Follows {
    pub setting: S,
    pub source: S,
    pub by: S,
}

/// Every setting that may.
pub const FOLLOWS: [Follows; 25] = [
    Follows {
        setting: S::NU,
        source: S::NU_FOLLOWS,
        by: S::NU_BY,
    },
    Follows {
        setting: S::TURBULENCE,
        source: S::TURBULENCE_FOLLOWS,
        by: S::TURBULENCE_BY,
    },
    Follows {
        setting: S::BACKSCATTER,
        source: S::BACKSCATTER_FOLLOWS,
        by: S::BACKSCATTER_BY,
    },
    Follows {
        setting: S::DRAG,
        source: S::DRAG_FOLLOWS,
        by: S::DRAG_BY,
    },
    Follows {
        setting: S::SWIRL,
        source: S::SWIRL_FOLLOWS,
        by: S::SWIRL_BY,
    },
    Follows {
        setting: S::FLOW_SPEED,
        source: S::FLOW_SPEED_FOLLOWS,
        by: S::FLOW_SPEED_BY,
    },
    Follows {
        setting: S::RISE,
        source: S::RISE_FOLLOWS,
        by: S::RISE_BY,
    },
    Follows {
        setting: S::GRIP,
        source: S::GRIP_FOLLOWS,
        by: S::GRIP_BY,
    },
    Follows {
        setting: S::CLING,
        source: S::CLING_FOLLOWS,
        by: S::CLING_BY,
    },
    Follows {
        setting: S::JETS,
        source: S::JETS_FOLLOWS,
        by: S::JETS_BY,
    },
    Follows {
        setting: S::JET_POWER,
        source: S::JET_POWER_FOLLOWS,
        by: S::JET_POWER_BY,
    },
    Follows {
        setting: S::JET_GAS,
        source: S::JET_GAS_FOLLOWS,
        by: S::JET_GAS_BY,
    },
    Follows {
        setting: S::JET_WIDTH,
        source: S::JET_WIDTH_FOLLOWS,
        by: S::JET_WIDTH_BY,
    },
    Follows {
        setting: S::JET_HAZE,
        source: S::JET_HAZE_FOLLOWS,
        by: S::JET_HAZE_BY,
    },
    Follows {
        setting: S::JET_LIFE,
        source: S::JET_LIFE_FOLLOWS,
        by: S::JET_LIFE_BY,
    },
    Follows {
        setting: S::JET_TRAVEL,
        source: S::JET_TRAVEL_FOLLOWS,
        by: S::JET_TRAVEL_BY,
    },
    Follows {
        setting: S::JET_LEAN,
        source: S::JET_LEAN_FOLLOWS,
        by: S::JET_LEAN_BY,
    },
    Follows {
        setting: S::JET_SWAY,
        source: S::JET_SWAY_FOLLOWS,
        by: S::JET_SWAY_BY,
    },
    Follows {
        setting: S::INK_SPREAD,
        source: S::INK_SPREAD_FOLLOWS,
        by: S::INK_SPREAD_BY,
    },
    Follows {
        setting: S::INK_FADE,
        source: S::INK_FADE_FOLLOWS,
        by: S::INK_FADE_BY,
    },
    Follows {
        setting: S::BACK_LIGHT,
        source: S::BACK_LIGHT_FOLLOWS,
        by: S::BACK_LIGHT_BY,
    },
    Follows {
        setting: S::BACK_DUST,
        source: S::BACK_DUST_FOLLOWS,
        by: S::BACK_DUST_BY,
    },
    Follows {
        setting: S::BACK_BETWEEN,
        source: S::BACK_BETWEEN_FOLLOWS,
        by: S::BACK_BETWEEN_BY,
    },
    Follows {
        setting: S::BACK_BEAMS,
        source: S::BACK_BEAMS_FOLLOWS,
        by: S::BACK_BEAMS_BY,
    },
    Follows {
        setting: S::BACK_WIDTH,
        source: S::BACK_WIDTH_FOLLOWS,
        by: S::BACK_WIDTH_BY,
    },
];

/// What the device's volume moves while [`S::DEVICE_VOLUME`] is on, each with by how much, % at full volume.
pub const BY_DEVICE: [(S, S); 3] = [
    (S::JET_POWER, S::DEVICE_POWER),
    (S::JET_GAS, S::DEVICE_GAS),
    (S::JET_WIDTH, S::DEVICE_WIDTH),
];

/// What a setting is to another one it stands by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// How much of it is left to chance.
    Random,
    /// What in the music it follows.
    Follows,
    /// By how much.
    By,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::Random => "random",
            Part::Follows => "follows",
            Part::By => "by",
        }
    }
}

/// Every setting that stands by another one, with that one and what it is to it.
pub fn parts() -> Vec<(S, (S, Part))> {
    let random = RANDOMNESS.iter().map(|(of, r)| (*r, (*of, Part::Random)));
    let music = FOLLOWS.iter().flat_map(|f| {
        [
            (f.source, (f.setting, Part::Follows)),
            (f.by, (f.setting, Part::By)),
        ]
    });
    random.chain(music).collect()
}

/// The settings of a gas that freezes while its solid is paused ([`super::freeze`]), as an app shows them.
pub const FREEZE: [S; 4] = [S::FREEZE, S::FREEZE_TIME, S::FREEZE_THAW, S::FREEZE_NU];

/// Waves this fast or faster are an incompressible fluid's (Liquid › Wave speed at its slider's last
/// stop, [`last_stop`]; a value saved when the slider ran to 5000 too): it never piles up.
pub fn wave_of(mm_a_second: f32) -> f32 {
    let most = SETTINGS[S::WAVE as usize].max;
    if mm_a_second >= most {
        0.0
    } else {
        mm_a_second.max(0.0)
    }
}

/// How fast a fluid's pressure waves run, mm a second, as its settings say (`get` gives each one's
/// value): [`wave_of`] its Wave speed, and 0 (it can't be squeezed) with Compressible off.
pub fn waves(get: impl Fn(S) -> f32) -> f32 {
    if get(S::COMPRESSIBLE) > 0.5 {
        wave_of(get(S::WAVE))
    } else {
        0.0
    }
}

/// Whether the liquid layer uses setting `name` (all but [`NOT_LIQUID`], [`JETS`],
/// [`BACKLIGHT`] and [`FREEZE`], which need a solid in the fluid, and what follows the music,
/// which only a gas hears).
pub fn liquid_uses(name: &str) -> bool {
    !NOT_LIQUID
        .iter()
        .chain(&JETS)
        .chain(&BACKLIGHT)
        .chain(&FREEZE)
        .chain(FOLLOWS.iter().flat_map(|f| [&f.source, &f.by]))
        .any(|s| SETTINGS[*s as usize].name == name)
}

/// The settings counted in cells of the grid: on the screen, so many times the level's Cell size.
pub const IN_CELLS: [S; 3] = [S::FINGER_WIDTH, S::POUR_WIDTH, S::SNAP_SWIRL];

/// Feature size, as it was saved until engine 0.54, which did several settings' work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FeatureSize {
    /// "feature", before 0.53.
    Px(f32),
    /// "feature_cells", 0.53.
    Cells(f32),
}

impl FeatureSize {
    /// The one saved, `saved` giving a saved setting by its name.
    pub fn saved(saved: impl Fn(&str) -> Option<f32>) -> Option<FeatureSize> {
        let cells = saved("feature_cells").map(FeatureSize::Cells);
        cells.or_else(|| saved("feature").map(FeatureSize::Px))
    }

    /// Its size in cells of `cell` px, the Cell size it was used with, to the slider's step.
    pub fn cells(self, cell: f32) -> f32 {
        let d = &SETTINGS[S::FINGER_WIDTH as usize];
        let cells = match self {
            FeatureSize::Px(px) => px / cell.max(0.05),
            FeatureSize::Cells(cells) => cells,
        };
        ((cells * 10.0).round() / 10.0).clamp(d.min, d.max)
    }

    /// What it set, into `vals` ([`SETTINGS`]' order, the saved ones in already) at the Cell size
    /// `cell` it was used with, so the liquid stays as it was: Finger width and Pour width as wide,
    /// where `saved` has none of their own, and in a shape (`shape`: not Swipely's dot) the
    /// sparkles as many times their Size.
    pub fn carry(
        self,
        saved: impl Fn(&str) -> Option<f32>,
        cell: f32,
        shape: bool,
        vals: &mut [f32],
    ) {
        for s in [S::FINGER_WIDTH, S::POUR_WIDTH] {
            if saved(SETTINGS[s as usize].name).is_none() {
                vals[s as usize] = self.cells(cell);
            }
        }
        if shape {
            let d = &SETTINGS[S::SPARKLE_SIZE as usize];
            let times = match self {
                FeatureSize::Px(px) => px,
                FeatureSize::Cells(cells) => cells * cell,
            } / crate::pushes::UNIT;
            let size = vals[S::SPARKLE_SIZE as usize] * times;
            vals[S::SPARKLE_SIZE as usize] = ((size * 100.0).round() / 100.0).clamp(d.min, d.max);
        }
    }
}

/// Settings whose slider runs evenly over the value's logarithm (they span decades).
const LOG: [&str; 5] = ["nu", "wave", "back_falloff", "back_reach", "freeze_nu"];

/// Whether setting `name`'s slider runs over its logarithm.
pub fn log_scale(name: &str) -> bool {
    LOG.contains(&name)
}

/// Every setting as JSON: a list of {group, name, label, default, min, max, step, about, log
/// (its slider runs over its logarithm), lab (one of Goo lab's own controls: [`lab_only`]), and
/// where it has them options ([`options`]) and last ([`last_stop`]), and where it belongs to another
/// setting, of (that one's name) and part (random, follows or by: [`part_of`]).}.
pub fn json() -> String {
    let defaults: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
    json_with(&defaults)
}

/// [`json`] with `defaults` (one a setting, in [`SETTINGS`]' order) as each one's default: an
/// app's profile (`profile::values`), so a slider put back goes to the app's own value.
pub fn json_with(defaults: &[f32]) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let parts = parts();
    let items: Vec<String> = SETTINGS
        .iter()
        .zip(defaults)
        .enumerate()
        .map(|(i, (s, d))| {
            let of = parts.iter().find(|(part, _)| *part as usize == i);
            format!(
                "{{\"group\":\"{}\",\"name\":\"{}\",\"label\":\"{}\",\"default\":{},\"min\":{},\"max\":{},\"step\":{},\"about\":\"{}\",\"log\":{},\"lab\":{}{}{}{}}}",
                esc(s.group),
                esc(s.name),
                esc(s.label),
                d,
                s.min,
                s.max,
                s.step,
                esc(s.about),
                log_scale(s.name),
                lab_only(s.name),
                options(s.name).map_or(String::new(), |o| format!(
                    ",\"options\":[{}]",
                    o.iter().map(|x| format!("\"{}\"", esc(x))).collect::<Vec<_>>().join(",")
                )),
                last_stop(s.name).map_or(String::new(), |l| format!(",\"last\":\"{}\"", esc(l))),
                of.map_or(String::new(), |(_, (of, part))| format!(
                    ",\"of\":\"{}\",\"part\":\"{}\"",
                    SETTINGS[*of as usize].name,
                    part.name()
                ))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Whether setting `i` does anything with the settings `vals`, wherever the liquid runs: what
/// only shows in the lamp's light is hidden while the lamp is off, a surface pattern's
/// strength, size and rings while there's no pattern, the film's colour while there's no film, the thin film's while it has no light, and
/// Wave speed while the liquid can't be squeezed.
pub fn shown(i: usize, vals: &[f32]) -> bool {
    if !SETTINGS.get(i).is_some_and(|d| liquid_uses(d.name)) {
        return false;
    }
    let lamp = vals[S::LAMP as usize] > 0.0;
    let pattern = vals[S::SURFACE as usize].round() > 0.0;
    // A bucket past how many there are does nothing.
    let first = S::B1_HUE as usize;
    if (first..first + MOST_BUCKETS * BUCKET_SETTINGS).contains(&i) {
        let n = vals[S::BUCKETS as usize].round() as usize;
        let (k, j) = ((i - first) / BUCKET_SETTINGS, (i - first) % BUCKET_SETTINGS);
        // Its Hue does nothing while its pours take random colours.
        return k < n && !(j == 0 && vals[first + k * BUCKET_SETTINGS + RANDOM] > 0.5);
    }
    match SETTINGS[i].name {
        "lamp_direction" | "lamp_height" | "reflect" | "flake_reflect" | "clear_thin" => lamp,
        "film_hue" | "film_saturation" | "film_brightness" => vals[S::FILM_OPACITY as usize] > 0.0,
        "iri_thickness" | "iri_index" | "iri_depth" | "iri_stretch" | "iri_carried"
        | "iri_evens" | "iri_drain" => vals[S::IRI_LIGHT as usize] > 0.0,
        "surface_strength" | "surface_size" | "surface_finger" => pattern,
        "wave" => vals[S::COMPRESSIBLE as usize] > 0.5,
        _ => true,
    }
}
