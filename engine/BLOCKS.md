# engine: building blocks (design)

Status: **design**, 2026-12-01. No code has moved yet. The plain-language part is first; the part for
whoever builds it is under "How it's built".

## The idea in one paragraph

Today the liquid is one big machine (`fluid.rs`, about 3,300 lines) where every part reaches into every
other part. We take it apart into **blocks**, like Lego. Each block does one job, can be tested on its own,
and snaps onto the others in a fixed way. An effect, such as swipely's dot or oryx-win's frame, is then just a
**recipe**: which blocks, in which order, with which settings. A new effect means picking blocks, not
writing a new engine.

## The five kinds of blocks

### 🟦 Shapes: the baseplate

Where things happen. A shape is an outline plus a grid of little squares (cells) laid over it, and it knows
which cells are inside. Every other block sits on a shape.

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
| **Poke** | a push at one spot (finger, a tap) | `splat` |
| **Twirl** | a spin at one spot | `vortex` |
| **Drift** | a slow, never-still wander | the jiggle in `flow` |
| **Tiles** | spreads a poke all through a long shape | `carry_tiles` |
| **Carried by walls** | moving walls drag the liquid with them | the `part_move` loop in `flow` |
| **Rim follow** | liquid near the skin follows the skin's lobes | the slosh loop in `flow` |
| **Swirl keeper** | stops eddies dying too soon | `confine` |
| **Wall grip** | liquid sticks to or slides along the edge | `grip` |
| **Squeeze** | liquid can't be crushed: it moves aside instead | `project` |
| **Carry** | everything rides along the flow | `advect` |
| **Pile** | lets the liquid heap up and fall back | `weigh`, `pile`, `damp` |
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

### Code layout

```
engine/rust/src/
  grid/      Shape blocks: Grid (nx, ny, w, h, solid mask, cell centres), Domain, sample(), resize, fit, rescale
  field/     Stuff: Vector (u, v), Scalar (depth, pressure, curl), Ink (4 channels), Sparkles
  push/      Pushers, one file each: poke, twirl, drift, tiles, walls, rim, swirl_keeper, grip,
             squeeze, carry, pile, calm, ink_spread, sparkle_move
  look/      Outputs: flow picture, height, ink picture, glints, readings
  recipe.rs  Recipe: shape + stuff + an ordered list of pushers + outputs; swipely_dot(), oryx_frame()
  fluid.rs   FluidCore/FluidInput/FluidOutput, now a thin wrapper that runs swipely_dot()
```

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

1. **Shape:** `Grid` and `Domain` out of `FluidCore` into `grid/`, with `sample`, `resize`, `fit`, `rescale`.
2. **Stuff:** the buffers (`u`, `v`, `su`, `sv`, `p`, `div`, `curl`, depth, ink, sparkles) into `field/`.
3. **Pushers, the solver core:** Squeeze, Carry, Swirl keeper, Wall grip, Pile, Calm.
4. **Pushers, the sources:** Poke, Twirl, Drift, Tiles, Carried by walls, Rim follow.
5. **Pushers, ink and sparkles:** Ink spread, Sparkle move.
6. **Outputs:** pictures and readings into `look/`.
7. **Recipe:** `flow()` and `step()` become `swipely_dot()`; oryx-win's frame becomes `oryx_frame()`.
8. **Settings tables** for every pusher (name, unit, range, default), written into `spec/blocks/`.
9. **Wires:** readings into pusher slots, using the sound v2 driver model; the default wiring is what swipely
   does today, so nothing moves.
10. **Proof:** one small new effect (the ripple) made only from existing blocks, with its own spec test.

Steps 1 to 7 change no behaviour and no public API, so the apps need nothing new (engine `0.x.1`). Steps 8
to 10 add recipes and wires to the API (engine minor bump, with a changelog entry). The springs, slosh and
trail are already small blocks; they only get settings tables (step 8).

### Order with sound bank v2

Sound v2 (modules PR #8) changes `body.rs`, `sound.rs` and `lib.rs`, not `fluid.rs`. Steps 1 to 7 only touch
`fluid.rs` and new files (plus one `mod` line in `lib.rs`), so they can be done alongside it with no real
overlap. Step 9 reuses sound v2's driver model, so it waits for #8 to merge.

### Checks

modules has no build. The full checks (`agent-check`, all spec scenes in Rust and through the Android bridge)
run on Olex's PC while CI is off, once at the end of the work.
