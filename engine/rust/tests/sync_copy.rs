//! The copy of the engine an app builds from (engine/sync.sh: Cargo.toml and src/, no tests/)
//! reads as a crate: 0.19.0's Cargo.toml named a test file the copy doesn't have, and Wall and
//! Oryx couldn't build.

use std::path::Path;
use std::process::Command;

#[test]
fn the_apps_copy_of_the_engine_reads_as_a_crate() {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // Relative paths from engine/, so any bash takes them (Git Bash, or WSL's on Windows, which
    // reads neither `D:\` nor `D:/`). Into the repo's build/ folder.
    let copy = format!("../build/engine-sync-copy-{}", std::process::id());
    let synced = Command::new("bash")
        .current_dir(&engine)
        .args(["sync.sh", &copy])
        .status()
        .expect("bash runs engine/sync.sh");
    assert!(synced.success(), "engine/sync.sh failed");
    let dest = engine.join(&copy);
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
