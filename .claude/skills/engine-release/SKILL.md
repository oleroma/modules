---
name: engine-release
description: Release a new engine version, or send one into an app. Use after a merge to main that bumps engine/VERSION, or when Olex wants an app to build a newer engine in.
---
# Release the engine

Releases run on the PC (`.agents/docs/pc.md`), never from the cloud, unless Olex says "CI".

1. Hand a PC Remote Control session in `D:\dev\modules`, with `main` checked out at `origin/main`, one command:
   ```
   bash engine/release.sh release
   ```
   It tests and builds the engine, tags it `engine-v<VERSION>`, and starts `phone-engine.yml`, which signs and publishes the downloads for each app's "Update engine". It opens no PR and starts no build in any app.
2. If the release changes `engine::pack::API` or `engine/android/API`, apps built with the old number can't take the download: tell Olex which apps need the engine built in, and ask before sending it.
3. Run `bash tools/module-status.sh` and post its lines.

When Olex says "CI": run `module-tags.yml` by hand instead (`gh api -X POST repos/oleroma/modules/actions/workflows/module-tags.yml/dispatches -f ref=main`); it starts `sync-engine.yml`, which does the same.

# Send a released engine into an app

Only when Olex wants that app to build it in (its download can't run in the app as it is, or an app build should carry a newer built-in engine). With the release's tag checked out on the PC, `bash engine/send.sh <app>` (`oryx-win`, `swipely` or `Wall`) opens or updates the "Engine <version>" PR in that app, whose CI builds it. When Olex says "CI": `gh api -X POST repos/oleroma/modules/actions/workflows/sync-engine.yml/dispatches -f ref=engine-v<version> -f "inputs[apps]=<app>"`. Post the PR's link; the app changes only when Olex merges it.
