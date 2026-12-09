# One fluid: liquid and gas are the same simulation

#17 Fluid (Olex, 2026-12-05). Goo's liquid and Wall's gas are one simulation: the blocks of a
recipe ([RECIPES.md](RECIPES.md)), each with an amount, run in order every step. "Liquid" and "Gas"
are only two starting recipes ([presets](#presets)); anything between them is the same blocks at
other amounts, so smoke over water, thick smoke or thin ink need no switch.

## Two implementations, one behaviour

| | Processor (`engine::blocks`, `engine::fluid`) | Graphics card (`engine::gpu`, feature `gpu`) |
|---|---|---|
| Runs in | swipely, Oryx, the playground, Goo lab; the reference | Wall, Goo lab; later Oryx if it wants bigger grids |
| Grid | up to ~12,000 cells (`most_cells`) | tens to hundreds of thousands (Vinyl: 640 × 81) |
| Numbers | `f32`, swipely's bit for bit (`spec/fluid`) | `Rgba16Float` grids, fragment passes |

Both take the same recipe and pass the same shared cases (on the graphics card within a tolerance,
as the look's golden pictures are). Until a block exists on both, a recipe that uses it runs only
where it does.

## The blocks, and where each runs today

| Block | Does | Processor | Graphics card |
|---|---|---|---|
| `source` | the app's sources: amount added, force, solid (Wall's `gas_source`) | `poke`, `twirl`, `dab` between steps | ✓ (`sim_force`) |
| `swirl` | keeps eddies spinning | ✓ energy-safe (within `share` of what `calm` took) | unbounded (`k.x`): to replace |
| `calm` | the flow keeps e^(−rate·dt) of itself | ✓ (goo: rate grows with stirring) | ✓ as Drag (`k.z`) |
| `grip` | flow along a wall slows | ✓ | – |
| `carry` | the flow carries itself | ✓ MacCormack, clamped to its neighbours | plain one-way (`sim_advect`) |
| `squeeze` | the flow can't be crushed | ✓ over-relaxed sweeps, `give` | 20 Jacobi passes |
| `carry_field` | a field rides the flow | ✓ | ✓ one field, the gas (`sim_dye`) |
| `fade` | a field drifts to `to` | ✓ | ✓ to 0 (`k.y`) |
| `spread` | a field blurs | ✓ | – |
| `buoyancy` | a field lifts the flow | ✓ | – |
| depth, shallows, surface, sparkles, ink | the goo's liquid surface and what rides it (`engine::fluid`) | ✓ | – |

Grids: the processor has a box or circle (any shape as a signed distance in `engine::fluid`), walls
all round; the graphics card has a rectangle, or a ring round a shape (log-polar, joined up round
it), with open edges where gas leaves freely. Each side gets the other's grids (plan steps 4 and 5).

## Safety nets to remove

The graphics card's passes zero a value that is not finite or past a limit (`sim_sane`) and cap
the flow's speed (`sim_speed`). Those hide three causes, each fixed at its root in plan step 4:
the unbounded `swirl` (energy-safe swirl instead), a step too long for fast gas (shorter steps when
the flow is fast, by the CFL rule), and half floats overflowing in the pressure (full floats for
the flow and pressure). Then both go. Until then, Vinyl's look is the reference: `wall shot` of
Vinyl through the engine is byte-identical to Wall's own gas.

## Presets

Liquid (goo, as the processor runs the dot today):

```json
{"blocks": [
  {"block": "swirl", "strength": 3, "share": 0.5},
  {"block": "grip", "rate": 6},
  {"block": "squeeze", "sweeps": 20},
  {"block": "carry"},
  {"block": "calm", "rate": 0.5},
  {"block": "carry_field", "field": "ink"}
]}
```

Gas (Wall's gas, as Vinyl runs it: swirl 8 × eddies, fade 0.05 to 1.25 /s, drag 0.1 /s):

```json
{"edges": "open", "fields": ["gas"], "blocks": [
  {"block": "source"},
  {"block": "swirl", "strength": 4},
  {"block": "calm", "rate": 0.1},
  {"block": "carry"},
  {"block": "squeeze", "sweeps": 20},
  {"block": "carry_field", "field": "gas"},
  {"block": "fade", "field": "gas", "rate": 0.6}
]}
```

`edges` and `source` are new: they come to the processor with the ring grid (plan step 5).
