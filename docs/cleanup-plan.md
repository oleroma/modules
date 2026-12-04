# Code cleanup plan

Bring modules up to the shared code rules: AGENTS.md step 2 (read `.agents/docs/style.md` before
writing code, every bug fix adds a test, scratch files go in `build/`) and complexity limits in the
full checks. One feature branch per step. Refactors only: behaviour doesn't change, and the tests
pass before and after. Show Olex each step's plan before starting it, and tick steps off here as they merge.

Changes here reach oryx-win and swipely through the release PRs, so keep each step behaviour-free:
the reference traces in `engine/spec/` must come out identical before and after.

## Where it stands (audit of main, 2026-12-04)
- Stray files: none. Nothing built or scratch is committed. `engine/PLAN.md`,
  `SWIPELY-RUST-CORE.md` and `ORYX-WIN-PARITY.md` are planning notes: check they're still current.
- Complexity (Rust): 1,651 functions; 26 over 100 lines, 26 with CCN over 25, 59 with more than 6
  parameters. Worst: `step` (`fluid.rs`, 373 lines, CCN 86), `look` (`goo.rs`, 215 lines, CCN 72),
  `fluid_matches_swipely` (test, 192 lines, CCN 58).
- Complexity (Kotlin/Java reference generators and tests): `Fluid.kt x` (`spec/refgen`, 118 lines,
  CCN 61), `SoundReference.main` and `FluidReference.main` (Java tests, CCN 56-58).
- Huge files: `sound.rs` 2,574 lines, `fluid.rs` 2,458, `link.rs` 1,200, `mixer.rs` 1,176.
- Style: about 539 lines with bare numbers, 36 ifs nested 6+ levels.
- Tests: 6,790 lines of tests for 32k lines of code. 4 of 7 fix commits since October added a test.
- Cloud run (2026-12-04), `engine/rust`: `cargo test` passes (120 tests), `cargo clippy
  --all-targets -D warnings` is clean. With clippy's default complexity limits turned on (cognitive
  complexity 25, 100 lines), clippy gives 8 complexity and 23 length warnings, 5 of them in
  test files. The engine ones are in `fluid.rs`, `sound.rs`, `goo.rs`, `mixer.rs`, `sim.rs`, `body.rs`, `governor.rs`,
  `host/mod.rs`, `pushes.rs`, `slosh.rs`, `presets.rs`, `sources.rs`, `squeeze.rs`.
- Not run: `engine/dll`, `engine/android` (needs the Android NDK) and the Kotlin `refgen`.

## Plan
1. **Baseline.** Run full-check on the PC on main and note the result, so later steps can show
   nothing broke.
2. **Complexity limits in full-check** (a Cargo.toml change, but it changes what full-check fails
   on: Olex tests it himself). Turn on `cognitive_complexity` and `too_many_lines` as warnings in
   each crate's Cargo.toml `[lints.clippy]` (clippy already runs with `-D warnings`), with loose
   limits in `clippy.toml` so today's code passes. Allow today's worst offenders by name
   (`#[allow]` with a one-line reason) rather than raising the limits for everyone.
3. **Split the worst functions,** one module per branch, worst first: `fluid.rs step`, then
   `goo.rs look`, then `sound.rs` and `mixer.rs`. The reference tests cover these closely; add a
   test first where one doesn't. After each, remove its `#[allow]`, lower the limits, and release
   so the apps get it.
4. **Split the huge files** (`sound.rs`, `fluid.rs`) by responsibility while doing step 3.
5. **Style pass** per area, alongside step 3: named constants for bare numbers, `match` for nested
   ifs, early returns. Don't churn code you aren't otherwise touching.
6. **Test code:** split `fluid_matches_swipely` and the Java reference mains into smaller cases
   once the engine steps are done.
