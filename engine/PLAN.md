# engine: the simulation engine (plan)

Status: **plan only**. Nothing extracted yet, and no app code changes until Olex says go.

## Goal

One engine that does what swipely's goo dot already does, so every app gets the same thing:
physics, materials, lighting, animation and sound (plus haptics, which hangs off the same events).
swipely is the reference. oryx-win's `goo.rs` / `spring.rs` / `glow.rs` are a separate rewrite and
get replaced by the engine, not merged with it.

## What swipely already has (read 2026-11-30)

Read from the `goo-sound` branch (27 commits ahead of `main`, last 2026-11-30 11:05, not merged), because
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
liquid and spring, but **no sound and no haptics**. Its numbers don't match swipely's yet (see HANDOFF.md,
Liquid parity).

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
  kotlin/      only if we keep two implementations (see the decision below)
```

Each app keeps: the shader that draws the maps (`goo.agsl`, `goo.hlsl`), the audio output
(AudioTrack / WASAPI) that plays the buffer the mixer fills, the vibrator, and touch or mouse input.

## Steps

1. **Merge `goo-sound` into swipely `main`** first (or tell me to start from the branch), so the reference includes sound.
2. **Spec and reference.** Settings table, reference scenes for body, liquid, light and sound
   (sound: render fixed event lists to WAV and compare). Extend `GooReferenceTest` to dump body and sound too.
3. **Rust engine, part by part, in this order:** clock and body (small, exact, easy to compare), materials,
   fluid, light, bus, sound, haptics. Each part lands only when it matches swipely's reference.
4. **oryx-win switches** to the crate part by part, replacing `spring.rs`, then `goo.rs`, `glow.rs`, and gaining sound.
5. **swipely switches** through JNI (if chosen), keeping the Kotlin code as the reference until the phone passes the scenes.

## Decision needed

Two implementations (Kotlin and Rust, both passing the spec) doubles 8 500 lines and every future change.
One Rust core used by swipely through JNI (cargo-ndk, arm64-v8a) means one engine but adds native code to swipely.
Recommended: **one Rust core**.
