# Handoff: modules

## What the repo is
- `oleroma/modules`, private, on the PC at `D:\dev\modules`. Created 2026-11-30.
- Code shared across Olex's apps, one folder per module. Each module is versioned with its own tags, such as `goo-v1.2.0`.
- `MODULES.md` lists each module and the repos that use it. `PARITY.md` tracks feature parity, mainly between oryx and oryx-win.

## How a module is built
- Targets: Android and Windows now, Linux later, never macOS.
- swipely and oryx are Kotlin, oryx-win is Rust. So a module is a spec, shared test cases, and a Kotlin implementation and a Rust implementation that both pass those cases.
- Extract only what two apps already share. Platform rendering and input stay in each app.

## Proposed order
1. glow
2. goo, after oryx-win's `stable-prompt-lines` branch merges
3. quickcalc
4. iconpacks

No app code changes until Olex says go.

## Open decision
The repo stays private for now. Making it public would give free CI, including Windows runners. If Olex chooses that, scan the history for secrets first.
