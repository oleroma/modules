# engine: building blocks (design)

Status: **steps 1 to 7 built** (2026-12-01), swipely's reference scenes still bit for bit. The
plain-language part is first; the part for whoever builds it is under "How it's built".

**Scope (Olex):** this work is the blocks themselves, so the engine is flexible enough for future
experiments: more effects, other sims (not only liquids), and later 3D. The experiments are listed in
`/mnt/project-files/engine/FUTURE-SIMS.md` and are not part of this work.

## The idea in one paragraph

Today the liquid is one big machine (`fluid.rs`, about 3,300 lines) where every part reaches into every
other part. We take it apart into **blocks**, like Lego. Each block does one job, can be tested on its own,
and snaps onto the others in a fixed way. An effect, such as swipely's dot or oryx-win's frame, is then just a
**recipe**: which blocks, in which order, with which settings. A new effect means picking blocks, not
writing a new engine.

## The five kinds of blocks

### 🟦 Shapes: the baseplate

Where things happen. A shape is a **signed distance field (SDF)**: for any point, how far it is from the
edge, negative inside. A grid of little squares (cells) is laid over it, and a cell is open when its centre
is inside. Every other block sits on a shape. The same SDF should feed the shader too, so what you see
and where the liquid stops can't drift apart.

- **Circle**, **rounded square**, **squircle**, **icon mask**: swipely's dot shapes.
- **Any outline**: oryx-win's rounded frame round a tab and the input box (today's `Domain`).
- The cell size is measured in real distance, so a block behaves the same on a big shape or a small one, a
  fine grid or a coarse one.

### 🟨 Stuff: what lives on a shape

- **Flow**: at every cell, an arrow saying which way the liquid moves and how fast.
- **Depth**: how deep the liquid is at every cell (it piles up when squeezed into a corner).
- **Ink**: colour floating in the liquid, four layers of it.
- **Sparkles**: thousands of tiny flakes riding the flow.
- **Springs**: things that wobble and settle, such as the gel skin and its lobes (`OscStep`, the gel body),
  and the surface slosh. These don't need a grid: they are a handful of numbers.

### 🟥 Pushers: what makes stuff change

Each pusher does exactly one thing to the stuff, once per step.

| Pusher | What it does | Today in `fluid.rs` |
|---|---|---|
| **Splat** | drops anything at one spot with a soft round edge: a push (**Poke**: finger, tap), a spin (**Twirl**), or an amount of ink, heat or glow (**Dab**) | `splat`, `vortex` |
| **Drift** | a slow, never-still wander | the jiggle in `flow` |
| **Tiles** | spreads a poke all through a long shape | `carry_tiles` |
| **Carried by walls** | moving walls drag the liquid with them | the `part_move` loop in `flow` |
| **Rim follow** | liquid near the skin follows the skin's lobes | the slosh loop in `flow` |
| **Swirl keeper** | stops eddies dying too soon | `confine` |
| **Wall grip** | liquid sticks to or slides along the edge | `grip` |
| **Squeeze** | liquid can't be crushed: it moves aside instead | `project` |
| **Carry** | everything rides along the flow | `advect` |
| **Pile** | lets the liquid heap up and fall back | `weigh`, `pile`, `damp` |
| **Shallows** | raises the floor under what lies on the liquid (letters, icons), so the water there is thin and piles round it | `shallows::{rise, rise_with, lift, block, drag, hold}`, `Marks` (shapes, a fast SDF) |
| **Calm** | slowly brings everything to rest | the calm loop in `flow` |
| **Ink spread** | ink rides the flow and blurs a little, stays off walls | `ink_carry`, `ink_wall`, the sweeps |
| **Sparkle move** | flakes ride the flow, flash, hit walls | `particles`, `bin`, `flash`, `wall_hit` |

### 🟩 Outputs: what you see and hear

- **Pictures** (maps for the shader): the flow picture, the height, the ink colours, the glints.
- **Readings** (numbers): how much swirl, how much squeeze, the fastest flow, where the push is. And
  **moments** (events): a wall hit, a flash, a bubble.
