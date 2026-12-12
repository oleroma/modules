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
| Numbers | `f32`, swipely's bit for bit (`spec/fluid`) | Full-float grids (`Rgba32Float`, `Rg32Float`, `R32Float`; read as `Rgba16Float`), compute passes, each a dispatch in one compute pass a frame |

Both take the same recipe and pass the same shared cases (on the graphics card within a tolerance,
as the look's golden pictures are). Until a block exists on both, a recipe that uses it runs only
where it does.

## The blocks, and where each runs today

| Block | Does | Processor | Graphics card |
|---|---|---|---|
| `source` | the app's sources: amount added, force, solid (Wall's `gas_source`) | `poke`, `twirl`, `dab` between steps | ✓ (`sim_force`) |
| `swirl` | keeps eddies spinning | ✓ energy-safe (within `share` of what `calm` took) | ✓ energy-safe per cell (within `share` of what drag and the carry's smoothing took), on whirls `Effects::swirl_size` cells wide (the spin averaged over that width) |
| `viscosity` | the flow drags on itself (neighbours alike) | ✓ (the liquid's Viscosity) | ✓ (`Effects::viscosity`, the flow as carried: where it came from; never put back as swirl) |
| `calm` | the flow keeps e^(−rate·dt) of itself | ✓ (goo: rate grows with stirring) | ✓ as Drag (`k.z`) |
| `grip` | flow along a wall is held to the wall's motion | ✓ | ✓ (`Effects::grip`; the grid stays put like the air; a body (`Step::body`) moves, grows and spins by `Effects::spin` through it, so it shoves and drags the gas) |
| `carry` | the flow carries itself | ✓ MacCormack, clamped to its neighbours | ✓ cubic, clamped to its neighbours, traced in hops of at most a cell |
| `squeeze` | the flow can't be crushed | ✓ over-relaxed sweeps, `give` | ✓ one multigrid V-cycle a step (red-black sweeps on coarser and coarser grids, walls kept on each), so grid-wide pressure settles every step; `Effects::squeeze` lets it be crushed: ∇²q − soft q = div − soft q₀, q₀ the pressure carried along by the flow that carried the gas, read only from cells that held gas (a wall has no pressure) |
| `carry_field` | a field rides the flow | ✓ | ✓ one field, the gas (`sim_dye`), squeezable, as thick as its pressure packs it (`sim_pack`: the gas carried times exp(soft·dt·q / cell²), read from the pressure each step, never added up step by step, so it stays bounded and lets go when the push ends) |
| `colour` | the field rides with colours: what each source pours is its own colour, and colours mix where gases meet | – | ✓ (`Effects::colour`: the app's `gas_colour` gives the colour of the gas poured and how much of it is coloured; carried as red, green, blue times the coloured gas and that gas, as the gas is (`sim_tint`), mixing besides the gas's spread by the amount asked; shaders read the colour and the share coloured (`Fluid::colour`). A source can read a picture the app hands over, `sim_picture(uv)` (`Fluid::picture`), such as a record's cover) |
| `settle` | a field sinks through the air toward a body and gathers against its edge | – | ✓ (`Effects::cling`: a drift toward the body's centre, as 1 / r², moved across cell sides from the side it leaves (never made or lost), at most a fifth of a cell a step; nothing crosses a wall, so the gas piles up against the body's edge) |
| `fade` | a field drifts to `to` | ✓ | ✓ to 0 (`k.y`) |
| `spread` | a field blurs | ✓ | ✓ (`Effects::spread`, the gas as carried: blurred where it came from) |
| `buoyancy` | a field lifts the flow | ✓ | ✓ along the grid's y, a ring's outward, or the way the app says, such as gravity's (`Effects::lift`, `lift_way`) |
| depth, shallows, surface, sparkles, ink | the goo's liquid surface and what rides it (`engine::fluid`) | ✓ | – |

Grids: the processor has a box or circle (any shape as a signed distance in `engine::fluid`), walls
all round; the graphics card has a rectangle, or a ring round a shape (log-polar, joined up round
it), with open edges where gas leaves freely. Each side gets the other's grids (plan steps 4 and 5).

## Safety nets removed

The graphics card's passes used to zero a value that was not finite or past a limit (`sim_sane`)
and cap the flow's speed (`sim_speed`). Engine 0.20.0 fixed their three causes at the root and
removed both: swirl is energy-safe, fast gas is traced in hops of at most a cell, and the solver's
grids are full floats (the grid shaders read stays half floats, which every device filters).
`tests/gpu_fluid.rs` checks that swirl never adds energy. Vinyl's look is no longer byte-identical
to Wall's old gas: Olex (2026-12-10) wants only the baseline shared, and Wall's look may change.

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
  {"block": "squeeze", "sweeps": 10},
  {"block": "carry_field", "field": "gas"},
  {"block": "fade", "field": "gas", "rate": 0.6}
]}
```

`edges` and `source` are new: they come to the processor with the ring grid (plan step 5).
