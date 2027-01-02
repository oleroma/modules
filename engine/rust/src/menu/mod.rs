//! A menu drawn whole by the engine: Swipely's panels and fans, their goo and its look, backplates and
//! shadows, icon backgrounds, icons, letters and labels, each level in its order, some dimmed. The app
//! works out where everything is, and makes a picture once of each icon, letter and label; each frame it
//! hands over a list of what shows ([`list`]). [`draw::Menu`] draws it on the graphics chip, with the
//! dot's liquid ([`draw::Water`]) in the goo.

pub mod draw;
pub mod goo;
pub mod list;
pub mod outlines;
pub mod tiles;
