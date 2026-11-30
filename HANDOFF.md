# Handoff: shared modules repo (oleroma/modules)

From the Pipeline project's Rulesetter thread, 2026-11-30. Olex wants the modules work to go on in its own project.

## What the repo is
- `oleroma/modules`, private, on the PC at `D:\dev\modules`. Created 2026-11-30.
- Holds code shared across Olex's apps, one folder per module. Releases use per-module tags such as `goo-v1.2.0`.
- `MODULES.md` maps each module to the repos that use it. `PARITY.md` tracks feature parity, especially between oryx and oryx-win.
- The apps it targets are Android and Windows, with Linux later and never macOS. swipely and oryx are Kotlin, oryx-win is Rust. So a module is: a spec, shared test cases, a Kotlin implementation and a Rust implementation.
- Proposed order: glow, goo (after oryx-win's stable-prompt-lines merges), quickcalc, iconpacks.
- No app code changes until Olex says go.

## The question Olex asked
Can one repo build and check every module? Yes:
- **Public:** CI is free on every runner. Kotlin tests run on Linux, Rust tests on Linux plus a Windows runner for the Windows-only parts. Each module's shared test cases run against both implementations on every push.
- **Private:** the same CI uses his 2,000 free minutes a month, and Windows counts double. Kotlin and plain Rust tests could run in the cloud session instead. Windows-only parts still need Windows CI or the PC.
- oryx-win went public on 2026-11-30 for free Windows CI, after a clean gitleaks scan of its full history.
- Decision for Olex: modules public or private. If public, scan the history the same way first, then turn on secret scanning, push protection and Dependabot alerts.

## Joining the shared pipeline
Not onboarded yet. It needs:
- The shared rules and scripts: Rulesetter adds `modules` to `sync-agents.sh` and `harvest-rules.sh` and syncs them in.
- Its own hooks in `.agents/hooks/`: `quick-test` (fast unit tests); `full-check` (all shared test cases on both implementations, warnings as errors); `build` (modules makes no app: pick a build file such as a per-module source archive, or ask Rulesetter for a "no build file" mode).
- `.github/workflows/fallback.yml` with a Linux plus Windows matrix for the Rust side; `cache.yml` if builds are slow.
- Then Olex tells Rulesetter "add modules to managed repos".

## How things work here
- Rules live in each repo's `AGENTS.md`. Shared rule changes go through Rulesetter, with Olex's OK on the exact change first.
- Shared rules now on main (2026-11-30): build modes (private repos build on PC else CI, public in CI); "Other: " commits under "Other features"; new repos private by default; PC installs check out the feature branch; agents ask before switching to rules changed on main.
- Olex wants no paid services at all. Never suggest a self-hosted GitHub runner.
