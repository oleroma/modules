//! 🟥 Pushers: each does one thing to the stuff on a shape, once per step (see `engine/BLOCKS.md`).
//! Moved as is from `fluid.rs`: same loops, same order of maths.

// Kept as the loops were in fluid.rs, so the maths stays bit for bit.
#![allow(clippy::needless_range_loop)]

pub mod calm;
pub mod carry;
pub mod grip;
pub mod pile;
pub mod squeeze;
pub mod swirl_keeper;
