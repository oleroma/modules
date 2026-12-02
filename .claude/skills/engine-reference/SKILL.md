---
name: engine-reference
description: Regenerate the engine's reference cases from swipely's Kotlin. Use when swipely's goo code changed, or a spec/<part>/SOURCE commit is out of date.
---
# Regenerate the engine reference

The reference is swipely's own code run on the scenes in `engine/spec/<part>/scenes.txt`. Needs a JDK and `kotlinc` on the `PATH`, and a swipely checkout at the commit to match.

1. `engine/spec/refgen/run.sh <swipely checkout>`: `extract.py` copies the needed swipely files unchanged, `run.sh` compiles and runs them, and writes `engine/spec/<part>/<scene>.csv` and `SOURCE` (the swipely commit).
2. `cd engine/rust && cargo test`, then `bash engine/android/test-host.sh` for the bridge.
3. If a test fails, the Rust has to follow swipely, not the other way round. Commit the new CSVs, `SOURCE` and the fix together, and say in the commit which swipely commit it matches.
