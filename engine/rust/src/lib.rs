//! The shared simulation engine. swipely's Kotlin engine is the reference: each part here is a port
//! that must reproduce swipely's traces (`engine/spec`). No platform code.

pub mod body;
pub mod feedback;
pub mod physics;
pub mod taps;
pub mod trail;
