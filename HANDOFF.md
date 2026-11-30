# Handoff: shared modules repo (oleroma/modules)

From the Pipeline project's Rulesetter thread, 2026-11-30. Olex wants the modules work to go on in its own project.

## What the repo is
- `oleroma/modules`, private, on the PC at `D:\dev\modules`. Created 2026-11-30.
- Holds code shared across Olex's apps, one folder per module. Releases use per-module tags such as `goo-v1.2.0`.
- `MODULES.md` maps each module to the repos that use it. `PARITY.md` tracks feature parity, especially between oryx and oryx-win.
- The apps it targets are Android and Windows, with Linux later and never macOS. swipely and oryx are Kotlin, oryx-win is Rust. So a module is:
  - a spec,
  - shared test cases,
  - a Kotlin implementation and a Rust implementation.
- Proposed order: glow, goo (after oryx-win's stable-prompt-lines merges), quickcalc, iconpacks.
- No app code changes until Olex says go.

## The question Olex asked
Can one repo build and check every module? Yes:
- **Public:** CI is free on every runner. Kotlin tests run on Linux, Rust tests on Linux plus a Windows runner for the Windows-only parts. Each module's shared test cases run against both implementations on every push.
- **Private:** the same CI uses his 2,000 free minutes a month, and Windows counts double. Kotlin and plain Rust tests could run in the cloud session instead. Windows-only parts still need Windows CI or the PC, and Olex wants his PC free.
- oryx-win went public on 2026-11-30 for exactly this reason: free Windows CI. Its full history was scanned with gitleaks first and came up clean.
- Decision for Olex: modules public or private. If public, scan the history the same way first, then turn on secret scanning, push protection and Dependabot alerts.

## Joining the shared pipeline
The repo isn't onboarded yet. To join, it needs:
- The shared rules and scripts. Rulesetter adds `modules` to the managed list in `sync-agents.sh` and `harvest-rules.sh` and syncs them in.
- Its own hooks in `.agents/hooks/`:
  - `quick-test`: fast unit tests.
  - `full-check`: all shared test cases on both implementations, warnings as errors.
  - `build`: modules makes no app. Either pick a build file (such as a per-module source archive for tagged releases) or ask Rulesetter for a "no build file" mode, because the shared scripts expect `build-file:` lines today.
- `.github/workflows/fallback.yml`, with a matrix of Linux plus Windows for the Rust side. The shared scripts need it. Add `cache.yml` too if builds are slow.
- Then Olex tells Rulesetter "add modules to managed repos", as was done for idletrim and cap-compress.

## How things work here (so nothing is re-asked)
- The rules live in each repo's `AGENTS.md`. Changes to the shared rules go through Rulesetter, with Olex's OK on the exact change first.
- Pending Rulesetter proposals that may affect modules:
  - PC-free mode: builds away from the PC by default.
  - "Other: " commits under "Other features" in release notes.
  - New repos private by default.
- Olex wants no paid services at all. Never suggest a self-hosted GitHub runner.
