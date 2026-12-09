---
name: engine-release
description: Send a new engine version to the apps. Use after a merge to main that bumps engine/VERSION.
---
# Send an engine release

Releases run on the PC (`.agents/docs/pc.md`), never from the cloud, unless Olex says "CI".

1. Hand a PC Remote Control session in `D:\dev\modules`, with `main` checked out at `origin/main`, one command per app in `engine/apps.json` (today `oryx-win`, `swipely` and `Wall`):
   ```
   bash engine/send.sh --tag <app>
   ```
   The first run tags `engine-v<VERSION>`; each run tests the engine, builds what the app takes (Rust source or `engine.aar`), and opens or updates the "Engine <version>" PR in that app.
2. Post the PR links. Apps update only when Olex merges those PRs.
3. Run `bash tools/module-status.sh` and post its lines.

When Olex says "CI": run `module-tags.yml` by hand instead (`gh api -X POST repos/oleroma/modules/actions/workflows/module-tags.yml/dispatches -f ref=main`); it tags and starts `sync-engine.yml`.
