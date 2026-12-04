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
Olex (2026-12-04): all six steps on one branch (`cleanup`, PR 29), built once, tested, merged.
Each step below is ticked with what it came to.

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

## Done (PR 29, engine 0.16.1)
- [x] 1. Baseline: cloud `cargo test` 120 passed (1 ignored) on main cf4fca2; PC full-check result
  in PR 29. A scratch golden-state test (not committed: it hashes the whole inner state of the
  liquid, the host, sound, gel body, governor, slosh and blocks over random scenes) recorded main
  and showed every later commit bit for bit the same.
- [x] 2. Limits: `clippy.toml` at the repo root (complexity 20, 100 lines, as oryx-win), and
  `[lints.clippy]` in `engine/rust`, `engine/android` and `engine/dll`. No function is allowed by
  name: all were split. The generated shader code (`look/goo.rs`, from `shader/goo.look`) is
  exempt through the generator, so the look's one source stays as written.
- [x] 3. Every function past the limits split (31 at the start), each checked against the golden
  state and the reference tests.
- [x] 4. `fluid.rs` (now `fluid/`: mod, step, flow, sparkles, surface, ink) and `sound.rs` (now
  `sound/`: mod, voice, wobble, room, goo_bank, mixer). `link.rs` and `bank/mixer.rs` stay whole
  (under 1,200 lines, one part each).
- [x] 5. Style in the code touched: named constants, `match` for chained ifs, early returns.
- [x] 6. Tests: `fluid_matches_swipely`, the link, sound, feedback and slosh references, and the
  Java bridge's `FluidReference` and `SoundReference` mains split into helpers. The Kotlin
  `spec/refgen` stays as is: it is swipely's code run to write the references, and changing it
  would need a fresh run against swipely to show the references don't move.
