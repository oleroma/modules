# engine

The shared simulation engine: physics, materials, lighting, animation and sound, built to do exactly what
swipely's goo dot does today. swipely's Kotlin is the reference; this is one Rust core that oryx-win uses
first and swipely later (see [PLAN.md](PLAN.md)).

## What's here

| Part | Rust | swipely source | Reference | Status |
|---|---|---|---|---|
| Spring step and gel body | `rust/src/body.rs` (`OscStep`, `GelBody`) | `menu/FeedbackEngine.kt` (`OscStep`, `GooBody`) | `spec/body/` | matches swipely bit for bit on all 7 scenes, in Rust and through the Android bridge |
| Physics settings | `rust/src/physics.rs` (`GooPhysics`) | `menu/GooPhysics.kt` | `spec/trail/physics.csv` | matches swipely bit for bit on 8 settings, in Rust and through the bridge (`GelPhysics`) |
| Trail (head, tail, size, squash, rim lobes, liquid push, haptics cue) | `rust/src/trail.rs` (`GooTrail`) | `menu/GooTrail.kt` | `spec/trail/` | matches swipely on all 8 scenes and 12 cues, at most one unit in the last place off, in Rust and through the bridge (`GelTrail`) |
| Spring forecast and bounce taps | `rust/src/taps.rs` (`SwingAhead`, `BounceTaps`) | `menu/FeedbackEngine.kt` (`SwingAhead`), `menu/BounceTaps.kt` | `spec/taps/` | matches swipely, in Rust and through the bridge (`GelTaps`) |
| Feedback core (frame clock, finger, sound signals, snap events, body drive) | `rust/src/feedback.rs` (`Feedback`, `FingerState`, `BodyDrive`) | `menu/FeedbackEngine.kt` (`FeedbackEngine`, `FingerState`, `FeedbackSignals`, `FeedbackEvents`, `BodyDrive`) | `spec/feedback/` | matches swipely bit for bit, in Rust and through the bridge (`GelFeedback`, `GelDrive`) |
| Liquid (the 2D fluid inside the dot: flow, ink, depth, sparkles, glints, its four maps) | `rust/src/fluid/` (`FluidCore`, `FluidInput`, `FluidOutput`, `FluidLook`), `rust/src/jm.rs` (Java's maths and `java.util.Random`) | `menu/FluidSim.kt` (`FluidCore`), `menu/SurfaceMotion.kt` (`LiquidMotion`) | `spec/fluid/` | matches swipely bit for bit on all 7 scenes (every value, every map's CRC), in Rust and through the bridge (`GelFluid`) |
| Surface liquid (the dot's slosh: drift, stir, spin, squash, the shader's pattern motion) | `rust/src/slosh.rs` (`Slosh`), `rust/src/jm.rs` (`StrictMath.log`, `Random.nextGaussian`) | `menu/SurfaceMotion.kt` (`Slosh`) | `spec/slosh/` | matches swipely bit for bit on all 7 scenes, in Rust and through the bridge (`GelSlosh`) |
| Sound (struck notes, the wobble they bend with, room, low cut, mixer and limiter, the phone speaker's cut, the goo's sounds and effects) | `rust/src/sound/` (`Voice`, `WobbleFollower`, `Reverb`, `LowCut`, `SpeakerCut`, `SynthMixer`, `SoundBank`, `fx`, `offline`) | `gesture/Synth.kt`, `gesture/SynthMixer.kt`, `gesture/SoundBank.kt` | `spec/sound/` | matches swipely bit for bit on all 5 mixer scenes (413 blocks, every sample's CRC) and 4 offline notes, in Rust (apps play it through `play`: Android's `GelSound`) |
| Frame's CPU parts (the Lamp, the skin glow's shell and flare, what animates it, the engine's sleep, animation quality) | `rust/src/frame.rs` (`lamp`, `glow`, `sleep`, `quality`) | `data/Lamp.kt`, `menu/InnerFx.kt` (`InnerFx`, `GlowMotion`), `menu/EngineSleep.kt`, `menu/AnimQuality.kt` | `spec/frame/` | matches swipely bit for bit on every row (51,245 values), in Rust and through the bridge (`GelFrame`); the goo shader (`goo.agsl`) stays on the GPU, fed by these |
| Fluid on the graphics card (Wall's gas: ring grid round a shape, jets, fading gas; #17 Fluid) | `rust/src/gpu/` (`Fluid`, `Step`; feature `gpu`, wgpu) | none: from oleroma/Wall `core/wall/src/gas.rs` | `spec/blocks/FLUID.md`, `tests/gpu_fluid.rs` | moved as is: Vinyl's `wall shot` is byte-identical through it; not in swipely's library |
| An app's whole menu (panels, fans, goo, backplates, shadows, icon backgrounds, pictures, glows, dimmed levels) | `rust/src/menu/` (`Menu`, `Frame`; feature `gpu`) | `menu/GooPass.kt`, `res/raw/goo.agsl`, `menu/SoftAccent.kt` and the menu's canvas calls | `spec/menu/`, `tests/menu.rs` | 37 menus look as Swipely's own drawing, within `spec/menu/SPEC.md`'s tolerance |

The goo's look is one source, `shader/goo.look`, made by `shader/gen` into AGSL (swipely), HLSL
(oryx-win), WGSL (WebGPU: Goo lab) and Rust (drawing on the processor, the tests).

The host part, `rust/src/host/` (`engine::host`), is the engine's API: the one door every app uses
to run the liquid and draw it (settings by name, shape and zones, inputs, the clock, the look's maps
and uniforms). [API.md](API.md) is its reference and guide, with where each app still departs from it.

[`playground/`](playground/README.md) is Goo lab: the engine live in a web page (WebAssembly and
WebGPU), liquid and gas, with each app's look, every setting and named tests. Tests are shown there.

Everything else in PLAN.md is still to come.

## How apps get the engine

Apps never fetch this repo. Each engine release (`engine/release.sh release` on the PC, or
`sync-engine.yml` when the PC is offline) starts from a commit of `main`, marks it with its tag
`engine-v<version>` and publishes the signed downloads for each app's "Update engine"
([PHONE-UPDATES.md](PHONE-UPDATES.md)). It changes no app.

**An engine is built once**, by `phone-engine.yml` (`agent-build ci <branch>`, or Pipe). "Update engine", an app's PR
and the release all take that build; only a change to what the engine ships makes a new one
(`tools/same-module.sh`: docs, scripts and tests don't count). Sending and releasing never build or test. A
release needs the full checks passed on the same engine; one that was never built is built first.

**An engine that needs an app change** has a line of its own right under its version in `CHANGELOG.md`:
`Needs an app change: swipely` (or several, with commas). It then goes only to those apps, as a PR.
Neither the branch's build nor the release publishes it for "Update engine", and `engine/send.sh --tested` opens a PR
there too (`tools/app-change.sh` reads the line). The next version without the line is published as usual.

Then `engine/send.sh` on the PC (or `sync-engine.yml` with `apps="<app>"`, started on the release's tag) puts
the released engine into each app, so its next build doesn't go back to an older one:

- **Olex tested it** with "Update engine": `engine/send.sh --tested <app>` puts it on the app's `main`, without a build.
  An engine he hasn't tested waits until he has.
- **The app has to change for it** (its API number changed, or the line above names it):
  `engine/send.sh <app>` opens a PR named "Engine `<version>`" on branch `engine-sync` (or updates the open one, on top
  of any commits the app's thread added). The app's own project makes its changes there, builds it and merges it.

What each app gets:

| App | Gets | Where | Built how |
|---|---|---|---|
| oryx-win (Rust) | the engine's source (`engine/sync.sh`) | `engine/` | with the app, as a path dependency |
| swipely (Android) | `engine.aar` (`engine/android/build-aar.sh`) | `app/libs/engine/` | here, around the library `phone-engine.yml` built: the engine and its JNI bridge for arm64-v8a, and the Java classes `oleroma.engine.*` |
| Wall (Android, Rune) | the engine's source (`engine/sync.sh`), with feature `gpu` for its gas | `core/engine/` | with the app, as a path dependency |

Each copy carries `ENGINE_VERSION` (the modules commit); in the `.aar`, also `oleroma.engine.Version.COMMIT`.
Never edit the copy in an app: change the engine
here.

**Engine-only builds** (no app build): `engine/dev.sh <app>` on the PC builds only the engine from this
checkout and hands it to the running app. Swipely takes a pushed `libengine_jni.so` and restarts;
Oryx (Rune) swaps `engine.dll` while it runs (`engine/dll/README.md`). Each takes the file only while it is newer
than the app's install and speaks the same calls.

**On the phone alone** (no PC, no app build): CI builds, signs and publishes the phone's library
(`phone-engine.yml`), and Swipely's "Update engine" downloads it, checks it and restarts with it. Every
release starts it, unless the engine needs an app change. `agent-build ci <branch>`, or Pipe, starts it on a branch, to try that branch's engine: that is
this repo's build. It won't replace another open branch's
engine unless told to (`-- --replace-engine`; `engine/plan.sh` has the words and the stops).
The address, format and checks are in `engine/PHONE-UPDATES.md`.

**Testing an engine in the apps before its merge:** on the branch, with `engine/VERSION` already
bumped and built (`agent-build ci <branch>`), start `sync-engine.yml` with `test=true` (for the apps its changelog line
names, or else all; `apps="swipely Wall"` for others), or run
`engine/send.sh --test <app>` on the PC. Each app gets a PR named "TEST Engine `<version>`: don't merge" which its
own project builds. Nothing is tagged. A new commit is tested by sending it again: it goes on the
same PR. After the merge here, the release leaves that PR as it is: close it, or send the released engine
to that app, which takes TEST off the title. If the engine is still the one tested, sending leaves the PR's
commits alone, so the build that was tested is the one that gets merged
(`tools/same-module.sh` compares them). An app holds one engine at a time. A test goes on top of a
release that waits in the app's PR, if the branch has that release in it (Olex 2027-01-02: "from now we want to be able
to release unmerged engine into apps that depend on it"). Another branch's test isn't replaced. To drop a test, close
its PR.

The apps are listed in `engine/apps.json`, one line each: `repo`, `kind` (`source` for a Rust app,
`aar` for an Android app) and `dest` (the folder in the app).

Setup, once: a token with **Contents** and **Pull requests** read and write on the apps in that list only,
saved in this repo as the Actions secret `ENGINE_SYNC_TOKEN` (only `sync-engine.yml`'s send job gets it, which
builds nothing). **To add an app:** a line in `engine/apps.json`,
and the app's repo in the token's repository list.

### The Android bridge (`engine/android`)

- `src/lib.rs`: one native object per Java object, as a handle. Each call that changes it writes its whole
  state into a direct buffer the Java object shares with it (inputs that aren't single numbers go in at its
  front), so Java reads values with no JNI call each. No allocation per call.
- **Fast calls:** every per-frame call takes and gives only numbers, so on ART it runs as
  `@CriticalNative`: a plain C call, tens of ns instead of the ~0.3 µs of a JNI transition. Each class
  has its natives twice (`C` marked critical, `J` plain), the library binds both in `JNI_OnLoad`, and
  `Engine.fastCalls()` probes once which works (critical on ART; plain on a desktop JVM, or if an app
  build dropped the marks). `GelFluid.step` is plain only: it hands the graphics chip its work and may
  wait for it, and the app's garbage collector waits with a critical call. `stubs/` holds compile-time stand-ins for Android's annotations (not in
  the jar); `proguard.txt` in the `.aar` keeps the classes and marks through R8.
- `java/oleroma/engine/`: `Engine` (loads the library lazily; `available()`, so an app can fall back;
  `fastCalls()`), `Work` (how much the engine has worked, for a battery page), `GelBody` (swipely's `GooBody`: same methods and values, plus `step(now, hz, settleMs,
  tension, modeDamp, skin)`: a frame's configure, rimSprings and advanceTo in one call), `GelTrail`
  (`GooTrail`; its body is a `GelBody` view, freed with it), `GelPhysics` (`GooPhysics`, a value),
  `GelTaps` (`BounceTaps`, one per app instead of a global), `GelFeedback` (`FeedbackEngine`: the app hands its signals and events on to
  its audio thread), `GelDrive` (`BodyDrive`),
  `GelSlosh` (`Slosh`), `GelSound` (the app's whole sound, `play`, played through Android's real-time audio stream,
  AAudio: the phone's audio thread mixes each block when the speaker needs it, behind a fixed buffer of one mixed block
  and two bursts; it measures how late a struck note reaches the speaker), `GelChip` (the host), `GelFrame` (`GlowMotion`, `EngineSleep` and `AnimQuality` in one object whose state is read with no call; `InnerFx`'s shell and flare, the sleep's energy and `Lamp.of` as statics), `GelFluid` (`FluidCore`: the input and output are slots in one shared buffer, the maps copied out
  only when drawn; the icon mask goes in by `region()` when it changes), `GelMenu` (an app's whole menu, drawn with a
  `GelFluid`'s liquid on a thread of its own; [API.md](API.md), "The menu").
- `test-host.sh`: builds the bridge for the PC and runs the reference scenes through the Java classes.
  The bridge matches swipely bit for bit, the same as the Rust tests, and `step()` matches its three calls.
- `build-aar.sh`: packs the `.aar` around a library that is built already (needs a JDK).

The full checks (`.agents/hooks/full-check`) run all of it; `.github/workflows/engine.yml` does the same in CI,
by hand only.

## How the reference works

- `spec/<part>/scenes.txt` lists scenes as plain ops (kick, push, frame…), read by both sides.
- `spec/refgen/` runs the scenes on **swipely's own code**: `extract.py` copies the needed files or whole
  classes, unchanged, from a swipely checkout, and `run.sh` compiles them with kotlinc and writes
  `spec/<part>/<scene>.csv`. `spec/<part>/SOURCE` names the swipely commit.
- `rust/tests/*_reference.rs` runs the same scenes in Rust and checks every value of every frame
  (tolerance: a couple of units in the last place, for maths libraries that round exp/sin/cos differently).

## Spec pages

The parts that are more than swipely's reference scenes have a page in words:

- [`SWIPELY-MENU.md`](SWIPELY-MENU.md): what Swipely changes to have its menu drawn by the engine.
- [`spec/menu/SPEC.md`](spec/menu/SPEC.md): the menu's golden pictures.
- [`spec/look/SPEC.md`](spec/look/SPEC.md): the goo's look (light and colour) and its golden pictures.
- [`spec/fluid/DOMAIN.md`](spec/fluid/DOMAIN.md): the liquid in a shape of its own, not only swipely's dot.
- [`spec/sound/SLOTS.md`](spec/sound/SLOTS.md): the sound bank v2 (sources, envelope, slots).
- [`spec/governor/README.md`](spec/governor/README.md): the frame-time governor, with its scenes and expected values.
- [`spec/material/README.md`](spec/material/README.md): the liquid's physics settings and what they make of its motion.
- [`spec/blocks/RECIPES.md`](spec/blocks/RECIPES.md): recipes, blocks snapped together as data (design in [BLOCKS.md](BLOCKS.md)).

The host part (`rust/src/host/`, with the app profiles) and the engine file (`link`, `pack`) have no
spec page or shared cases: only Rust has them, and `rust/tests/host.rs`, `rust/tests/link.rs` and `rust/tests/handoff.rs` (the maps on another device) test them.

Regenerate after swipely changes, then run the Rust tests:

```
engine/spec/refgen/run.sh <swipely checkout>     # needs a JDK and kotlinc on PATH
cd engine/rust && cargo test
```
