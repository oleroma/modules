# engine: the simulation engine (plan)

## Now: one graphics-chip engine for every app (#20, Olex 2026-12-11)

Every app's liquid and gas run as one simulation on the graphics chip (`gpu`, wgpu and WGSL), drawn
with one WGSL look. Liquid and Gas are presets of that one simulation. The fluid has to look good
everywhere, not match bit for bit; bodies, feedback, sound and frame parts stay on the processor and
stay bit for bit with swipely. No app keeps goo code of its own: each keeps only its window or surface,
input, settings screens, speaker and vibrator, and the shapes it draws the goo into. Plan approved by
Olex: [plan doc](https://claude.ai/artifact/LSvyVd2FSKrfKWcyiTno6D).

1. Rules and docs; the gas's passes become dispatches in one compute pass (Vinyl stuttered at High:
   about 45 render passes a step cost the phone's processor 25 to 45 ms a frame).
2. The liquid's effects on the graphics chip (depth, shallows, skin, sparkles, ink), with a switch in
   Goo lab between the processor liquid and the graphics-chip one. Started (engine 0.23.0,
   `gpu::liquid`): flow, depth, surface and ink; left: sparkles, shallows under text, readings
   for sound.
3. Oryx (Rune) draws the engine's liquid from the graphics chip; GPUI Oryx and its goo code go.
4. A Swipely proof build: the goo dot drawn by the engine on a graphics-chip surface in the overlay,
   measured by the recorder against today's build.
5. Swipely moves: its shapes from AGSL to WGSL; `goo.agsl`, `GooPass`'s packing and the Kotlin liquid go.
6. Wall gets the new engine; its gas can use the liquid's effects.
7. Clean-up: the shader generator, the generated AGSL and HLSL, the processor look and fluid, and
   `spec/fluid` go. One release, sent once into each app.

The sections below are the plan the engine was built by (Rust core from swipely's Kotlin); goal 2's
"one source generated to AGSL and HLSL" ends with step 7.

Status (checked 2026-12-04, engine 0.16.0; details in [README.md](README.md) and [CHANGELOG.md](CHANGELOG.md)):

- **Step 1, spec and reference: done.** Reference scenes for body, trail, taps, feedback, liquid, slosh,
  sound and frame, generated from swipely's own code (`spec/<part>/SOURCE`). `goo-sound` has merged
  into swipely's `main` (#160), so references now come from `main`.
- **Step 2, Rust engine: the parts are built** and match swipely: clock, sleep and quality (`frame`),
  body, materials (`physics`, `material`), liquid, slosh, sound, feedback (with the haptics cues), and
  the look as one source (`shader/goo.look`). No separate registry, patch bay or bus part yet.
  Beyond this plan: building blocks and recipes ([BLOCKS.md](BLOCKS.md)), the frame-time governor,
  the host part with app profiles, the engine as a file apps swap live (`dll/`), and the playground.
- **Step 3, oryx-win switching: under way.** `spring.rs` runs on the engine's trail, `goo.rs` takes the
  engine's governor and profiles, and Oryx (Rune) draws through `engine::host`. `glow.rs` is still
  oryx-win's own.
- **Phase 2 has started early:** swipely ships the engine as `engine.aar` and has a switch between its
  Kotlin engine and the Rust one.

## Goal

One engine that does what swipely's goo dot already does, so every app gets the same thing:
physics, materials, lighting, animation and sound (plus haptics, which hangs off the same events).
swipely is the reference. oryx-win's `goo.rs` / `spring.rs` / `glow.rs` are a separate rewrite and
get replaced by the engine, not merged with it.

## What swipely already has (read 2026-11-30)

Read from the `goo-sound` branch (27 commits ahead of `main`, last 2026-11-30 11:05; merged since, swipely #160), because
the sound system lives there. Line counts are from that branch.

Almost all of it is **plain Kotlin with no Android imports**. Only `ClickSound.kt` (a `Context`) and
`Haptics.kt` (the vibrator) touch Android. That makes it a clean starting point.

| Engine part | swipely files (lines) | What it does |
|---|---|---|
| Clock, sleep, budget | `menu/EngineSleep.kt` (142), `menu/AnimQuality.kt` (100) | AWAKE / IDLE / ASLEEP from one energy figure; quality presets: frame cap, liquid Hz, cells, sparkle share, rim lobes |
| Bodies (animation) | `menu/FeedbackEngine.kt` (1052): `OscStep`, `GooBody`, `BodyDrive`, `FingerState`, `SwingAhead`; `menu/GooTrail.kt` (318) | Exact damped-spring step (closed form, any stiffness); gel body with core and rim springs, 2/3/4 lobes, surface tension, breathing; kicks that carry momentum; head/tail trail along items; forecast of landings |
| Materials | `data/LiquidPhysics.kt` (114), `menu/GooPhysics.kt` (149), `FluidLook` in `menu/FluidSim.kt` | Liquid: density, viscosity (cP), flow index, temperature, wall slip, finger grip, eddies, giving settle time, inertia, drift. Gel: overshoot, squash, ring Hz, settle, throw, momentum, skin tension as a membrane. Flakes (sparkles): gloss, reflection, glow, pearl. Ink: opacity, pour, diffusion |
| Fluid | `menu/FluidSim.kt` (2629): `FluidCore`, `FluidInput`, `FluidOutput`; `menu/SurfaceMotion.kt` (491): `Slosh`, `SurfaceStir` | Grid liquid (flow, pressure, depth pile with clamps, viscosity, dye, sparkles) and the surface's own slosh; outputs the liquid, height and ink maps |
| Lighting | `data/Lamp.kt` (89), `menu/InnerFx.kt` (250): `InnerFx`, `GlowMotion` | One lamp (strength, colour, direction, height) plus ambient; skin glow as a glowing shell (thickness, clarity, edge focus, bloom); glow follows motion |
| Render inputs | `menu/GooPass.kt` (1361), `res/raw/goo.agsl` (1725) | Packs 46 uniforms and the maps for the shader. **Stays in the app** (shaders are per platform) |
| Signals and events | `FeedbackSignals`, `FeedbackEvents` in `FeedbackEngine.kt` | Lock-free numbers (core, rim, Hz, stir, flow, spin, side, finger, eddies, shear…) and events (snap, landing, rim, glint) that sound and haptics read |
| Sound | `gesture/SoundBank.kt` (427), `gesture/SynthMixer.kt` (691), `gesture/Synth.kt` (963), `gesture/RatchetSynth.kt` (228), `gesture/ClickSound.kt` (601), `gesture/Melodies.kt` (99) | Trigger → sound → effects: events and states from the sim (pick, open, run, snap, landing, rim, flash, wall, bubble, shear, eddies, flow, stir, wobble, fast) play synth patches whose parameters are driven by sim numbers; mixer with voices, reverb, limiter, low cut, stereo lean from the flow; 29 ready sounds. `SynthMixer` already says "no Android types, runs in tests" |
| Haptics | `menu/BounceTaps.kt` (146), `gesture/Haptics.kt` (195) | Taps planned from the spring forecast; the vibrator call stays in the app |

About 8 500 lines move; about 3 100 (GooPass, goo.agsl, the audio stream and the vibrator) stay in the app.

## What oryx-win has

`goo.rs` (2834), `spring.rs` (353), `glow.rs` (488), plus `win/gpu_goo.rs` + `goo.hlsl`. It has its own
liquid and spring, but **no sound and no haptics**. Its numbers didn't match swipely's then.

## Shape

```
engine/
  spec/        behaviour in words, settings table (one name, unit, range, default per setting),
               reference scenes and expected outputs (from swipely's GooReferenceTest), compare script
  rust/        the engine crate, no platform code
    clock      fixed step, sleep states, quality budget
    body       OscStep, gel body, drive, finger, trail, forecast
    material   liquid, gel, skin, flakes, ink; settings import from a swipely export
    fluid      grid liquid, slosh
    light      lamp, ambient, skin glow, glow motion; produces maps and a uniform block
    bus        signals (numbers) and events
    sound      sound bank, instruments, mixer → fills a stereo float buffer
    haptics    tap planner → a list of (time, strength)
  android/     thin Kotlin binding over the crate (JNI), no engine logic
```

Each app keeps: the shader that draws the maps (`goo.agsl`, `goo.hlsl`), the audio output
(AudioTrack / WASAPI) that plays the buffer the mixer fills, the vibrator, and touch or mouse input.

## Built for an editor: everything can be remapped

swipely's sound mapping editor (`goo-sound`) already works this way for sound. Sim parts put out
**events** (snap, landing, rim, flash, wall, bubble…), **states** (wobble, fast, stir…) and **numbers**
(core swing, flow, shear, finger speed…). A sound sits on an event or a state, and its effects tie a number
to one of its parameters with an amount, a curve, smoothing and a fade (`GooEffect(signal, param, amountPct,
curve, smooth, fadeMs)`). The engine makes that the rule for every part, not just sound.

- **Every part has ports.** Body, fluid, material, light, sound and haptics each declare their outputs
  (events, states, numbers) and their inputs (parameters), each with a name, a unit, a range and a default.
  That list (the registry) lives in `spec/` and is what any editor shows, on any platform.
- **One mapping layer, the patch bay.** A route ties a source to a target: event → play/kick/flash,
  number → parameter, with amount, curve, smoothing, fade, and a condition. Sound, lighting and even
  physics are remapped the same way. For example finger speed could thin the viscosity, the sound's loudness
  could feed the skin glow, or a landing could flash the lamp.
- **The mapping is data.** It's a JSON file, so it can be saved as a preset, shared, versioned and diffed. The
  default mapping is exactly what swipely does today, and the reference scenes run with it, so the editor
  can't silently change what "the goo" is.
- **Physics stays safe.** Routes into physics are applied between steps, clamped to the parameter's range,
  and rate-limited (smoothing), so a mapping can't blow up the solver. A loop (glow → sound → glow) reads
  last step's value, so it is a delay and never an instant feedback loop.
- **Live and cheap.** Routes compile to a flat table, and a step reads it with no allocations, so
  editing while the sim runs is fine (as the sound editor's live preview already does).
- **The editor UI stays in each app.** It's the Android settings screen or a Windows window, but both build
  from the same registry and write the same mapping file. A later desktop editor could show the graph and
  preview the sim headless.

Later, if wanted: swap whole parts (another body model, another material, another instrument)
behind the same ports, so the editor can pick a part and not just wire one.

## Four goals (Olex, 2026-11-30)

1. **Physics.** Real units and laws (cP, density, surface tension, springs in closed form), fixed step,
   deterministic: the same inputs give the same frames on every platform.
2. **Pixel-perfect animations and effects.** The engine hands the renderer exact numbers (maps and a
   uniform block), and the picture must be the same on phone and PC. So the shader gets **one source**
   (written once, generated to AGSL for Android and HLSL for Windows, later GLSL/WGSL for Linux) in place of
   today's two hand-kept ones (`goo.agsl` 1725 lines, `goo.hlsl`), checked by golden images: the reference
   scenes rendered on the phone and on the PC and compared pixel by pixel within a small tolerance.
3. **Crisp sound.** swipely's mixer as it is: no clicks, clipping or aliasing (its tests ported), plus
   low latency: 4 ms blocks and a 16 ms buffer as `LiveSynth` uses, events timed to the sample from the
   engine's forecast, not to the frame.
4. **Snappy.** A touch moves the dot in the next frame (input applied before the step, never queued
   behind it); no allocations or locks in the step or the audio thread; the engine sleeps when nothing
   moves (`EngineSleep`) and scales with the quality presets. Measured as touch-to-frame and
   touch-to-sound time on the phone, which must not be worse than swipely's today.

## The bar: as good as swipely today

The Rust core replaces nothing until it is at least as good as swipely's Kotlin on every count below.
The Kotlin code stays in swipely, untouched, as the reference until then.

- **Same motion.** Each part matches swipely's reference scenes: body traces exactly (closed-form springs
  leave no excuse), liquid stats within 5 % with peaks on the same step and depth clamps hit on the same steps,
  and the same maps handed to the shader.
- **Same sound.** Fixed event lists render to WAV on both and compare. swipely's own sound tests
  (`ArtifactTest`, `GooSoundTest`, `LiquidSoundTest`, `SynthQualityTest`: no clicks, no clipping, no aliasing,
  fuzzed configurations) are ported and must pass on the Rust mixer too.
- **Same cost or less.** On the phone: frame time, liquid step time and audio block time no worse than
  Kotlin's at each quality preset, no allocations per step, and the JNI crossing done once per frame and
  once per audio block (not per call).
- **Same feel, judged by Olex.** swipely gets a hidden switch, Kotlin or Rust engine, live, so the two can be
  compared side by side on the phone. Kotlin is dropped only when Olex can't tell them apart (or finds Rust better).

## Steps

**Phase 1: parity, Kotlin on the phone and Rust on Windows.** swipely keeps its Kotlin engine as it is; the
Rust engine is built in this repo and used by oryx-win.

1. **Spec and reference.** Settings table, reference scenes for body, liquid, light and sound
   (sound: render fixed event lists to WAV and compare), all generated by swipely's Kotlin on the JVM
   (`GooReferenceTest`, extended to dump body and sound too). swipely's sound work was on `goo-sound` (merged since, swipely #160).
2. **Rust engine, part by part, in this order:** clock and body (small, exact, easy to compare), registry
   and patch bay (ports, routes, mapping file), materials, fluid, light, bus, sound, haptics. Each part lands
   only when it matches the Kotlin reference.
3. **oryx-win switches** to the crate part by part, replacing `spring.rs`, then `goo.rs`, `glow.rs`, and
   gaining sound. Shader made one source with golden images on phone and PC.
4. **Parity check** on the four goals and the bar below, Kotlin phone against Rust Windows, judged by Olex.

**Phase 2: the core on Android**, only after phase 1. swipely uses the Rust core through JNI, with the hidden
Kotlin/Rust switch, and keeps its Kotlin engine until Olex can't tell them apart.

## Decisions

- 2026-11-30: **One Rust core** (Olex). swipely uses it through JNI (cargo-ndk, arm64-v8a); its Kotlin code stays as
  the reference until the Rust core passes the scenes on the phone. No `kotlin/` twin. Only a thin Kotlin binding.
- 2026-11-30: **Parity first** (Olex): Kotlin on the phone and Rust on Windows reach parity before the core is ported to Android.
- 2026-11-30: **Built for an editor** (Olex): sound, effects, lighting and physics can all be remapped (see above).
