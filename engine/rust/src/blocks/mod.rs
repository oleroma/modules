//! The engine's building blocks (see `engine/BLOCKS.md`): shapes, stuff, pushers and outputs that
//! a recipe snaps together. The liquid in `fluid.rs` is being moved onto them one block at a time,
//! with swipely's reference scenes bit for bit after each move.

pub mod field;
pub mod grid;
pub mod look;
pub mod push;
pub mod shape;
pub mod sim;
