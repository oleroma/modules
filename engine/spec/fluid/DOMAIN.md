# The liquid in a shape of its own

swipely's liquid fills the goo dot: a square grid reaching `r` radii each way (2.6 at rest, more
when the dot's parts reach further), the dot's shape (circle, rounded square, squircle, icon mask,
round-cone parts) marking which cells are open. Everything in `scenes.txt` is that dot, and it
still matches swipely bit for bit.

An app can give the liquid any other closed shape instead (`FluidInput::domain`, a `Domain`).
oryx-win does, for its frame: a long rounded rectangle round the chosen tab and the input.
swipely has no such shape, so there is no Kotlin reference; `rust/tests/fluid_domain.rs` checks
the behaviour below.

## The shape

- A `Domain` is a signed distance in radii (negative inside) sampled on an even grid over
  `half_x` and `half_y` radii each way from the shape's middle, which is the input's (`cx`, `cy`).
  `Domain::polygon(points, step)` makes one from a closed polygon in radii from its middle.
  Between samples it is bilinear; past them, the nearest edge sample's value plus how far out.
- A cell is open when its centre's distance is below 0. A sparkle stays inside by a margin
  the same way the dot's does (`distance < -margin`); one that leaves is walked back in along the
  distance's slope.

## The grid

- Cells are as big as the dot's at rest: `h = 2 · 2.6 / cells`, `cells` the Liquid detail.
- The grid reaches 2 cells past the shape each way: `nx = ceil(2 · (half_x + 2h) / h)` across,
  `ny` likewise down, at least 4 each. Its rows hold `nx + 2` cells (a wall cell each side).
- **Most cells** (`FluidInput::most_cells`, 40,000 by default): when `(nx + 2) · (ny + 2)` would be
  more, the cells grow (by the square root of the excess, 1% more each try) until it fits. The
  buffers grow to whatever the grid needs; the dot keeps swipely's 82 × 82.
- A new shape (another `Arc`) or a new Most cells refits the grid. The flow, depth, height and ink
  are carried across, sampled at each new cell's place on the old grid; a change of Liquid detail
  starts the grid afresh, as the dot does.
- The glints' grid has `G² = 128²` cells or fewer, square, `2 · √(reach_x · reach_y) / G` radii
  wide, `glint_cols` across and `glint_rows` down.

## What follows the shape

- **Sparkles:** as many to the area as the dot has (`260 · density · share · area / π`, at most
  8,000), placed at random within the shape's box until inside.
- **Ink** pours at (`pour_x`, `pour_y`), radii from the middle, instead of the dot's middle; the
  body's push (`want_push`) and the core flow are read round that point too. All three default to
  the middle, which is the dot's.
  The ink moves every `INK_EVERY = 2` steps, by their summed time at once (always on the first
  step, a fresh one, and after a regrid); on the steps between, the last ink picture stands.
- **Drift** pokes from wandering seeds, one for each dot-sized tile of the shape's box. Each moves at
  `WANDER = 1.5` radii a second (times 0.5..1.5 each step), turns at random (a random walk of
  `WANDER_TURN = 3` radians over a second), bounces off the box's sides, and swirls the other way
  `FLIP = 0.25` times a second; a seed outside the shape doesn't poke. The randomness is a fixed
  integer hash of the seed and the step count, so a run is the same every time.
- **A finger** pushes as on the dot, at 0.4 strength outside the shape, and is not pulled in.
- **Sound pan** for glints and wall hits: `x / half_x`, from -1 to 1.

## The box moving

How the liquid feels its box speed up and slow down (`tick_ax`, `tick_ay`, radii a second squared
once divided by `r`), each 0 none and 1 all:

- `move_swirls` (default 1, as before): every dot-sized tile of the shape gets the dot's own push
  and random eddies (`tiles`): swirls everywhere that all rush the same way.
