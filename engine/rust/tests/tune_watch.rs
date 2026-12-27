//! The watcher of the tune file sleeps while the engine is idle ([`engine::tune::watch`]). On its
//! own in this file: any other test reading a knob would wake it.

use engine::tune::{self, K, LOOK_EVERY};
use std::time::{Duration, Instant};

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let from = Instant::now();
    while !done() {
        assert!(from.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_idle_engine_is_not_woken_for_its_tune_file() {
    // The battery review of 2026-12-27: the watcher woke the phone's processor twice a second for
    // as long as the app ran, with nothing drawn or played.
    let dir = std::env::temp_dir().join(format!("engine-tune-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tune.json");
    std::fs::write(&file, r#"{"physics":{"ring_hz":7}}"#).unwrap();
    tune::watch(&file);
    wait_for("the file is read with the engine idle", || {
        tune::generation() == 1
    });

    // It looks no more once it saw nothing read a knob.
    std::thread::sleep(3 * LOOK_EVERY);
    std::fs::write(&file, r#"{"physics":{"ring_hz":7.25}}"#).unwrap();
    std::thread::sleep(3 * LOOK_EVERY);
    assert_eq!(tune::generation(), 1, "no look while idle");

    // The engine works again: the change is taken.
    tune::get(K::RING_HZ);
    wait_for("the change is read as the engine works", || {
        tune::generation() == 2
    });
    assert_eq!(tune::get(K::RING_HZ), 7.25);
    let _ = std::fs::remove_dir_all(&dir);
}
