//! Ready-made sounds, for every app that lets its user choose one: the instruments' names, the
//! starting points of a built sound, the goo's sounds an editor offers, and an app's own click.

use crate::click::INSTRUMENTS;

/// What the instruments are called, in [`INSTRUMENTS`]' order.
pub const LABELS: [&str; INSTRUMENTS.len()] = [
    "Metal click",
    "Sine",
    "Triangle",
    "Square",
    "Saw",
    "Noise",
    "Pluck",
    "Wood",
    "Bell",
    "Glass",
    "Soft tone",
    "Built",
];

/// A starting point for a built sound (the instrument "built"): its tone, every number in % but the
/// partials, and the click's settings round it, each free to change after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    pub id: &'static str,
    pub label: &'static str,
    /// Partials (1 to 8), tilt, hollow, stretch, damping, noise.
    pub tone: [i32; 6],
    pub sharpness: i32,
    pub ring: i32,
    pub body: i32,
    pub attack_ms: i32,
}

const fn recipe(
    (id, label): (&'static str, &'static str),
    tone: [i32; 6],
    [sharpness, ring, body, attack_ms]: [i32; 4],
) -> Recipe {
    Recipe {
        id,
        label,
        tone,
        sharpness,
        ring,
        body,
        attack_ms,
    }
}

pub const RECIPES: [Recipe; 11] = [
    recipe(("soft", "Soft tone"), [3, 10, 0, 0, 50, 0], [30, 45, 0, 4]),
    recipe(("wood", "Wood"), [4, 40, 70, 45, 100, 25], [45, 30, 15, 0]),
    recipe(("pluck", "Pluck"), [8, 60, 0, 2, 60, 20], [60, 55, 10, 0]),
    recipe(("piano", "Piano"), [8, 50, 20, 8, 45, 10], [55, 70, 20, 0]),
    recipe(("bell", "Bell"), [7, 55, 0, 60, 25, 5], [50, 95, 0, 0]),
    recipe(("glass", "Glass"), [4, 45, 0, 100, 40, 8], [60, 85, 0, 0]),
    recipe(
        ("metal", "Metal click"),
        [5, 75, 0, 40, 80, 100],
        [70, 10, 35, 0],
    ),
    recipe(("sine", "Sine"), [1, 0, 0, 0, 0, 0], [40, 50, 0, 0]),
    recipe(
        ("triangle", "Triangle"),
        [8, 22, 100, 0, 0, 0],
        [50, 50, 0, 0],
    ),
    recipe(("square", "Square"), [8, 65, 100, 0, 0, 0], [50, 50, 0, 0]),
    recipe(("saw", "Saw"), [8, 65, 0, 0, 0, 0], [50, 50, 0, 0]),
];

/// The recipe nearest instrument `id`, for a sound set before it could be built.
pub fn nearest(id: &str) -> &'static Recipe {
    let id = match id {
        "ratchet" | "noise" => "metal",
        other => other,
    };
    RECIPES.iter().find(|r| r.id == id).unwrap_or(&RECIPES[0])
}

/// The goo's sounds an editor offers, each off, as entries of a setup's bank (`spec/sound/SETUP.md`).
pub const SOUNDS: &str = include_str!("sounds.json");

/// App `app`'s own click, as a setup, where the engine has one.
pub fn of_app(app: &str) -> Option<&'static str> {
    match app {
        "oryx-win" => Some(include_str!("oryx-win.json")),
        _ => None,
    }
}

/// All of it as JSON: `{"instruments":[{"id","label","recipe"}],"recipes":[{"id","label","tone":[partials,
/// tilt, hollow, stretch, damping, noise],"sharpness","ring","body","attack"}],"sounds":[…]}`; an instrument's
/// `recipe` is the one [`nearest`] it.
pub fn json() -> String {
    // (Names of the engine's own: nothing in them to escape.)
    let named = |id: &str, label: &str| format!("\"id\":\"{id}\",\"label\":\"{label}\"");
    let instruments: Vec<_> = INSTRUMENTS
        .iter()
        .zip(LABELS)
        .map(|(id, label)| {
            let recipe = nearest(id).id;
            format!("{{{},\"recipe\":\"{recipe}\"}}", named(id, label))
        })
        .collect();
    let recipes: Vec<_> = RECIPES
        .iter()
        .map(|r| {
            format!(
                "{{{},\"tone\":{:?},\"sharpness\":{},\"ring\":{},\"body\":{},\"attack\":{}}}",
                named(r.id, r.label),
                r.tone,
                r.sharpness,
                r.ring,
                r.body,
                r.attack_ms
            )
        })
        .collect();
    format!(
        "{{\"instruments\":[{}],\"recipes\":[{}],\"sounds\":{}}}",
        instruments.join(","),
        recipes.join(","),
        SOUNDS.trim()
    )
}

#[cfg(test)]
mod tests {
    use super::super::json;
    use super::*;
    use crate::bank::json::Json;
    use crate::click::instrument_of;

    #[test]
    fn the_list_is_json_the_engine_itself_reads() {
        let j = Json::parse(&super::json()).expect("JSON");
        let all = |name: &str| j.get(name).and_then(Json::arr).unwrap().len();
        assert_eq!(
            (all("instruments"), all("recipes"), all("sounds")),
            (INSTRUMENTS.len(), RECIPES.len(), 6)
        );
        let sounds = Json::parse(SOUNDS).unwrap();
        for s in sounds.arr().unwrap() {
            let inst = s.get("instrument").and_then(Json::str).unwrap();
            assert!(INSTRUMENTS.contains(&inst) && s.get("on") == Some(&Json::Bool(false)));
            let trigger = s.get("trigger").and_then(Json::str).unwrap();
            assert!(json::trigger_of(trigger).is_some(), "{trigger}");
        }
        // Every effect of theirs is one the bank keeps.
        let setup = format!("{{\"bank\":{{\"sounds\":{SOUNDS}}}}}");
        let read = json::setup(&setup).expect("a setup");
        let told = SOUNDS.matches("\"signal\"").count();
        let kept: usize = read.bank.sounds.iter().map(|s| s.effects.len()).sum();
        assert_eq!((read.bank.sounds.len(), kept), (6, told));
    }

    #[test]
    fn an_old_instrument_has_a_recipe() {
        assert_eq!(nearest("noise").id, "metal");
        assert_eq!((nearest("bell").id, nearest("none").id), ("bell", "soft"));
    }

    #[test]
    fn oryxs_click_is_a_setup() {
        let s = json::setup(of_app("oryx-win").unwrap()).expect("a setup");
        assert_eq!(
            instrument_of(&s.click.tuning.instrument),
            instrument_of("soft")
        );
        assert!(of_app("none").is_none());
    }
}