- `move_slosh` (default 0, clamped 0..3; past 1 it scales the gain, the most and the run below alike, `s` = `max(move_slosh, 1)` for the latter two): real sloshing. Every open cell is pushed back against
  the box's acceleration alike. Each tick is the box speeding up by `a` for `TICK` (1/60 s, as the
  dot's ticks are), so it adds `−â · f · TICK` to the flow, where `â` is its way and
  `f = soft_limit(|a| · SLOSH_GAIN · move_slosh, SLOSH_MOST · s, 1)` (0.5, 300 radii a second squared): a thin
  liquid only takes so much. The push fades as the liquid's mean flow that way nears `SLOSH_RUN`
  (5 radii a second, under the flow map's `VEL`): `f · max(1 − run / (SLOSH_RUN · s), 0)`, so a violent
  throw rocks it hard but never floods the maps. The walls stop it, so with
  Compressibility it piles up against the back wall and rolls back as a wave; swirls start where it
  shears past the walls. When the shape changes, each wall that moved pushes the liquid by it
  at its own speed (how far it went over the time since the shape last changed, at least one flow
  step, `FLOW_S`, so shapes changing faster than the flow steps don't stack their pushes, and at
  most 0.1 s), fading inward over a radius, instead of the set `WALL_PUSH` for each move
  (`WALL_PUSH · (1 − move_slosh)` of it is kept): a wall moving in is a piston and the liquid piles
  up ahead of it, one moving out draws it after it.
- `swirl_burst` (default 0): one burst of `move_swirls`' eddies all through the shape this step,
  toward a random way, as strong as a box speeding up at 600 radii a second squared times it.

## Edge softness

`look.soft_edges` (0..1, default 0) eases what the maps hold into their limits instead of cutting
it off there, with `jm::soft_limit(x, lim, soft)`: `x` as it is up to a knee at
`lim · (1 − soft / 2)`, then `knee + (lim − knee) · tanh((|x| − knee) / (lim − knee))`, signed,
so it bends in with no corner and never passes `lim`. At 0 it is a plain clamp, as the dot has
always had it (its reference traces are unchanged). It softens:

- the flow map's speed, along its own way (127 a top);
- the surface's dimples (its swirl and speed terms, each 1 a top) and its tilt, along its own way;
- the liquid's depth as the height map holds it (0.5 ± 0.5).

Fast swirls pressed against a limit then keep their shape, instead of flat patches with hard,
cell-stepped edges.

## Shallows

What lies on the liquid (oryx-win: the letters typed, the chosen tab's icon and label) is a
`Floor`: `cols` × `rows` spots of cover, 0 open to 1 covered, the first spot's corner at
(`x0`, `y0`) radii from the shape's middle, each spot `step` radii wide. `shallow` is the depth
the water is held at under it, 1 off (its usual depth) to 0 (as thin as it gets, 0.15). It
needs `look.compress` above 0, since the depth only moves then.

- **Cover per cell**: the mean cover over a box round the cell's centre, half a cell plus
  `shallow_soft` · 0.2 radii each way (spots past the floor's edge are open). It is remade only
  when the floor, the grid or the softness changes.
- **Marks**: the app may give what lies on the liquid as shapes instead (`marks`: `Shape`s, each
  centred at (`x`, `y`) radii), a fast SDF with exact edges at any grid size. A cell's cover from
  them is `clamp(0.5 − d / w, 0, 1)`, `d` the signed distance at the cell's centre to the
  shapes and `w` one cell plus twice `shallow_soft` · 0.2 radii: the shapes' area over
  the cell, near enough, so a letter's total cover is the same however fine the grid. With both
  a floor and marks, a cell takes the more of the two. The shapes join with a smooth min
  `blend` radii round (`min(a, b) − h²·k/4`, `h = max(k − |a − b|, 0)/k`; 0 the plain min), so
  close ones melt into one shallow.
- **Rise**: each step the cover a cell has eases toward its target, most of the way in
  `shallow_rise` seconds (`1 − e^(−dt / rise)`, rise at least 0.01 s). A new grid starts risen.
- **The floor** under a cell is `bed = cover · (1 − level)`, `level` = `shallow` kept to
  0.15..1. Lift pushes the flow down the bed's slope as hard as Weigh pushes it down the depth's
  own slope, so the water's top (depth + bed) seeks level: off the letters, round them.
- **Block**: the shallows stand in the flow's way. Before each Squeeze the flow over a cell is
  divided by `1 + 400 · (1 − level)² · cover² · dt`, so Squeeze sends what can't pass round them:
  at `shallow` 0 a covered cell is all but a wall, at 0.5 a quarter as hard, part of the flow
  going over it and the rest round it.
- **Drag**: the flow over a cell slows by `e^(−4 · shallow_drag · cover / depth · dt)`.
- **Hold**: after Heap, water above `1 − bed` over a covered cell moves to its open neighbours,
  shared by how much lower their cover is (evenly when none is lower), `1 − e^(−dt / rise)` of
  it a step. The total depth is kept.
- **Drawn**: while any cell has shallows, the height map's alpha is 255 less 255 · the cell's
  cover (rounded), where the liquid is; 255 everywhere else and whenever none has any. The look
  reads it to draw the shallows' edge to the pixel (`spec/look/SPEC.md`, `shoal`).
- With `shallow` 1, or no floor and nothing still risen, Shallows does nothing: every output is
  as without it.

Tests: `tests/shallows.rs` (held at its depth over a letter, piled beside it; a letter put on
the liquid stirs it; off changes nothing; a letter as a shape holds the water as a drawn one
does; a shape's cover is the same at any grid size; close shapes melt with a smooth min), and the block's own in `blocks/push/shallows.rs`.

## Outputs

`cells_x`, `cells_y` (maps are `(cells_x + 2) · (cells_y + 2)`, rows `cells_x + 2` long),
`reach_x`, `reach_y`, `glint_cols`, `glint_rows`, `glint_cell`. For the dot they are `cells`,
`cells`, `reach`, `reach`, 128, 128 and `2 · reach / 128`.
