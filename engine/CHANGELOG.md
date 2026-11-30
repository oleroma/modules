# engine changelog

## 0.2.0

Everything swipely's goo dot does now runs on the engine, bit for bit with swipely's own Kotlin, in Rust and through the Android bridge. Additive: nothing an app calls changed.

- Bridge: every per-frame call is `@CriticalNative`, with plain JNI copies for other VMs, and state goes through shared direct buffers. `GelBody.step` does a frame's three calls in one.
- Trail, goo physics, bounce taps and spring forecast: `GelTrail`, `GelPhysics`, `GelTaps`, `GelSwing`.
- Feedback core (frame clock, finger, sound signals, snap events, body drive): `GelFeedback`, `GelDrive`.
- Liquid (2D fluid, ink, sparkles, glints, maps): `GelFluid`. Surface liquid (slosh): `GelSlosh`.
- Sound: the live mixer (voices, wobble, room, low cut, limiter, the goo's sounds and effects) as `GelMixer`, and offline notes (`GelMixer.renderOffline`, `lengthMs`).
- The frame's CPU parts: Lamp, skin glow shell and flare, engine sleep and animation quality, as `GelFrame`. The goo shader stays on the GPU.
- `oleroma.engine.Version.COMMIT` is read at run time, so an app's incremental build can't keep an old one.

## 0.1.0

The gel body (spring step, rim lobes) and its reference scenes.
