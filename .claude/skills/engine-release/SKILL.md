---
name: engine-release
description: Release a new engine version and send it into the apps. Use after a merge to main that bumps engine/VERSION, or when Olex wants a released engine in an app.
---
# Release the engine

Releases run on the PC (`.agents/docs/pc.md`) when it is online, else in CI. Don't ask Olex which.

1. Hand a PC Remote Control session in `D:\dev\modules`, with `main` checked out at `origin/main`, one command:
   ```
   bash engine/release.sh release
   ```
   It tags the engine `engine-v<VERSION>` and starts `phone-engine.yml`, which signs and publishes the build Olex tested for each app's "Update engine" (not one that needs an app change). It changes no app. It stops when the full checks haven't passed on this engine: they run right after the merge (step 5), so wait for them.
2. Send it into the apps (below).
3. Run `bash tools/module-status.sh` and post its lines.

With the PC offline, or when Olex says "CI": run `module-tags.yml` by hand instead (`gh api -X POST repos/oleroma/modules/actions/workflows/module-tags.yml/dispatches -f ref=main`); it starts `sync-engine.yml`, which does the same.

# Send a released engine into the apps

"When the engine changes" in `AGENTS.md` says which way. Neither builds the engine again.

- **The app must change too** (its API number changed, or the changelog's `Needs an app change:` line names it): with the release's tag checked out on the PC, `bash engine/send.sh <app>` (`oryx-win`, `swipely` or `Wall`) opens or updates the "Engine <version>" PR in the app. Message the app's project the PR's link and what the app has to change: it makes the change on the PR's branch, builds it, and merges it when Olex says so there.
- **The app stays the same**: ask Olex with a decision card, unless he already said: "Did you test engine <version> with Update engine?" One answer counts for all these apps.
  - Tested: `bash engine/send.sh --tested <app>` for each. It goes straight to the app's main, without a build. If the app has to change after all, the script opens a PR instead.
  - Not tested: ask him to tap "Update engine" and try it, and wait. Send it once he says it's good.

Never build an app from here. With the PC offline, or when Olex says "CI", start `sync-engine.yml` instead of `send.sh`: `gh api -X POST repos/oleroma/modules/actions/workflows/sync-engine.yml/dispatches -f ref=engine-v<version> -f "inputs[apps]=<app> <app>" -F "inputs[tested]=true"` (without `tested` for a PR).
