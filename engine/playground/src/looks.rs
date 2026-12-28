//! The looks the page starts from: each app's values for the engine's settings.

use engine::host::perf::Level;
use engine::host::settings::{self, S, SETTINGS};
use engine::host::{gas, profile};

/// An app whose look the page starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Swipely,
    OryxWin,
    /// Wall's Vinyl: the gas, as the engine's own looks have it (`gas::looks`).
    Vinyl,
}

/// The page's shapes (Shape › Shape's choices) for the apps with a liquid.
const CIRCLE: f32 = 0.0;
const ORYX_INPUT: f32 = 3.0;

impl Look {
    pub const ALL: [Look; 3] = [Look::Swipely, Look::OryxWin, Look::Vinyl];

    /// The engine's settings as the app has them, in [`SETTINGS`]' order.
    pub fn values(self) -> Vec<f32> {
        let shaped = |app, shape| {
            let mut vals = profile::values(app).unwrap_or_else(gas::gas_defaults);
            vals[S::SHAPE as usize] = shape;
            vals
        };
        match self {
            Look::Swipely => shaped("swipely", CIRCLE),
            Look::OryxWin => shaped("oryx-win", ORYX_INPUT),
            Look::Vinyl => self.starts().swap_remove(0).vals,
        }
    }

    /// Its named values to start from, the first those it opens with ([`Look::values`]).
    pub fn starts(self) -> Vec<gas::Look> {
        match self {
            Look::Swipely | Look::OryxWin => Vec::new(),
            Look::Vinyl => gas::looks(),
        }
    }

    /// Whether engine setting `s` can do anything in this look's fluid.
    pub fn uses(self, s: &settings::Setting) -> bool {
        match self {
            Look::Swipely | Look::OryxWin => settings::liquid_uses(s.name),
            // A gas steps once a frame and carries no sparkles.
            Look::Vinyl => {
                let steps = s.name.ends_with("_steps") || s.name.ends_with("_sparkles");
                gas::uses(s.name) || (s.group == "Performance" && !steps && s.name != "brake")
            }
        }
    }
}

/// Whether setting `i` does anything now, with the look's settings `vals` running at `level`: the
/// other levels' settings wait until Power picks them.
pub fn acts(look: Look, i: usize, vals: &[f32], level: Level) -> bool {
    let name = SETTINGS[i].name;
    let of_level = match name {
        "detail" => Some(Level::Balanced),
        _ => [
            ("light_", Level::Light),
            ("saver_", Level::Saver),
            ("balanced_", Level::Balanced),
            ("smooth_", Level::Smooth),
            ("ultra_", Level::Ultra),
        ]
        .into_iter()
        .find(|(start, _)| name.starts_with(start))
        .map(|(_, l)| l),
    };
    // The page holds its frame rate, so what slows it down never comes in.
    name != "brake"
        && of_level.is_none_or(|l| l == level)
        && match look {
            Look::Swipely | Look::OryxWin => settings::shown(i, vals),
            Look::Vinyl => gas::all()
                .find(|&s| s as usize == i)
                .is_none_or(|s| gas::acts(s, vals)),
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_a_gas_runs_on_is_on_vinyls_page_and_every_liquids_on_the_liquids() {
        for s in SETTINGS {
            assert!(!gas::uses(s.name) || Look::Vinyl.uses(s), "{}", s.name);
            assert_eq!(settings::liquid_uses(s.name), Look::Swipely.uses(s));
        }
    }

    #[test]
    fn only_the_running_levels_settings_act() {
        let vals = Look::Swipely.values();
        let acts = |s: S| acts(Look::Swipely, s as usize, &vals, Level::Balanced);
        assert!(acts(S::DETAIL) && acts(S::BALANCED_FPS) && acts(S::POWER) && acts(S::NU));
        assert!(!acts(S::ULTRA_DETAIL) && !acts(S::LIGHT_FPS));
        // "light_" is a level's; the lamp's settings are the Light group's.
        assert!(acts(S::LAMP));
    }
}