- The shader and the sound take these in. They stay what they are.

### 🔌 Wires: how one block steers another

Any reading can be wired to any setting, with an **amount** (−100 to 100 %) and a **range** (from, to).
This is exactly how sound bank v2 already works: a sound has slots (Level, Pitch, Brightness…), and you
plug a reading into a slot. The blocks get the same thing: Swirl keeper has a "strength" slot, Calm has a
"rate" slot, the lamp has a "brightness" slot, and so on. So "swirl → sparkle brightness" or "finger speed →
thinner liquid" is one wire, saved in the effect's JSON, editable in an editor, never code.

Wires into pushers are applied between steps and kept inside each setting's range, so a wire can never make
the liquid blow up.

## How they snap together

A **recipe** is: one shape, the stuff on it, a list of pushers in order, the outputs, and the wires.
One step of the engine runs the pushers top to bottom, then the outputs read the result.

**swipely's dot today, as a recipe:**

1. Shape: circle (or the chosen dot shape), 40 cells across
2. Stuff: flow, depth, ink, sparkles, gel skin, slosh
3. Pushers: Poke (finger) · Twirl (finger eddies) · Drift · Swirl keeper · Carried by walls · Rim follow ·
   Wall grip · Pile (weigh) · Squeeze · Carry · Pile (settle) · Squeeze again · Calm · Pile (heap) ·
   Sparkle move · Ink spread
4. Outputs: the four pictures, the readings, the moments
5. Wires: sound bank v2's slots, the lamp and glow as they are

**oryx-win's frame:** the same, on an outline shape, with Tiles in place of the finger, plus window shake
and typing tap as Pokes.

**Things that become easy after this** (examples, not promises):

- A **ripple** on a button: rounded square + depth + Poke + Carry + Calm, no ink, no sparkles.
- **Smoke** behind the cursor: any shape + flow + ink + Drift + Carry + Calm, no Squeeze on the edge.
- A **gel button** that wobbles: springs only, no grid at all.
- The same blocks in swipely and oryx-win, so a fix to one block fixes it in both.

## What doesn't change

- **Swipely's dot stays exactly the same, bit for bit.** The reference scenes in `spec/fluid/` (every
  value, every picture's checksum) must still match after every step of the work. That is the safety net:
  if a single number moves, the step is wrong.
- **Speed stays the same or better.** Blocks that today share one pass over the grid stay in one pass
  (for example, Calm also clears the wall cells in the same loop). No extra copying, no allocations per step.
- **The apps don't notice.** `FluidCore`, `FluidInput` and `FluidOutput` keep working as they do; underneath
  they run the swipely recipe.

## How it's built

### Code layout (as built)

```
engine/rust/src/blocks/
  grid.rs        Grid (cells, wall mask, cell centres, near cells, fill_walls), sample(), Domain
  shape.rs       Shape: Shape (box, circle SDFs for recipes), round_cone, DotShape (swipely's dot: head,
                 lobes, icon mask, round-cone parts; inside, keep, part_move)
  field.rs       Stuff: Liquid (flow, pressure, curl, scratch), Depth, Ink, Sparkles
  push/          Pushers, one file each: splat (poke, twirl, dab), drift, tiles, rim, walls, swirl_keeper,
                 grip, squeeze, carry (flow, and any amount: carry_scalar), pile (weigh, settle, heap),
                 calm, sparkle (ride)
  look/          Outputs: readings (swirl, squeeze, total, top), picture (flow picture)
  sim.rs         Recipes: Shape (SDF), Block, Sim (from JSON, poke/twirl/dab, step), plus Spread, Fade,
                 Buoyancy. Spec: spec/blocks/RECIPES.md
engine/rust/src/fluid.rs   swipely's dot: the same blocks in swipely's fixed order, bit for bit
```

Still inside `fluid.rs`: the ink and height pictures, the glints and sparkle flashes, and the order the
dot runs its blocks in. The dot's head is not a true distance yet (its inside test scales with the
margin, as swipely's does), so it stays `DotShape` beside the recipe `Shape`; making it one SDF would move
swipely's numbers, so that waits until Olex wants the dot's look to change.

