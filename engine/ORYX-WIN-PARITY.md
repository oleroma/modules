# oryx-win: reach parity with swipely's goo engine

Written 2026-11-30 in the modules project, for the oryx-win thread. Olex hands this over, the oryx-win
thread does it task by task, Olex tests each build against swipely on the phone, and the final result goes
back to the modules project, which then puts the same Rust core into swipely on Android.

**Goal:** oryx-win's tab frame shows *the same* goo as swipely's goo dot, with the same physics, the same
picture, the same sound and the same responsiveness, with Olex's own swipely settings. It shouldn't just
look similar: it should come from the same engine, so later the Android app can run the very same Rust code.

**The four goals** (Olex): real physics; pixel-perfect animations and effects; crisp sound; snappy performance.
**The bar:** as good as swipely today. swipely (Kotlin, on the phone) is the reference for everything.

Follow oryx-win's own `AGENTS.md` workflow (scripts, builds, Olex says "merge"). **Everything happens on one
branch, `goo-parity`, in separate commits** (Olex, 2026-11-30): one feature for the whole parity, one draft PR,
a build after each task so Olex can test it, and one merge at the end. Same in `oleroma/modules`: one branch for
all the engine work, one or more commits per task.

---

## 1. The approach

**Port swipely, don't re-tune `goo.rs`.** oryx-win's `goo.rs` (2,834 lines), `spring.rs` (353) and the
picture (`raster.rs`, `win/gpu_goo.rs`, `win/goo.hlsl`) were written fresh in their own structure, with their
own constants (`SNAP_PUSH`, `DRIFTERS`, `CONFINE`, `GRIP`, a 500 Hz spring step…). Tuning those until they look like
swipely won't converge, and it wouldn't give a core the phone can share. Instead:

- **The engine is the `engine` crate in `oleroma/modules`** (`engine/rust`). Every part in it is a faithful,
  line-by-line port of swipely's Kotlin. It keeps the same `f32` state, the same order of operations and the same
  constants, so swipely's numbers come out.
