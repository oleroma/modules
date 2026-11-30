# swipely: move onto the single Rust core

Written 2026-11-30 in the modules project, for the swipely thread (second version: the engine now arrives as
a built library). Olex hands this over, the swipely thread does it task by task, Olex tests each build on
the phone, and the result goes back to the modules project as `D:\dev\modules\parity\RESULT-swipely.md`.

**Goal:** swipely's goo runs on the shared Rust engine instead of its own Kotlin, **and nothing gets worse**:
the same motion, picture, sound and speed. oryx-win already runs the first engine parts on Windows, and Olex is
happy with its parity. swipely now takes the same parts, so both apps run one core.

**The bar** (Olex): at least as good as swipely today, on every count:
- **The same numbers.** On the phone, the Rust parts give swipely's Kotlin results (bit for bit, where the
  tests already show that on the PC).
- **The same feel.** Olex can't tell the Rust engine from the Kotlin one by eye, touch or ear.
- **The same cost or less.** Frame time, app start and APK size are no worse in any way Olex would notice (task 5).

**How to work** (Olex's rules): follow swipely's `AGENTS.md`. **One branch, separate commits per task**, one
PR, a build after each task for Olex to test, and **no merge until Olex says "merge"**. The Kotlin engine stays
in the app, unchanged, as the reference and the fallback, until Olex decides to drop it (not in this handoff).

---

## 1. How the engine reaches swipely

**swipely doesn't build Rust.** modules builds the engine and sends it:

- On every merge to modules `main` that changes the engine, modules' `sync-engine` workflow opens a PR in
  swipely named **"Engine `<commit>`"** on branch **`engine-sync`**, or updates it if one is already open. It adds or
  replaces `app/libs/engine/`:
  - `engine.aar`: the engine and its JNI bridge for **arm64-v8a**, and the Java classes `oleroma.engine.*`;
  - `ENGINE_VERSION`: the modules commit (also `oleroma.engine.Version.COMMIT` in code);
  - `spec/`: the engine's reference scenes and **swipely's own traces** for them (for task 3; not packaged).
- **That PR is the one branch for this work.** Commit swipely's changes for each task onto `engine-sync`, as
  the app commits that the engine needs. When the engine changes again while the PR is open, the next sync adds
  its commit **on top of** yours, never replacing them. If swipely's scripts can only work on a branch they
  made themselves, ask Olex before working around it.
- **Never edit `app/libs/engine/` by hand.** If the engine needs a change (an API that's awkward from Kotlin, a
  missing value), write it down for the modules project (task 6). The change is made there and comes back
  through the next sync.

The bridge's shape (already built and tested in modules):
- `oleroma.engine.Engine.available()` loads the library **the first time it's called** (never at app start),
  returns false if it couldn't, and `failure()` says why. Fall back to Kotlin when it's false.
- `oleroma.engine.GelBody` is swipely's `GooBody` with the same methods and values: `configure`,
  `rimSprings`, `kick(way, gain, carry, top, lobes, breathes)`, `push(float[6])`, `tug`, `reset`,
  `advanceTo(now)`; `getSwing/SwingVel/Flat/FlatVel`, `rim(k)`, `rimVel(k)`, `getAwake`, `getEnergy`,
  `getLevel`, `getRimHz`, `getHz`, `getSettleMs`, `getKicks`, `getWay`, `getGain`, `getSwingQuad`,
  `getFlatQuad`; static `afterKick`, `limit`; the same constants. Each changing call is one JNI call, and the
  engine then writes the whole state into a direct buffer that the getters read, with no JNI call per value and no
  allocation. `close()` frees it, and so does the garbage collector.
- Through these Java classes, the reference scenes match swipely's Kotlin **bit for bit** (9,595 of 9,595
  values, on the PC).

**What the engine has today:** the gel body (`GelBody` = `GooBody`). The trail (`GooTrail`) and the goo
physics (`GooPhysics`) are ported and proven too (bit for bit, or one ulp in one trail value), but they're on the
modules `goo-parity` branch with oryx-win's work. They reach swipely as the next "Engine" PR once they're on
modules `main`, with their Java classes added to the bridge then. The liquid, sound, lighting and the rest follow
the same way, as oryx-win's parity work ports them.

**swipely doesn't port engine parts.** Each part is ported once, in modules, against swipely's Kotlin as
the reference.

---

## 2. Before task 1 (Olex)

1. Merge modules PR #2 (the sync), and add the secret `ENGINE_SYNC_TOKEN` to modules: a token with
   Contents and Pull requests (read and write) on swipely and oryx-win only. The first "Engine" PR then opens
   in swipely by itself (or run the workflow by hand in modules: Actions → Sync engine to apps → Run).
2. swipely `goo-sound`: on 2026-11-30 it was 27 commits ahead of `main` and not merged. Merge it first, so
   the Engine PR (made from `main`) has it. Otherwise, ask Olex.