- A pusher is a small struct with its settings and `fn run(&mut self, g: &Grid, s: &mut Stuff, dt: f32)`.
  The recipe holds them as an `enum Push { Poke(..), Twirl(..), ... }` in a fixed-size list, so a step is a
  plain `match` per pusher: no boxing, no allocation, the compiler can inline each one.
- Every pusher lists its settings (name, unit, range, default) in one table. That table is what an editor
  shows and what wires point at, the same shape as sound v2's slots.
- Wires reuse sound v2's driver model (`amount`, `from`, `to`, fixed lag per reading).

### Keeping it bit-exact

Floating-point sums give different last digits if their order changes, so the move is mechanical:

- Each pusher is first moved **as is**: the same loops, the same order of maths, taking the fields it uses
  as arguments instead of `self`. No tidying in the same step.
- After every move, `cargo test` runs the fluid, slosh, body and domain scenes. All must match exactly.
- Only once everything is moved and still exact may a block be cleaned up, and then each clean-up is its own
  commit with the scenes still exact.

### Steps (one commit each, on one branch)

Steps 1 to 7 are done. Step 7 became an open recipe sim (`blocks/sim.rs`) next to swipely's dot,
rather than rewriting the dot's `step()` as a recipe: the dot's glue (its parts, head and lobes) is
too tied to swipely's numbers to run from a generic list without risking the bit-for-bit match.

1. **Shape:** `Grid` and `Domain` out of `FluidCore` into `grid/`, with `sample`, `resize`, `fit`, `rescale`.
2. **Stuff:** the buffers (`u`, `v`, `su`, `sv`, `p`, `div`, `curl`, depth, ink, sparkles) into `field/`.
3. **Pushers, the solver core:** Squeeze, Carry, Swirl keeper, Wall grip, Pile, Calm.
4. **Pushers, the sources:** Poke, Twirl, Drift, Tiles, Carried by walls, Rim follow.
5. **Pushers, ink and sparkles:** Ink spread, Sparkle move.
6. **Outputs:** pictures and readings into `look/`.
7. **Recipe:** a recipe (JSON) runs any blocks in any order on an SDF shape (`blocks/sim.rs`).
7b. **Dot shape as a block:** the dot's head, lobes, icon mask and round-cone parts move into
   `blocks/shape.rs` (`DotShape`), and Carried by walls into `push/walls.rs`. Done.
8. **Settings table** for every recipe block (name, unit, range, default): `BLOCKS` in `sim.rs`, written
   to `spec/blocks/blocks.json`; recipes are clamped to it. Done. (The dot's own numbers stay swipely's
   fixed constants in `fluid.rs`.)
9. **Wires:** readings drive any recipe block's setting, using the sound v2 driver model (`bank::Drive`),
   from last step's numbers and kept in the setting's range. Done for recipes; the dot keeps swipely's
   fixed wiring.
10. **Proof:** a new effect made only from blocks: rising heat in a rounded box (`SMOKE` in
    `tests/blocks_sim.rs`). Done. Further effects are experiments, listed in FUTURE-SIMS.md.

Steps 1 to 7 change no behaviour and no public API, so the apps need nothing new (engine `0.x.1`). Steps 8
to 10 add recipes and wires to the API (engine minor bump, with a changelog entry). The springs, slosh and
trail are already small blocks; they only get settings tables (step 8).

### Ready for 3D later

Recipes carry `dims` (2 for now; 3 is refused until there are 3D blocks). SDF shapes and Gaussian splats
work the same in 3D, and each pusher has a known 3D form, so a 3D grid is another kind of Shape and
each 3D block is written when an experiment needs it. The 2D blocks stay as they are for swipely.

### Order with sound bank v2

Sound v2 (modules PR #8) merged before step 1, so step 9 can reuse its driver model directly.

### Checks

modules has no build. The full checks (`agent-check`, all spec scenes in Rust and through the Android bridge)
run on Olex's PC while CI is off, once at the end of the work.