- **Every part is proven against swipely's own code** before oryx-win uses it. `engine/spec/refgen` copies
  swipely's classes unchanged from a swipely checkout, runs scenes on them on the JVM and writes traces. The Rust
  tests run the same scenes and compare every value. The gel body already does this and matches
  **bit for bit** on all 505 frames of 7 scenes (modules PR #1).
- **oryx-win keeps only the platform parts:** turning its events and geometry into engine inputs, drawing the
  engine's outputs (the shader), playing the engine's audio buffer (WASAPI), and the settings UI.
- When a part can't match exactly, that's a finding to report, not something to tune away.

### Prerequisites (before task 1)

1. **Merge modules PR #1** ([link](https://github.com/oleroma/modules/pull/1)), the engine's start; the parity work branches from `main` after it.
2. **Give the oryx-win thread access to `oleroma/modules`** too: engine parts are added there (in
   `engine/`, same method as PR #1) and oryx-win pins them:
   `engine = { git = "https://github.com/oleroma/modules", rev = "<commit>" }`, moved to each new engine
   commit as the tasks go, and switched to a tag (`engine-v1.0.0`) when the modules branch merges at the end.
3. Read: `D:\dev\modules\engine\PLAN.md`, `engine\README.md`, `D:\dev\modules\HANDOFF.md`
   (section "Liquid parity"), `D:\dev\parity\ANSWERS.md`.

### Where swipely is

- Code: `D:\dev\swipely`, Kotlin, `app/src/main/java/app/swipely/`. Read swipely from branch **`goo-sound`**
  (27 commits ahead of `main` on 2026-11-30, holds the whole sound system). If it has merged by the time you start,
  use `main`.
- Liquid reference already made: `D:\dev\parity\goo-reference\` (stats, grids, maps, sparkles) from
  `GooReferenceTest` on swipely branch `claude/project-thread-xiqgx9`, with Olex's 11-29 settings.
- Olex's live settings: `D:\dev\oryx-win\build\scratch\swipely-settings-2026-11-30.json` (408 settings;
  about 150 are goo, lamp, sound or haptics).
- Note: device staging can't reach files more than 7 folders deep; tar swipely's `menu`, `data` and `gesture`
  into a shallow folder first if you work from a cloud session.

---

## 2. Where oryx-win stands today (from a read of `main` at the PR #74 merge, `01f68e7`)

| Part | swipely (reference) | oryx-win now | Gap |
|---|---|---|---|
| Gel body (spring) | `FeedbackEngine.kt` `OscStep`, `GooBody`: 240 Hz closed form, core and flat, 3/4 lobes, breathing, surface tension, skin, push/tug | `spring.rs` `Body`, `TabSpring`: own constants, 500 Hz step | **Engine has it, exact** (`engine::body::GelBody`). Swap in |
| Trail (head/tail between items) | `GooTrail.kt` (318) | `TabSpring` (head 0.016, tail 0.042) | Port |
| Body to liquid drive, finger | `BodyDrive`, `FingerState` in `FeedbackEngine.kt` | own snap push, typing force | Port |
| Liquid | `FluidSim.kt` `FluidCore` (2,629): grid flow, pressure, depth pile, dye, sparkles; `SurfaceMotion.kt` `Slosh` (491) | `goo.rs` rewrite (Stam, OU drifters, confinement) | Port; replace `goo.rs` |
| Materials | `LiquidPhysics.kt`, `GooPhysics.kt`, `FluidLook`: density, cP, flow index, temperature, slip, grip, eddies, skin, flakes, ink | 31 knobs (`goo::KNOBS`), camelCase, own ranges | One settings table, swipely's names, units and ranges |
| Lighting | `Lamp.kt`, `InnerFx.kt` (skin glow shell), `GlowMotion` | none for the goo (lamp, cloud, pearl, patterns all missing). `glow.rs` is a *different* feature: the panel's neon rim | Port |
| Picture | `GooPass.kt` (46 uniforms) + `res/raw/goo.agsl` (**1,725 lines**) | `win/goo.hlsl` (**226 lines**) + CPU `raster.rs` | The biggest gap. Port the shader and the uniform maths |
| Signals and events | `FeedbackSignals`, `FeedbackEvents`, `SwingAhead` | none | Port |
| Sound | `SoundBank.kt`, `SynthMixer.kt`, `Synth.kt`, `RatchetSynth.kt`, `ClickSound.kt`, `Melodies.kt` (no Android types except `ClickSound`'s `Context`) + `LiveSynth.kt` (AudioTrack, 4 ms blocks) | **none** | Port; WASAPI output in oryx-win |
| Haptics | `BounceTaps.kt` + vibrator | n/a on a PC | Skip (the planner can come later for controllers) |
| Sleep, budget | `EngineSleep.kt`, `AnimQuality.kt` | `gooRate`, `gooFps`, `gooMostCells` | Port; keep Most cells as a PC-only knob |

---

## 3. Geometry and units: how the tab frame maps onto the dot

swipely's engine thinks in **dot radii** and **items**. oryx-win's frame is a rounded rectangle moving
between pills. Use this mapping in one place (`oryx-win/src/goo_bridge.rs` or similar):

- **1 radius** = half the frame's height (the pill's half height) in DIPs.
- **1 item** = the distance between two neighbouring pills' centres. A tab switch is a snap of one or more
  items; its throw speed in items a second goes to `GooPhysics.throwGain` as swipely's finger speed does.
- **Events:** Tab switch = swipely's `pick` (a snap), click on an item = `run`, opening something = `open`.
  Typing and an answer being written are oryx-win extras: route them through the patch bay later (task 7),
  not as hard-coded forces.
- **The liquid's domain.** swipely's grid is a square of ±2.6 radii round a round dot. Do the dot first
  (task 4), proven against swipely's reference. Then generalise the engine's wall mask to any shape given as a
  signed distance (the rounded rect). With a circle mask, it must still match swipely bit for bit. The rect has no
  swipely reference, so Olex judges it.

---

## 4. Tasks, in order

Each task: port in `modules/engine` (new module, reference scenes from swipely's Kotlin via `refgen`, a Rust
test that matches) as commits on the modules branch, move oryx-win's `rev` pin to it, wire it into oryx-win as
commits on `goo-parity`, build, and hand to Olex with **what to compare on the phone**. Start the next task once
Olex has tested this one (or says go on); nothing merges until all of them are done and Olex says "merge".

### Task 1: the gel body and the trail (spring parity)

- Engine: `body` is done. Add `GooTrail` (head, tail, size, squash, rim lobes, liquid pushing the rim) and `GooPhysics`
  (`throwGain`, `skinTension`, and its maps from Stiffness, Damping and density to ring and settle) with references: scenes of single snaps, fast
  runs both ways, reversal mid-flight, and a stall frame.
- oryx-win: replace `spring.rs`'s `Body` and `TabSpring` maths with `engine::body::GelBody` and the trail.
  Keep only the pill geometry adapter.
- **Olex compares:** one tab switch against one swipely item snap (same Stiffness, Damping, Overshoot,
  Squash from Olex's export). Look at overshoot, landing flatten, ring count and settle time. Then fast Tab-Tab-Tab against a fast swipe.

### Task 2: one settings table, read swipely's export

- `modules/engine/spec/settings.json`: every goo, lamp, sound and animation-quality setting from swipely's
  export, with swipely's key, unit, range, default and the engine field it feeds. Mark platform-only ones
  (PC: Ripple size DIP, Most cells; phone: haptics, edge strip).
- Engine: `material` module that turns that table into engine parameters, as swipely's `LiquidPhysics`,
  `GooPhysics`, `SurfaceMotion`, `FluidLook`, `InnerFx`, `Lamp` do (port those data classes' maths:
  `centipoise`, `settleMs`, `inertiaMs`, `curve`, `drift`, `turbulence`…). Reference: those values for 3 exports.
- oryx-win: config keys become swipely's (migrate old camelCase values once), and add **Settings → Animation →
  Import swipely settings** (a JSON file). The Animation page shows swipely's groups and names.
- **Olex checks:** import `swipely-settings-2026-11-30.json`. Every slider shows the same value as on the phone.

### Task 3: signals, events and sleep

- Engine: `bus` (port `FeedbackSignals`, `FeedbackEvents`, `SwingAhead`, `BodyDrive`, `FingerState`) and `clock`
  (`EngineSleep`, `AnimQuality` presets: fixed liquid rate, frame cap, idle rate). Use plain arrays and a ring, with
  no allocation per step. Make them lock-free like swipely's, because the audio thread reads them.
- Reference: event lists (snap, landing, rim with times and sizes) for task 1's scenes.
- oryx-win: the launcher drives the engine through one `Engine::frame(now, inputs)` call. It sleeps when
  swipely would (ASLEEP means no frames requested).
- **Olex checks:** CPU at rest is about 0 (Task Manager), and the frame wakes at once on Tab.

### Task 4: the liquid (biggest port)

- Engine: `fluid`, a port of `FluidCore`, `FluidInput`, `FluidOutput`, `Slosh`, `SurfaceStir`. Keep the RNG
  **the same as Java's** (`java.util.Random` is a 48-bit LCG and easy to reproduce exactly, seeds 7 and 11),
  so the reference can match exactly and not only statistically. Keep swipely's step order (`flow`,
  `measurePush`, `weigh`, `pile`, `crowds`, `grip`, `damp`, `project`, `advect`…) and its threading model only if
  it doesn't change results.
- Reference: extend `refgen` to run swipely's `GooReferenceTest` scene (already designed, see
  `D:\dev\parity\goo-reference\scene.json`). Compare `stats.csv` per step, and the 11 grid times
  (`u v dep hgt iq ir ig ib solid`), sparkles, and the three maps. Target: exact. If a library function differs by
  an ulp, within 1e-5 relative and peaks on the same step, with depth clamps 0.15 and 3.0 hit on the same steps.
- Then the wall mask as a signed distance (section 3): still exact with a circle.
- oryx-win: replace `goo.rs`'s liquid with `engine::fluid`, with the frame's rounded rect as the mask. Keep
  `Most cells` as the PC's cap on detail.
- **Olex compares:** a hidden parity view in oryx-win (a debug window or `--snapshot` scene) showing a
  **round dot** with swipely's reference scene: snap at 2.0 s, drag at 3.6 s. Compare side by side with
  swipely's Settings live preview. Then the real frame.

### Task 5: lighting and the picture (pixel-perfect)

- Engine: `light`, a port of `Lamp`, `InnerFx` (skin glow shell, clarity, edge focus, bloom, finger dim), `GlowMotion`,
  and **GooPass's uniform maths** (the 46 uniforms and the three maps), as a plain `UniformBlock` struct. This
  is engine work because it decides what the picture shows. Reference: the uniform block per frame for the
  reference scene.
- oryx-win: port `goo.agsl` (1,725 lines) to HLSL **line by line**: same functions, same names, same constants,
  reading the same uniform block and maps. Replace the 226-line `goo.hlsl`. The CPU fallback in `raster.rs`
  follows the HLSL. (One shader source generated for both platforms comes later, in the modules project. For now, a
  faithful port.)
- **Golden images:** the same scene frames rendered on the phone (swipely's preview, screenshot over adb) and
  in oryx-win (`--snapshot`) at the same size, compared pixel by pixel (allow a small per-channel difference
  for GPU rounding). Ask Olex for the phone screenshots, or add a swipely debug action that saves them
  (only with Olex's go, because that's swipely app code).
- **Olex compares:** lamp on and off, skin glow, see-through, ink pour on a switch, sparkles twinkling and glints.

### Task 6: sound

- Engine: `sound`, a port of `SoundBank` (triggers, sounds and effects, with JSON via serde instead of org.json),
  `SynthMixer` (voices, reverb, limiter, low cut, stereo lean), `Synth`/`Instruments`/`Patch`, `RatchetSynth`,
  the sound parts of `ClickSound` (not its `Context`), `Melodies`. The mixer fills a stereo `f32` block.
- Reference: swipely's mixer already runs on the JVM. Render fixed event lists (a pick, a run, a snap with
  landing and rim, held stir, bubbles, a melody) to WAV with its exact settings, and compare sample by sample.
  Port swipely's sound tests (`ArtifactTest`, `GooSoundTest`, `LiquidSoundTest`, `SynthQualityTest`: no clicks,
  clipping or aliasing, fuzzed configurations) and make them pass in Rust.
- oryx-win: WASAPI output (shared mode, event-driven, float, about 4 ms blocks and a 16 ms buffer, as `LiveSynth`).
  The stream opens on the first sound and closes after silence. Audio thread: no allocations, no locks; it
  reads the bus.
- **Olex compares:** the same sound mapping on both, item clicks, snap, landing and the liquid sounds,
  by ear and on a recording (swipely has Record sound, which writes the last seconds as WAV).

### Task 7: the patch bay (remapping for the editor)

- Engine: `patch`, with ports for every part (events, states, numbers, parameters with name, unit, range and
  default: the registry) and routes (source to target, with amount, curve, smoothing, fade and condition),
  generalising swipely's `GooEffect`. The default mapping reproduces everything above exactly (the reference scenes
  must still pass with it). Routes into physics apply between steps, clamped and smoothed, and a loop reads the
  previous step.
- oryx-win: typing, answer writing and the other oryx-win extras become routes in the default mapping and stop
  being hard-coded. The settings UI can come later; a JSON file is enough for now.
- **Olex checks:** nothing changes with the default mapping. One remap Olex picks (for example, typing
  stirs the ink) works live.

### Task 8: performance, then hand back

- Measure on Olex's PC, at each quality preset: frame time, liquid step time, audio block time, time from
  pressing Tab to the frame (and to the sound). No allocations per step (check with a counting allocator in a test).
- Fill the parity table below with Olex, and write `parity/RESULT.md` for the modules project: what matches
  exactly, what's within tolerance, what Olex found different by eye or ear, the engine tags oryx-win pins, and
  anything the Android port must know.

---

## 5. Parity table (Olex fills it in while testing)

| Area | Test | Same? | Notes |
|---|---|---|---|
| Spring | single switch vs item snap | | |
| Spring | fast run, reversal | | |
| Settings | import 11-30 export, values match | | |
| Sleep | CPU at rest, wake on Tab | | |
| Liquid | round-dot reference scene | | |
| Liquid | real frame, switches | | |
| Picture | golden frames, lamp on/off | | |
| Picture | skin glow, see-through, ink, sparkles | | |
| Sound | clicks, snap, landing, liquid | | |
| Patch bay | default unchanged, one remap | | |
| Snappy | Tab to frame, Tab to sound | | |

## 6. Questions for Olex (ask when the task gets there, not up front)

1. Task 4 reference: keep the 11-29 settings used for `goo-reference`, or regenerate with the live 11-30 export?
2. Task 5: may the oryx-win thread add a debug "save preview frames" action to swipely for golden images,
   or will Olex take the screenshots?
3. oryx-win extras (Ripple size, Most cells, typing force, slosh when carried): keep as PC-only settings, or
   should they become engine parameters that swipely gets later too?
4. Does the frame's rounded rect need its own swipely reference (a swipely debug scene with that shape), or is Olex's eye enough?
