//! The copy of the engine an app builds from (engine/sync.sh: Cargo.toml and src/, no tests/)
//! reads as a crate: 0.19.0's Cargo.toml named a test file the copy doesn't have, and Wall and
//! Oryx couldn't build.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The first bash on the PATH. On Windows, `Command::new("bash")` looks in System32 first and
/// finds WSL's bash, which sees neither the PC's drives nor its git; the PATH's is Git Bash's.
fn bash() -> PathBuf {
    let names = ["bash.exe", "bash"];
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|dir| !dir.to_string_lossy().to_lowercase().contains("system32"))
        .flat_map(|dir| names.map(|n| dir.join(n)))
        .find(|p| p.is_file())
        .expect("bash on the PATH")
}

#[test]
fn the_apps_copy_of_the_engine_reads_as_a_crate() {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // Relative paths from engine/, which every bash reads the same. Into the repo's build/ folder.
    let copy = format!("../build/engine-sync-copy-{}", std::process::id());
    let synced = Command::new(bash())
        .current_dir(&engine)
        .args(["sync.sh", &copy])
        .status()
        .expect("bash runs engine/sync.sh");
    assert!(synced.success(), "engine/sync.sh failed");
    let dest = engine.join(&copy);
    // The engine's own lock file, as an app's lock pins the copy's crates: without one, an
    // offline check picks from whatever crate versions the machine happens to have cached.
    std::fs::copy(engine.join("rust/Cargo.lock"), dest.join("Cargo.lock"))
        .expect("lock file copied");
    // Checked as a build plans it (`cargo metadata` doesn't look for the targets it names), in a
    // folder of its own so it never waits on this test run's.
    let read = Command::new(env!("CARGO"))
        .args(["check", "--lib", "--quiet", "--offline", "--manifest-path"])
        .arg(dest.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", dest.join("target"))
        .output()
        .expect("cargo runs");
    let _ = std::fs::remove_dir_all(&dest);
    assert!(
        read.status.success(),
        "the copy's Cargo.toml doesn't read: {}",
        String::from_utf8_lossy(&read.stderr)
    );
}
