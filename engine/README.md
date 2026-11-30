# engine

The shared simulation engine: physics, materials, lighting, animation and sound, built to do exactly what
swipely's goo dot does today. swipely's Kotlin is the reference; this is one Rust core that oryx-win uses
first and swipely later (see [PLAN.md](PLAN.md)).

## What's here

| Part | Rust | swipely source | Reference | Status |
|---|---|---|---|---|
| Spring step and gel body | `rust/src/body.rs` (`OscStep`, `GelBody`) | `menu/FeedbackEngine.kt` (`OscStep`, `GooBody`) | `spec/body/` | matches swipely bit for bit on all 7 scenes |

Everything else in PLAN.md is still to come.

## How the reference works

- `spec/<part>/scenes.txt` lists scenes as plain ops (kick, push, frame…), read by both sides.
- `spec/refgen/` runs the scenes on **swipely's own code**: `extract.py` copies the needed files or whole
  classes, unchanged, from a swipely checkout, and `run.sh` compiles them with kotlinc and writes
  `spec/<part>/<scene>.csv`. `spec/<part>/SOURCE` names the swipely commit.
- `rust/tests/*_reference.rs` runs the same scenes in Rust and checks every value of every frame
  (tolerance: a couple of units in the last place, for maths libraries that round exp/sin/cos differently).

Regenerate after swipely changes, then run the Rust tests:

```
engine/spec/refgen/run.sh <swipely checkout>     # needs a JDK and kotlinc on PATH
cd engine/rust && cargo test
```
