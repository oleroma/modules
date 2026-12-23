---
paths:
  - "engine/**"
---
# engine: rules for this folder

- swipely's Kotlin is the reference for the bodies, feedback and frame parts. Sound and click live only in the engine now: their reference cases stay as they were last taken from Swipely, and a change that moves one is a behaviour change: say so to Olex. They match it bit for bit (or within a couple of units in the last place where maths libraries round differently), in Rust and through the Android bridge. A change that moves a reference value is a behaviour change: say so to Olex. The fluid (liquid and gas) runs on the graphics chip and is not bit for bit: it passes the behaviour cases in `spec/blocks/FLUID.md` and the golden pictures within `spec/look/SPEC.md`'s tolerance, and Olex judges how it looks.
- `engine/spec/<part>/*.csv` are generated from swipely's own code. Never edit them by hand: regenerate them with the `engine-reference` skill.
- The look's golden pictures (`engine/spec/look/*.png`) are redrawn only on purpose: `LOOK_BLESS=1 cargo test --test look_golden`, after a change to the look.
- `engine::pack::API` and `engine/android/API` change only when the format between app and engine changes; an app keeps its own engine when they don't match. A test keeps `engine/android/API` true to the calls.
- The Android bridge allocates nothing per call, and its per-frame calls take and give only numbers (they run as `@CriticalNative`). A call that may wait (`GelFluid.step`) is a plain native instead.
- `engine/sync.sh`, `engine/send.sh`, `engine/dev.sh` and `build-aar.sh` are the only ways the engine reaches an app; never copy files into an app by hand.
