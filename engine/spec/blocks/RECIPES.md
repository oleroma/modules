# Recipes: blocks snapped together as data

A recipe is JSON. The engine reads it into a sim (`engine/rust/src/blocks/sim.rs`, `Sim::from_json`)
and runs its blocks top to bottom once per step. swipely's dot is not a recipe file: it is the same
blocks in a fixed order in `fluid.rs`, kept bit for bit with swipely (`spec/fluid`).

Checked by `engine/rust/tests/blocks_sim.rs`.

## The file

```json
{
  "dims": 2,
  "shape": {"kind": "box", "hx": 1.0, "hy": 1.5, "round": 0.2},
  "cells": 96,
  "fields": ["heat"],
  "blocks": [
    {"block": "buoyancy", "field": "heat", "lift": 6},
    {"block": "squeeze", "sweeps": 30},
    {"block": "carry"},
    {"block": "calm", "rate": 0.3},
    {"block": "carry_field", "field": "heat"}
  ]
}
```

- `dims`: 2 (the default). Anything else is refused for now; 3D is a later kind of grid.
- `shape`: a signed distance in radii from the middle. `box` (`hx`, `hy` half sizes, `round` corner
  radius; the default, 1 × 1) or `circle` (`r`). Cells whose centre is inside are open; the rest, and the
  grid's own edge, are walls.
- `cells`: cells across the shape's wider side, 8 to 512 (default 96). Cells are square.
- `fields`: names of amounts kept at every cell (ink, heat, smoke …), all 0 at the start.
- `blocks`: run in order each step. An unknown block, or a field name not in `fields`, is refused.

## The blocks

Every block and its settings (name, unit, range, default) are in one table, `BLOCKS` in `sim.rs`,
written out as [`blocks.json`](blocks.json) for any editor; a test keeps the two the same
(`WRITE_SPEC=1 cargo test --test blocks_sim` rewrites the file). A setting outside its range is
clamped into it as the recipe is read, so a recipe can't ask a block for something that blows up.

| Block | Settings (default) | Does |
|---|---|---|
| `swirl` | `strength` (3), `share` (0.5) | Swirl keeper: spins the flow up along its swirls, never by more than `share` of what the last `calm` took |
| `grip` | `rate` (6 /s) | Wall grip: the flow along a wall slows at `rate` |
| `squeeze` | `sweeps` (20), `give` (0..1, 0) | The flow can't be crushed; `give` lets it squeeze a little and push back |
| `carry` | | The flow carries itself along |
| `calm` | `rate` (0.5 /s) | The flow keeps e^(−rate·dt) of itself each step; walls hold none |
| `carry_field` | `field` | The field rides the flow |
| `spread` | `field`, `rate` (0.01 radii²/s) | The field blurs into open neighbours (implicit, stable at any rate) |
| `fade` | `field`, `rate` (0.5 /s), `to` (0) | The field drifts to `to`, keeping e^(−rate·dt) of the gap |
| `buoyancy` | `field`, `lift` (4), `ambient` (0) | The flow is pushed up by `lift × (field − ambient)` per second; negative `lift` sinks |

Up is toward the top row (y below 0).

## Wires

A wire lets a reading drive one block's setting, as sound v2's drivers drive a slot (same `amount`,
`from`, `to`, and the same range rule: `bank::Drive::range`).

```json
"wires": [{"reading": "speed", "block": 1, "setting": "rate", "amount": 50, "from": 0, "to": 100, "full": 2}]
```

- `reading`: `speed` (fastest flow, radii/s), `swirl` (mean |curl|), `squeeze` (mean |divergence|),
  `total:<field>`, `top:<field>`.
- `block`: the block's place in `blocks` (from 0); `setting`: one of its settings in the table.
- `full`: the reading that counts as 100 % (default 1). `from`, `to` (0..100 %, default 0 and 100): below
  `from` nothing, at `to` all of it; with the whole range a reading past `full` keeps going.
- `amount` (−100..100 %, default 100): how far the setting moves, as a share of its whole range.
- Each step the blocks start from the recipe's values and each wire adds its move; the result is kept in
  the setting's range. Wires read last step's numbers, so a loop (a block's effect feeding its own wire)
  is a one-step delay, never a runaway within a step.
- A wire to a block or setting that doesn't exist, or from an unknown reading or field, is refused.

## Input between steps

- `poke(x, y, s, fx, fy)`: a push `s` radii wide, felt on the next step (as the dot's finger).
- `twirl(x, y, s, k)`: a spin.
- `dab(field, x, y, s, amount)`: adds `amount` of a field, Gaussian `s` radii wide.

## What the tests hold

- A recipe is read as written; the grid's edge and the shape's outside are walls.
- Broken JSON, `dims` 3, an unknown block and an unknown field are refused with a reason.
- Heat dabbed low in a box rises at least 0.2 radii in 1.5 s, and mostly straight up; no flow is ever
  NaN, and wall cells hold none.
- Stirring a field keeps its amount within 10 %; `fade` at 0.2 /s takes 1 − e^(−0.2) of it in 1 s.
- Every block in the table reads with its defaults, and each default lies in its range.
- A setting past its range is clamped (`calm` rate −5 → 0, `squeeze` sweeps 9999 → 200).
- `blocks.json` is exactly the table.
- A wire from speed to calm's rate leaves calm as written while the liquid is still, raises it once
  the liquid moves, keeps it in calm's range, and never changes the recipe's own value.
- A wire's range: from 20 to 60 %, a reading of 10 % gives nothing, 40 % half, 90 % all.
- Wires to a missing block or setting, or from an unknown reading or field, are refused.
- A poke moves the liquid; `calm` at 1 /s brings its fastest flow under a fifth in 10 s.