---

## 3. Tasks, in order (one commit or more each, on `engine-sync`)

### Task 1: take the library in

- `implementation(files("libs/engine/engine.aar"))` in `app/build.gradle.kts`. Only arm64-v8a is in it. If the
  build also packages other ABIs, restrict to `abiFilters += "arm64-v8a"` (minSdk 36, Olex's phone).
- The library loads only when the Rust engine is first used, so it doesn't load at app start or in services
  that never show a menu.
- **Olex checks:** the build installs and behaves exactly as before (Kotlin is still the engine). Note the
  APK size before and after.

### Task 2: one interface, two engines, and the switch

- swipely reads the gel body in many places: `GooTrail` makes it (`val body = GooBody()`),
  `FeedbackEngine.bind(t.body)` reads its fields for the sound and the haptics, and `MenuModel`, `Levels`,
  `Panels`, `Fans`, `Sweep`, `GooPass`, `BounceTaps`, `SurfaceMotion` and `EngineSleep` read what follows from it. Put a small
  interface (for example `GelBodyView`) in front of what they use. The Kotlin `GooBody` implements it as it is,
  with no change to its maths, and a thin adapter over `oleroma.engine.GelBody` implements it too.
- **The engine switch:** a hidden developer setting (not in search or backups) with **Kotlin** (default),
  **Rust** and **Shadow**. Shadow runs both engines side by side on the same calls, draws the Kotlin one, and records the
  largest difference per value and the frame it happened on, in a small ring that a debug screen or `adb logcat`
  shows. The switch is read when a swipe starts, never during one. Rust or Shadow fall back to Kotlin if
  `Engine.available()` is false.
- **Olex checks:** on Kotlin, nothing has changed.

### Task 3: the gel body on Rust, proven on the phone

- With the switch on **Rust**, every gel body comes from the engine. Everything around it (the trail's
  head and tail, the liquid, sound, haptics) stays Kotlin and reads the body through the interface.
- **The same numbers on the phone:** an instrumented test (or a debug action that writes a report) runs
  `app/libs/engine/spec/body/scenes.txt` through `oleroma.engine.GelBody` on the phone and compares every value
  with swipely's traces in the same folder (`*.csv`). The modules-side runner,
  `engine/android/test/BodyReference.java`, shows the ops and columns. The target is bit for bit, as on the PC.
  That proves arm64 Rust gives swipely's numbers.
- **Shadow in real use:** with the switch on Shadow, Olex swipes normally for a while (all menus, fans, panels,
  sweep, fast runs, reversals). The differences should be none, or no larger than the scene test showed.
- **Olex compares** Kotlin against Rust on the same swipes: overshoot, landing flatten, rim wobble, the
  snap flash, Bounce taps, and the wobble in the click sound (it follows the body).

### Task 4: tests in the repo

- The same scene check as a JVM unit test is not possible (the `.aar` holds only the arm64 library). Keep it as
  an instrumented test, and add a JVM test that `GooBody` and the interface adapter agree on the methods used.
- Don't skip or loosen any existing test.

### Task 5: speed and size (snappy)

Measure on Olex's phone, Kotlin against Rust, at each quality preset:
- time spent in gel body calls per frame (all open levels, a big sweep), median and 99th percentile over a long
  swipe, from `System.nanoTime()` round the calls;
- frames over budget in fast swipes (`adb shell dumpsys gfxinfo app.swipely`);
- cold start to the first swipe, and APK size.
Rust must be no slower than Kotlin. If the JNI calls cost too much (many bodies, many calls a frame), write down
what a batched call should look like (for example, all of a frame's bodies in one call) for the modules project.
Don't loosen the bar.

### Task 6: the result for the modules project

Write `D:\dev\modules\parity\RESULT-swipely.md`:
- the on-device scene result (bit for bit or how many ulps, per scene);
- what Shadow recorded in Olex's use;
- the numbers from task 5;
- what Olex found by feel, sight and sound with Rust;
- what the bridge should change for Android (missing values, calls that should be batched, the interface
  swipely needed);
- the engine commit (`ENGINE_VERSION`), and swipely's PR and build.

---

## 4. Next (not part of this handoff)

The trail and the goo physics come in the next Engine PR once they're on modules `main`. swipely then moves
them behind the same switch, with the same on-phone proof (their scenes come in `spec/trail/`). Every later part
comes the same way. When everything runs on Rust and Olex can't tell them apart, Olex decides when to retire
the Kotlin engine, and the switch with it.

## 5. Questions for Olex (ask when the task gets there)

1. Task 2: should the switch default stay Kotlin for this whole PR, or move to Rust once task 3 passes on the phone?
2. Task 5: how much APK growth is acceptable? (The stripped library should be a few hundred KB.)
