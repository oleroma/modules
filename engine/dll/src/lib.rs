//! The engine as a file an app loads, and swaps while it runs: `engine_dll.dll`, copied next to
//! oryx-win as `engine.dll` by `engine/dev.sh`. All it does is hand out the engine's table
//! (`engine::link::api`); the app's own built-in engine takes over whenever the file is missing,
//! speaks another version, or fails a call.

/// The engine's table ([`engine::link::Api`]).
#[no_mangle]
pub extern "C" fn engine_api() -> *const engine::link::Api {
    engine::link::api()
}
