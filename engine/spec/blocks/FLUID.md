# One fluid: liquid and gas are the same simulation

#17 Fluid (Olex, 2026-12-05). Goo's liquid and Wall's gas are one simulation: the blocks of a
recipe ([RECIPES.md](RECIPES.md)), each with an amount, run in order every step. "Liquid" and "Gas"
are only two starting recipes ([presets](#presets)); anything between them is the same blocks at
other amounts, so smoke over water, thick smoke or thin ink need no switch.

## Two implementations, one behaviour

| | Processor (`engine::blocks`, `engine::fluid`) | Graphics card (`engine::gpu`, feature `gpu`) |
|---|---|---|
| Runs in | swipely, Oryx, the playground; the reference | Wall; later Oryx if it wants bigger grids |
| Grid | up to ~12,000 cells (`most_cells`) | tens to hundreds of thousands (Vinyl: 640 × 81) |
| Numbers | `f32`, swipely's bit for bit (`spec/fluid`) | Full-float grids (`Rgba32Float`, `Rg32Float`, `R32Float`; read as `Rgba16Float`, and a gas's colour kept in it), compute passes, each a dispatch in one compute pass a frame |

Both take the same recipe and pass the same shared cases (on the graphics card within a tolerance,
as the look's golden pictures are). Until a block exists on both, a recipe that uses it runs only
where it does.

## The blocks, and where each runs today

| Block | Does | Processor | Graphics card |
|---|---|---|---|
| `source` | the app's sources: amount added, force, solid (Wall's `gas_source`) | `poke`, `twirl`, `dab` between steps | ✓ (`sim_force`) |
| `swirl` | keeps eddies spinning | ✓ energy-safe (within `share` of what `calm` took) | ✓ energy-safe per cell (within `share` of what drag and the carry's smoothing took), on whirls `Effects::swirl_size` cells wide (the spin averaged over that width): the gas's. The liquid has the processor's keeper instead (`Effects::keeper`, see "The swirl keeper" below) |
| `viscosity` | the flow drags on itself (neighbours alike) | ✓ (the liquid's Viscosity) | ✓ (`Effects::viscosity`, solved for the end of the step with the drag, at any thickness: `sim_thick_*`; never put back as swirl) |
| `calm` | the flow keeps e^(−rate·dt) of itself | ✓ (goo: rate grows with stirring) | ✓ as Drag (`k.z`): with the forces when the fluid has no viscosity, else solved with it |
| `grip` | flow along a wall is held to the wall's motion | ✓ | ✓ (`Effects::grip`; the grid stays put like the air; a body (`Step::body`) moves, grows and spins by `Effects::spin` through it, so it shoves and drags the gas) |
| `carry` | the flow carries itself | ✓ MacCormack, clamped to its neighbours | ✓ cubic, clamped to its neighbours, traced in hops of at most a cell (a corrected carry measured no sharper, see below) |
| `squeeze` | the flow can't be crushed | ✓ over-relaxed sweeps, `give` | ✓ one multigrid V-cycle a step (red-black sweeps on coarser and coarser grids, walls kept on each, every cell in a coarser one), so grid-wide pressure settles every step; `Effects::squeeze` lets it be crushed: ∇²q − soft q = div − soft q₀, q₀ the pressure carried along by the flow that carried the gas, read only from cells that held gas (a wall has no pressure) |
| `carry_field` | a field rides the flow | ✓ | ✓ one field, the gas (`sim_dye`), squeezable, as thick as its pressure packs it (`sim_pack`: the gas carried times exp(soft·dt·q / cell²), read from the pressure each step, never added up step by step, so it stays bounded and lets go when the push ends) |
| `colour` | the field rides with colours: what each source pours is its own colour, and colours mix where gases meet | – | ✓ (`Effects::colour`: the app's `gas_colour` gives the colour of the gas poured and how much of it is coloured; carried as red, green, blue times the coloured gas and that gas, as the gas is (`sim_dye_tint`, both in one pass), mixing besides the gas's spread by the amount asked; shaders read the colour and the share coloured (`Fluid::colour`). A source can read a picture the app hands over, `sim_picture(uv)` (`Fluid::picture`), such as a record's cover) |
| `settle` | a field sinks through the air toward a body and gathers against its edge | – | ✓ (`Effects::cling`: a drift toward the body's centre, as 1 / r², moved across cell sides from the side it leaves (never made or lost), at most a fifth of a cell a step; nothing crosses a wall, so the gas piles up against the body's edge) |
| `fade` | a field drifts to `to` | ✓ | ✓ to 0 (`k.y`) |
| `spread` | a field blurs | ✓ | ✓ (`Effects::spread`, after the carry, in stages: as wide as asked on any grid, see "Spread on any grid") |
| `buoyancy` | a field lifts the flow | ✓ | ✓ along the grid's y, a ring's outward, or the way the app says, such as gravity's (`Effects::lift`, `lift_way`) |
| depth, shallows, surface, sparkles, ink | the goo's liquid surface and what rides it (`engine::fluid`) | ✓ | – |

Grids: the processor has a box or circle (any shape as a signed distance in `engine::fluid`), walls
all round; the graphics card has a rectangle, or a ring round a shape (log-polar, joined up round
it), with open edges where gas leaves freely. Each side gets the other's grids (plan steps 4 and 5).

## The physical model (Olex, 2026-12-12)

Every fluid is a thin flat layer obeying the conservation laws, in real units (millimetres on the
screen, one design unit a DIP of 25.4 / 160 mm, and seconds). Liquid and gas are the same
equations with different materials; the plan is the doc "Physically based fluid engine".

- **Mass is kept.** Each cell holds its mass, ρ (1 at rest, stored as ρ − 1): the liquid's depth
  over its rest depth, or the air's density. It moves in two parts each step. First the flow
  before the pressure's push carries it: each side passes the mass that flow sweeps across in the
  step, `u dt` of the upwind cells (whole cells, then a share of the next: the swept-mass flux of
  Lin and Rood), at any speed; both cells beside a side work it out alike, so what leaves one
  arrives in the next. It goes one way across the grid and then the other (x then y, and y then
  x the next step), the second carrying what the first left, so each is a sum along one line
  and no cell can be asked for mass twice. Where the flow pulls apart or runs together by more
  than a cell a step, sides would sweep past each other (two sides taking the same mass, the
  cell between left owing more than it held): each side's sweep is first held between its
  neighbours' (never past the one ahead, never short of the one behind, the same for both cells
  beside it), so every cell gives what it holds and no more, and none ends below empty. The
  second way's sweeps count the room the first way's flow left (its volume, as Easter's split
  does), so an even layer in a flow that squeezes one way and stretches the other stays even.
  (Engine 0.31 and before swept all four sides at once from the same cells and, where a cell was
  asked for more than it held, cut what it gave and floored it at empty: that made mass from
  nothing every step. A shape shaken at Gravity 0.003 ended 15 % heavier, and with Gravity then
  put to 1 the liquid's mass grew ten million times in a quarter of a second.) Then the
  pressure's push moves mass across each side by the pressure difference there, never more than
  the cell it leaves holds, and the flow is pushed by just that mass (below). A still wall
  passes nothing; a moving wall packs the fluid before it and thins it behind. The total
  changes only through an open edge.
- **Pressure comes from the material.** Squeezable, c the speed of its waves: a liquid layer's
  weight (c² = g d, shallow water) or a gas's pressure. The pressure q (a push over the step,
  ρ' c² dt) solves, for the end of the step, Σ_sides ρ_side (q_next − q) − (h / c dt)² q =
  −(ρ* − 1) h² / dt, ρ* the mass the flow carried and ρ_side the mean mass of a side's two
  cells (Casulli's shallow-water solve: a packed side moves more, a dry one none); the mass is
  then ρ* + Σ ρ_side (q_next − q) dt / h², each side's share held to what the cell it leaves
  holds, and the flow v plus what crossed each side over that side's mass (−∇q / h where the
  layer is even, and where a side is nearly dry no more than the film that crossed it: the plain
  slope there is a whole layer's weight over one cell for the whole step, 140 cells a step at
  Gravity 1 and 30 mm, which threw the liquid about and tore it more). So ρ = 1 + q / (c² dt)
  after every step, whatever the speed. Sealed (c = ∞), the fluid can't be packed: the mass is 1
  everywhere and the pressure takes away the flow's divergence. A fluid turning from one to the
  other starts its pressure afresh; a step of another length or softness rescales it. The fluid
  is as stiff as its material: nothing holds it softer. (Engine 0.26 and before held its waves
  to ten cells a step. That hid long steps running away: stirred fast in steps of 1/30 s and
  longer, the flow before the pressure's push emptied patches of cells, the sides between two
  empty cells carry nothing, so the pressure couldn't refill the patch within the step, and what
  it asked there is as large as the layer is stiff. The cure is the step's length, below.)
- **Steps.** The liquid on the graphics chip steps once a frame shown, as long as the frame
  took; a frame longer than 1/50 s is stepped in two or three equal parts (a stalled frame
  counts as 1/20 s). A frame its fastest flow would cross more than 4 cells in is stepped in
  parts too, up to 8, the fastest speed read back from the card a frame late (0.36.2: Stream 3
  at Olex's settings crossed 25 cells a step and ripped the layer into bursts; test
  `a_strong_stream_never_rips_the_layer`). No setting.
  A gas's frame is stepped in parts by the same rule (`gpu::fastest`, `Fluid::frame_with`), its
  sources' kick counted too: a step crosses at most 2.5 cells, the kick it gives in the step
  included. Sealed, a gas carries no mass and may cross 20 cells a step, its jets counted as hard as they push now: a
  reading comes a frame late, when a burst has torn it. (Until 0.73.0 it took one step a frame, and hard jets tore it
  into black holes and specks; test `hard_jets_never_tear_a_sealed_gas_on_a_slow_screen`.) It takes 3 steps a
  frame at most (0.73.2): one that asks for more is cut short and the gas runs slower for it, as a slow frame would
  ask for ever more steps (test `a_slow_screen_never_asks_a_sealed_gas_for_ever_more_steps`). Frozen, only its jets
  count: it goes along with its body, however fast that moves, in one step (0.74.0). (Until 0.58.1 a gas took one step a
  frame whatever its speed; test `strong_jets_never_tear_the_gas_on_a_slow_screen`.)
- **A gas's push is shared round the carry** (`Effects::halved`, 0.64.0). A gas's steps are long (30
  a second, one a frame), and its sources push hard. Half of what they push goes in before the flow is
  carried and half after, and with the first half goes half the last step's pressure, so the gas is
  carried by the flow halfway through the step. (All of it pushed before, not yet answered by the
  pressure, a jet's gas ran together at its foot and left in knots, the thicker the longer the step.
  All of it after, the strands were smooth but blurred.) A liquid takes it all before: it is stepped
  in parts when it runs fast.
- **What the pressure solve leaves is mass.** A step's unsettled pressure is fluid packed or thinned
  that shouldn't be, and with stiff waves it grows step by step unless each cycle settles every
  length: so the coarser grids' answers are read between their cells' true middles (an odd count's
  last cell is narrower; past an open edge the pressure is none half a cell of the grid out,
  `sim_between`), and the coarsest grid is swept until settled (24 sweeps in one pass, over-relaxed
  for its size). The pressure's coarsest is the first of at most 1,024 cells and 52 across, which one
  workgroup sweeps in its own memory (`bottom_level`); friction goes further down. (Until 0.58.1 neither held, and an open gas ran away from its right and bottom
  edges at any Wave speed from about 400 mm/s to just under sealed; test
  `vinyls_gas_holds_at_every_stiff_wave_speed_as_it_does_sealed`.)
- **Poured gas brings its air.** A gas's source pours at rest pressure: it fills a cell the flow has
  thinned toward rest, as fast as it pours, never past it (`sim_poured_air`). Sealed or at rest it
  adds nothing. A liquid's vessel is closed and keeps its mass: what is poured there only dyes it.
  Test `soft_gas_stays_on_the_record_it_pours_from`.
- **Forces are the material's.** Viscosity ν (mm²/s), thinning or thickening when stirred by
  the flow index n (Carreau: ν (1 + γ̇²)^((n − 1) / 2)), friction on the glass under a layer d
  deep (3 ν / d²). Both are solved together for the end of the step, after the carry (a
  coarser cell of that solve is open only where all the cells it stands for are: one half open
  beside a wall overshot when thick, and a thick liquid collapsed, 0.36.2, test
  `a_stream_into_a_thick_deep_liquid_never_runs_away`):
  (1 + drag dt) v − dt ∇·(ν ∇v) = v*, each side's ν the mean of its two cells', walls holding
  the flow beside them to their own motion. It is solved for the change v − v* by red-black
  sweeps, and for a thick fluid (ν dt / h² large: more than three sweeps' worth) by two
  multigrid cycles on the pressure solve's coarser grids, so honey is as thick as its number
  says at any cell size and step. (Engine 0.26 mixed each cell toward its neighbours once a
  step by min(ν dt / h², 0.24): nothing above about 1 mm²/s was any thicker.) A fluid with no
  viscosity skips the solve and its drag acts with the forces. A thin fluid as thick everywhere
  (Vinyl's gas) needs one red and one black sweep, done in one pass (`cs_sim_thin`, 0.79.0; test
  `a_thin_gass_friction_in_one_pass_is_what_its_sweeps_make_of_it`).
- **A raised floor (shallows under text and icons).** The text's or an icon's zone is a floor
  under the liquid as deep as Shallows › Depth leaves the water there (Olex 2026-12-17: "where
  depth is 0, water cant pass there, so it naturally avoids that zone, and if theres some depth
  it can pass, but if its very shallow, its harder for liquid to squeeze in"; "if depth is 1 ...
  disabled completely"). The app feeds each cell how much of it the zone covers (the fed grid's
  fourth float, from the same per-pixel zone the look's dip is drawn from: the host's text map
  alpha for Oryx, the bridge's dip picture for Swipely's icons); the floor rises there by
  `Effects::shallow` of the rest depth (1 − Depth). Everything follows from the water's depth
  over it, nothing else: a side between two cells passes as much as the water's depth across it
  (`sim_face`, the pressure's push; `sim_swept`, the flow's carry; the inks' `through`): flux =
  speed × depth, so at Depth 0 a whole zone passes nothing and the liquid goes round it, as round
  a wall; and thin water rubs on its floor as one over its depth squared (`sim_dragged`), so it
  squeezes in only where it's pushed hard. There is no other knob (Drag and Rise time are gone;
  the floor is there at once). The floor pushes no water off: a cell's mass is of the water over
  its own floor, at rest the same as everywhere, so no water runs off the text and piles round
  it (that pile, a cell coarse, was a second edge beside the letters' own: Olex 2026-12-17, "same
  double depth problem swipely had", "banding"); what a cell holds past its rest raises the
  surface (the height map's blue) only its floor's share as high. Its edge is a slope, not a
  step: Depth slope eases the zone from the shallows' depth back to full depth past the Margin,
  and the floor with it (Olex: "wall but its still has smooth transition"). Tests
  `the_liquid_goes_round_text_at_depth_0_and_gets_over_it_the_more_the_deeper`,
  `at_depth_1_the_text_leaves_the_liquid_as_it_is`, and in the Android bridge
  `an_icon_makes_a_dip_for_the_look_and_the_same_floor_for_the_liquid`,
  `at_depth_1_an_icon_leaves_the_liquid_as_it_was`.

  The zone the host makes from the text as drawn, at every pixel, afresh on each change
  (`Host::zone`, `engine::sdf`): the letters' signed distance (to where they're half covered,
  straight across each square of four pixels), grown by Shallows › Merge so their strokes thicken
  and merge and the gaps and holes between them close, measured again and shrunk back by as much
  (hugging the letters, gaps closed), out to Margin round that and sloping off
  past it over Depth slope of the letters' radius, half their height, as Swipely's icons over
  theirs (`sdf::eased`; Olex 2026-12-16: "grow it and then shrink merged, so our mask can follow
  our letters precisely"; tests `letters_grown_and_shrunk_merge_into_one_zone_that_follows_them`,
  `the_texts_zone_follows_its_letters_at_every_pixel_and_closes_their_holes_when_grown`). Each
  cell takes the share of it the zone covers (exact area). The look draws the dip at every pixel
  from the zone (the text map's alpha, its `shoalAt`), the cells being far coarser than a
  letter: the water's edge lies on the zone's to the pixel wherever the cells fall (test
  `the_waters_edge_over_the_text_lies_on_the_zone_to_the_pixel_wherever_the_cells_fall`). A
  whole line is worked out in a couple of milliseconds at most, off the typing's way (test
  `a_whole_line_of_text_is_measured_well_within_a_frame`). Swipely's icons are fixed, so their
  zones are worked out once and kept; Oryx's text on each change. Parts the app names
  (`Host::set_text_parts`: an icon, its label) keep their own margin; an icon's part is the
  circle round its backplate in place of what lies there (test
  `an_icon_and_its_label_keep_zones_of_their_own`). (Engine 0.37 and before: the chip's liquid
  had no shallows.)
- **The floor's shear counts.** A thin layer shears most through its depth, not across the
  screen: 3 |v| / d between the glass and the surface (`Effects::depth`, the layer's depth in
  cells; 0, as for a gas, leaves it out). The liquid's viscosity follows the whole shear,
  ν (1 + λ² (γ̇² + (3 |v| / d)²))^((n − 1) / 2), λ `Effects::shear_time` (the liquid's 0.25 s),
  and so does its drag on the glass, which then acts with the forces, each cell's own
  (v / (1 + drag dt)), not in the viscosity's solve. With the default Flow index 2 a fast
  stream is held hard and a slow one runs on nearly free: the flow calms fast at first and
  slowly after, as the processor's liquid does by its Calm rule.
- **The surface is the liquid's** (the liquid's maps, `gpu::liquid`). Its height is the layer's
  depth over its rest depth (× the rest depth), its tilt that height's slope read over the dot's
  spacing, so it shines only where the liquid really heaps; nothing else moves it, and a swirl on
  a level layer leaves it level. (Before 0.31 a made-up height dipped in every swirl and where
  the liquid ran fast, so each kept small swirl showed as a lasting shiny dot.)
- **No swirl keeper, no Calm.** The chip's liquid keeps no rule for its look in its flow: its
  swirls turn as fast as the stir and its own physics leave them and die as its viscosity and
  the glass say. (0.29 to 0.32 copied the processor's swirl keeper and Calm, Olex 2026-12-13
  dropped them: the keeper spun small eddies up to about 2.4 times their spin, and a spinning
  layer's middle sinks with its spin squared, so every small swirl emptied to a twentieth of
  the layer and a sloshed liquid filled with dark dots. Without it a swirl's middle keeps about
  0.65 of the layer a second and a half after a stir at the default Viscosity, 0.88 at 0.3.) The per-cell swirl is off for the liquid too.
- **The liquid wanders.** The chip's feeder feeds the processor's Drift (the slow wander that
  never stops) as a force, so a liquid left alone moves as the processor's does (flow 0.9 to
  3.0 over 10 s against 0.9 to 3.1) and is never fully still.
- **A finger only pushes, and only from on the liquid.** Beside it, it touches nothing (until 0.56.0 it
  pushed the edge nearest to it at 0.4 of its strength, as Swipely's finger does all the time). Its push is the whole of what it does; the eddies are what the
  liquid makes of it. (0.28 to 0.33 also stamped small eddies off each of its flanks, a wake
  matching the processor's small eddies, and kept 0.7 of the push; Olex 2026-12-13 found a
  stream under it "too turbulent, granular": a steady stream now leaves a fifth of the small
  eddies, 0.0006 against 0.0027.) The stream pushes steadily the way it points: out from
  the shape's middle where it was pressed, then the way the pointer moves (it wandered at
  random before).
- **The carry.** The flow is read where it came from through a cubic over 4 × 4 cells, kept
  within those it lies between. A corrected carry (MacCormack, back and forth) and a midpoint
  trace were measured against it on eddies 6 cells across (engine 0.27): each kept within a
  hundredth of the same energy, and the correction with a wider limit grew the flow, so the
  carry stays. What wears a fast small eddy down is carrying and pressing in turn, once a step:
  an eddy turning a quarter of a radian a step loses about 2 % of its energy a step. At a
  stir's own speeds the 6-cell eddies keep over three quarters of their energy for 2 s.
- **What rides the flow is carried, not made.** Ink and smoke move with the flow; what the
  picture shows of the gas is its amount times the fluid's mass where it is.

### The liquid's settings

Seven, each a physical quantity or a named model, none overlapping another (`host::settings`,
`material::Layer`), the same seven on the graphics chip and on the processor:
Cell size (one a level) in the Performance group, the other six in Liquid. The processor's liquid reads neither
Turbulence nor Backscatter (it is to go).

| Setting | Unit | Range | Default | What it is |
|---|---|---|---|---|
| Cell size (`detail`, `light_detail`, `saver_detail`, `smooth_detail`, `ultra_detail`: a level's own) | px a cell | 0.5–8 | 1.82 | one cell of the grid, and nothing else sets it: how finely the liquid is drawn; a grid over 250,000 cells (40,000 on the processor) is drawn coarser |
| Viscosity (`nu`) | mm²/s, log | 0.005–5000 | 0.012 (Oryx's own step, so its profile reads unchanged; with no Calm the chip's liquid settles only slowly there: 0.3–1 settles in seconds) | ν at rest: water 1, oil 50–100, honey 2000–10000 |
| Flow index (`flow`) | – | 0.5–2 | 2 | n: below 1 thins when stirred (paint), above thickens (starch) |
| Layer depth (`depth`) | mm | 0.2–30 | 1.5 | d: the drag on the glass 3 ν / d², the shear through the layer 3 \|v\| / d that thickens or thins it, and the waves' speed |
| Compressible (`compressible`) | switch | 0, 1 | 1 | whether the fluid can be squeezed: off, it is sealed whatever Wave speed says (`settings::waves`), as at its last stop |
| Wave speed (`wave`) | mm/s, log | 2–500, the last stop incompressible | 6.64 | how fast waves run: a layer's √(9810 G d) for gravity G (a real 1.5 mm layer 121, nearly level; 6.64 is the old Gravity 0.003, heaping up softly); at the slider's last stop, sealed: it never piles up (gas and liquid alike), and apps write "Incompressible" there (`settings::last_stop`). Past 120 the two look nearly alike, so the slider, which ran to 5000, ends at 500 since 0.58.1 (Olex 2026-12-27, from films of six speeds). It replaced Gravity in 0.48.0: one setting for both fluids |
| Turbulence (`turbulence`) | share of the textbook amount | 0–5 | 1 | the layer's own small 3D eddies, which a 2D flow cannot carry, mixing it as a viscosity ν_t = T · 0.067 · √0.003 · d · \|v\| (Elder's, for a layer over a bed): 1 is real physics, 0 a purely 2D flow, **above 1 a cheat** |
| Backscatter (`backscatter`) | share of the energy taken | 0–2 | 0.3 | how much of the energy those eddies took they give back to the flow as swirls the size of the layer's depth (at least 3 cells), at random, drifting smoothly over 0.2 s: a model (stochastic backscatter), 0 none, **above 1 a cheat** (more back than was taken) |

How wide what stirs it is has a setting for each effect, in cells of the grid (one for every level,
so many times the level's Cell size on the screen; 0.54.0, Olex 2026-12-24: "those settings must be
separate": until then one Feature size set the finger, the pour and the sparkles, and no throw's swirls):

| Setting | Range | Default | What it is |
|---|---|---|---|
| Finger width (`finger_width`) | 3–40 | 7.7 (14 px of 1.82 px cells) | a push at one spot (a finger's, a typed character's, the stream's), across at half its strength; its strength at its middle is the same at any width |
| Pour width (`pour_width`) | 3–40 | 7.7 | how wide ink pours in (gone at 0.6 of it from its middle) |
| Snap swirl size (`snap_swirl`) | 3–40 | 3.85 (7 px) | the random swirls a throw leaves (a snap, a tab switch, a burst, Swirls when moved), on average, each a third narrower to a third wider; narrower ones are as many more as stir the same share of the liquid. Test `a_throws_swirls_are_as_wide_as_their_setting_says_in_a_dot_and_in_a_shape` |

The length the engine reckons in, the ripple, is no setting: 14 px (`pushes::UNIT`, at most half the
shape), or a dot's radius. The sparkles' Size and the shine go by it.

Sealed (no waves at all) is Wave speed at its slider's end (`settings::wave_of` gives
`Effects::wave` 0), for a liquid as for Wall's gas.

**The look rules are fixed**: on the processor, Calm, the swirl keeper and how firmly a finger
grips are Oryx's liquid as it was set (the chip's liquid has the grip only) (`host`'s `RULES`: Density 1.37, Viscosity step
-35, Flow index 2, Temperature 100, Slip 1, Eddies 2). No setting moves them.

**The processor's liquid from the six** (`Host::step`, `FluidLook`'s `wave`, `drag`,
`viscosity`, `flow_index`, `shear`, `shear_time`; all 0 for the apps' own liquid, which is then
bit for bit what it was):

- Its ripple is 14 px, its cell Cell size.
- The glass's drag, 3 ν / d², and the viscosity, both by the chip's law (thicker or thinner by
  (1 + λ² (3 |v| / d)²)^((n − 1) / 2); `blocks::push::friction`, after Calm, taken for the end
  of the step). The viscosity's shear is the layer's through its depth only, not the flow's
  own across the grid.
- Its waves run at 0.68 of the layer's speed √(9810 G d) mm/s. The processor's squeeze also
  holds the liquid up (squeezed, it takes 0.1 s to push back), which the chip has none of: at
  the full speed it heaped two thirds as high as the chip's. Waves faster than half a cell a
  step are stepped in parts (6 at most: past that they run as fast as the grid carries, about
  Gravity 0.1 at the default Cell size and depth).
- It steps 120 times a second (its flow 60 times, as ever).

Measured, a 2 s stir on a 240 × 120 px pill read at 2, 4, 6 and 8 s, processor over chip:

| Settings | Flow | Heaps (thickness sd) | Small eddies |
|---|---|---|---|
| Defaults | 0.83–1.06 | 0.75–1.38 | 0.59–0.79 |
| Viscosity × 10 (0.12) | 0.75–1.03 | 0.63–1.15 | 1.1–1.4 (both nearly smooth: 0.01–0.03) |
| Gravity × 10 (0.03) | 1.02–1.30 | 0.84–1.0 | 0.74–1.13 |
| Detail 0.9 | 0.80–1.04 | 0.75–1.21 | 1.4–1.9 |
| A 28 px ripple | 0.76–0.84 | 0.81–0.99 | 1.3–1.5 |

Not the same yet: on finer cells (Detail 0.9, a 28 px ripple) the processor shows more small
eddies, since its carry keeps cell-sized eddies the chip's wears down; and its heaps fall away
more slowly after a stir (0.75 of the chip's at 2 s, 1.3 at 6 to 8 s).

**The apps' own settings** (`host::profile`): an app's Viscosity step reads from Viscosity as
the viscosity whose drag, in a layer of the default depth, calms a liquid at rest as fast as
the app's step does (Oryx's -35 is the default 0.012; swipely's 37 is 0.23), and its
Compressibility from Gravity (1 at the default 0.003, 0 at 0.009). Density, Temperature,
Eddies, Slip and Steps a second are no setting: each app's stay as they are.

Tests (`tests/gpu_fluid.rs`): a closed box stirred hard keeps its mass to a thousandth and never
goes below empty; a push sloshes back and forth at the wave speed (half a slosh 2 L / c); a
moving solid pushes the fluid aside; changing Compressibility mid-stir stays bounded; uneven
frames give what even ones do; the liquid stirred 13 s stays as deep (it sank 159 to 133 before);
a sealed liquid stirred calms and never speeds up on its own (every cell has a cell on each
coarser grid of the pressure solve: an odd count's last row or column had none, and sealed, the
liquid beside that wall ran away); eddies die as fast as the viscosity says (Taylor–Green
vortices, e^(−2 ν (π / L)² t), within a tenth for ν 3 on 8-cell eddies and ν 1200 on 64-cell
ones; the old capped mix failed the thick one); 6-cell eddies outlive a stir; three Details
(1.3, 1.82, 2.6 px) give the same liquid (speed within a tenth, heaps within 15 %); a screen at
20 frames a second with a 60 px wide push never runs away (it did, in single steps of 1/20 s);
the stiffest layer on the finest grid levels and calms; a swirl's middle keeps at least half the layer a second and a half
after a stir; a liquid left alone fills its shape and only drifts.

**Turbulence and Backscatter** (0.35.0, Olex 2026-12-13: "keep grounding in physics … I just
want to know when I cheat"). A thin layer's flow is 2D only above the size of its depth; below
that it has small 3D eddies of its own, which take energy from the big swirls (so these break
up and fade instead of merging into two or three for good) and hand some back, at random, as
small swirls. On the chip: ν_t is added to the layer's own viscosity in the implicit mix
(`sim_nu`); the energy it took a cell is kept in the velocity grid's fourth channel (where a gas
has Swirl too, in a grid of its own, `sim_taken`: Swirl puts back what the carry smoothed away,
and each works from its own energy, test
`a_touch_of_backscatter_leaves_swirl_as_strong_as_it_was`), and the
next step adds a swirl-only push of that energy times Backscatter, read over 3 × 3 cells: the
curl of a quintic value noise at the depth's scale that drifts from one noise to the next over
SCATTER_TIME (0.2 s), each step's push √(dt / 0.2 s) as strong, so it gives back what was taken
and no more (0.37.0: a new noise every step, at full strength, flickered and ripped deep layers;
test `backscatter_at_its_most_never_rips_a_deep_layer`). Measured at 30 mm, Gravity 1: the big swirls' speed after 8 s falls to half of a purely 2D
flow's (test `a_deep_layers_own_eddies_break_its_big_swirls_up`), and Backscatter 2 keeps
about twice the motion 6 s on, the speed still falling and no cell emptied (test
`backscatter_keeps_the_layer_lively_and_never_runs_away`). In a thin layer (the default
1.5 mm) both are small, as they are in nature.

**Spread on any grid.** A gas's blur (`sim_spread`; with colours `cs_sim_spread_both`, which mix
besides by Colour mixing) crosses each side of a cell from the fuller to the emptier, so gas is
moved and never made; nothing crosses a wall. One explicit step stays smooth up to a quarter of a
cell's area, so the step takes `s` stages of the first-order Runge-Kutta-Legendre scheme (Meyer,
Balsara and Aslam 2012), which together reach (s² + s) / 2 times as far: as many as Spread and
Colour mixing need on this grid (`spread_stages`), usually two to six. (One step held to a quarter
made most of the slider do nothing on a fine grid.) What the small eddies mix in stays held to
0.24 of a cell's area a step. Test `gas_spreads_as_far_as_its_spread_says_on_any_grid`.

**As few passes as the step needs** (0.79.0). What a step costs on a phone is the grids it reads and
writes, not its sums, so passes that read the same cells are one: the flow's divergence, its spin and
the pressure's first red half sweep (`cs_sim_begin`), a coarser grid's first sweep (`cs_sim_start2`),
what a coarser grid adds with the red half sweep after it (`cs_sim_lift_red`). The pressure's grid
holds beside each pressure how solid its cell is, so a neighbour is one read, and what is left
unsettled is asked only where the sweep before left anything. What the app's shader reads is written
in a frame's last step alone. It takes no workgroup memory for it: on a phone that was 2 to 4 times
slower in an ink pass (PR 47). Test `a_coloured_gass_step_stays_as_few_passes_as_it_was_made`.

**A floor under a side** (text at a Depth) lets as much through it in what the flow packs
(`cs_sim_begin`) as in what the pressure moves (`sim_face`), and a cell with every side shut has no
pressure: sealed, one asked for a pressure without end (test
`sealed_the_liquid_goes_round_text_and_settles`).

**The shear remembered** (0.36.0). Flow clear and Flow glow show how stirred the water is. Ink
shows the stretch it went through on its way, not the shear at one instant, so the chip's
liquid carries that with the water: each step the remembered shear eases toward the shear where
the water is now over half a second (`STIR_MEMORY`), read H_REF across as the look reads it.
Read at an instant, a jet's two swirls each had two spots, either side of the middle, where
their own shear and each other's cancel; the water flows on through them, so remembered they
are no longer still. The flow map's alpha holds it (square-rooted against 80 a second, 0 to 254;
255, the processor's, means none remembered and the look reads the shear at that instant).

**The thin film** (0.66.0). With Film light above 0 the liquid carries how thick the film on it is,
against what was laid, in the height grid's third channel. Stirring remakes it, a quarter of the way
for each radius slid at a fast stream's shear (`FILM_SHEAR`, 20 a second) and less in proportion
slower, toward the liquid's depth there (Follow depth) over 1 + Stretching × the shear remembered in
fast streams. So hard stirring draws it and calm water only carries it: its swirls stay when the
liquid stops (Evens out 0), or fade in Evens out's seconds, which the liquid stays awake for. That is
the share Carried by the liquid says (`iri_carried`); the rest of the film is as thick as the depth and
the stir make it right now, so at 0 it shows broad pools that calm down with the liquid. The depth it
follows is the one the height map shows (`thick_of`).

**Liquids mixed: buckets** (0.38.0). The water holds the base liquid and up to eight buckets,
each a `Bucket` (the base liquid too, with the same settings): colour, vividness, dye (0 clear
water to 1 full ink), glow. Every liquid moves as the one liquid does (Liquid › Viscosity, Flow
index, Layer depth, Gravity): a pour changes only how the water looks, never how it moves (Olex
2026-12-14: "it should be just very nice effect of dyed liquid mixing"; liquids of their own
weight or thickness shook the flow a cell at a time and left a grain).

The water carries how much water each cell holds (the WATER layer, 1 at rest) and, a layer each
of one texture array, how much of each poured liquid it holds (its share of the water times the
water, with the colour it was poured in, times that); the rest of the water is the base liquid.
Dye and glow are worked out from the shares where they are used, from what each liquid is now
(read live), in full floats, so liquids that are the same are the same in the water to the bit.
A bucket costs one layer more; each taken away (`FluidInput::removed`, in order) turns its liquid back into
base liquid and those after it move down a layer. The base liquid poured in a colour of its own
(`Host::pour`, an app's ink) is a layer too.

The carry moves the water cell by cell, in full floats: what flows through each side of a cell
(the strip the flow sweeps through it, read off a limited slope: Lin and Rood's flux-form
semi-Lagrangian, one way then the other) leaves one cell and enters the next, and each liquid
goes with that water as its share of it. So a liquid's share in a cell is always a blend of the
shares it came from: never below none or past all, however the flow gathers or spreads the
water, and what's poured stays in the water exactly; only Fade and pours take it out. The water
levels out across each side as its weight would push it, and liquids spread into each other
(Spread, as far as it says on any grid: substeps are added so that each spreads at most 0.2 of a
cell's area; test `inks_spread_as_far_as_spread_says_on_any_grid`). A frame is carried in substeps, each reaching at most 2.5 cells (whole cells go through
a side with all they hold, a part of the next by its slope, never from beyond a wall) and emptying a
cell by at most 0.35 of it, counting only how much faster the flow leaves the cell than it comes in.
The levelling and the spread cross at the cell edge nearest the place the water came from, and with
what the carry itself evens out never come to half a cell (`EVENED_MOST`). (In 0.67.0 they crossed at
the front of a whole-cell hop: a ripple two cells wide turned over each substep and grew, and ink on
fine cells broke into stripes; test `ink_stirred_on_a_fine_grid_never_ripples_from_cell_to_cell`.)
(Until 0.67.0 a side passed a part of one cell at most, so a flow that ran straight through a cell
counted as emptying it: three to five times the substeps for the same picture.) History (all 2026-12-14): the ink was traced back in half floats and
every pour drained; then each liquid was carried on its own, its shares came to more than the
water in one cell and less in the next (a grain) and, set back to none where they went below,
made liquid out of nothing (a little pour took over the shape); then substeps of two cells let a
cell give all its water, its shares over the crumb left ran to millions, and spread as a lattice
of dots. Tests `a_pour_keeps_all_of_itself_however_the_water_moves`,
`a_little_poured_stays_a_little_however_long_it_mixes`,
`buckets_poured_into_thin_stirred_water_stay_within_the_water`.

A pour that moves pours all along its way since the last step, as much in all, and so does a finger's push
(`pour_way`; `FluidInput::finger_dx`): at its end alone, a finger that moved further in a step than its pour is
wide left a row of dots (test `a_fast_fingers_ink_is_a_line_not_dots`).

A pour takes the place of what's under it at Pour's rate and at the rate the water flows through
it, so a stream carries off only the poured liquid (test
`a_stream_poured_over_other_liquids_carries_only_its_own`). It dyes the water all along the way it
came in a substep, so a stream that crosses the pour in a hop or two takes as much
(`poured_into`). Colour is a straight blend by how
much dye each brings (premultiplied, sRGB); dye and glow by share (glow by dye). No surface
tension, oily liquids or reagents (Olex 2026-12-14: "lets take them out and focus on mixing just
liquids"). Tests also `a_pour_of_the_base_liquid_itself_cannot_be_seen`,
`clear_water_poured_into_ink_dilutes_it_and_keeps_its_colour`,
`fade_turns_every_pour_back_into_the_base_liquid`,
`any_two_liquids_meet_without_a_seam_and_come_to_rest`.

### A grid that changes keeps its liquid

When the liquid's shape changes size, its middle moves in it, its ripple or its cells change size,
or the dot's grid reaches further, the liquid is carried by place onto the new grid
(`gpu/regrid.wgsl`) before the step: each new cell takes what lay where it lies, every old cell it
overlaps by how much, each read along its limited slopes. The flow, the pressure, the dyes and the
surface come from the open cells there; the mass from all of them, so what walls still have to
give back is kept; where nothing lay the layer is at rest, plain water. A shape's liquid stays its
size on the screen (a ripple that changes rescales the flow); a dot's is as big as the dot.
Sparkles stay where they were in the liquid. Only `FluidInput::fresh`, or changing between a dot
and a shape, starts the liquid at rest, its flow and heaps with its ink.

The dot's grid reaches out in steps, each 1.2 times the last (2.6 to 7 radii): out at once as far
as the tail needs, back once the tail has been in for a while. Carried every frame, a tail's
opening and closing would blur the liquid.

A wall that moves pushes the liquid once, by how fast it moved (radii a second), in the step it
moves (`FluidCore::feed`). Sloshing is held to `SLOSH_RUN` by the chip's own mean flow, read back a
step late (`FluidCore::flows`).

### The surface beside a wall

The height map's slope and depth within a few cells of a wall come off the plane that lies closest to all
the open cells round (`by_wall`): the slope to those within 5.5 × `H_REF` (a size on the screen, at least
three cells), the depth to those within three cells. (Until 0.68.0 they were a difference between two
places, one of them in the wall, and the one cell's own depth. Along a round or slanted edge both jumped
at each step of the grid's stair, and the light on a thrown shape's edge broke into teeth a cell wide,
plain to see from Cell size 1.5; test
`a_thrown_round_shape_has_no_teeth_along_its_edge_on_any_grid`.) The liquid itself moves as before.

## A gas's own time

Flow speed (`flow_speed`, %, 5 to 100) runs a gas's time slower than ours (`host::gas`'s `Clock`):
everything in it is that much slower, its jets' lives, its drift, curls and fade, so it is the same gas in slow
motion and no thicker (Olex 2026-12-31: "make gas slower without increasing viscosity ... slowly
propagating smoke from sigarette"). The solid in it moves and spins in our time, and its jets travel
round it in ours. A liquid has none: what moves it moves in our time. Test
`slower_flow_is_the_same_gas_in_slow_motion`.

## Jets

A solid in a gas (`Step::body`: Wall's record) blows jets from its rim (`host::jets`, 0.62.0; Olex
2026-12-27: "each effect should be controlled separately ... dont overlap parameters and tangle them").
They pour besides what the app's own source pours. Each jet has its own place, strength, gas, width,
life, lean and sway; no setting moves two of these, and each has a randomness of its own, which stands right
by it (0.72.0; Olex 2027-01-01: "each parameter that can be randomized should go near parameter it relates to").
Those with "yes" under Music may follow it ("Settings that follow the music").

| Group | Setting | Unit | Range | Default | Music | What it is |
|---|---|---|---|---|---|---|
| Jets | Jets at once (`jet_count`) | – | 0–120 | 0 | yes | How many jets blow at the same time out of the edge of the solid in the gas (a record's rim); 0 none. The music's notes blow more of them (Jets from notes). |
| Jets | Random number (`jet_random_count`) | % | 0–100 | 0 |  | How far the number of jets wanders by chance, %: at 100 from none to twice as many, with as many on average. It takes about a jet's life to change. |
| Jets | Strength (`jet_power`) | % | 0–400 | 50 | yes | How hard each jet pushes the gas out, %. |
| Jets | Random strength (`jet_random_power`) | % | 0–100 | 0 |  | How unlike the jets are in strength, %: at 100 most are weaker than Strength and a few up to four times as strong. |
| Jets | Gas (`jet_gas`) | % | 0–200 | 50 | yes | How much gas each jet carries, %. How hard it blows stays as it is. |
| Jets | Random gas (`jet_random_gas`) | % | 0–100 | 0 |  | How unlike the jets are in how much gas they carry, %: at 100 most carry less than Gas and a few up to four times as much. |
| Jets | Width (`jet_width`) | ° | 2–60 | 7 | yes | How much of the edge each jet takes, degrees (all the way round is 360). |
| Jets | Random width (`jet_random_width`) | % | 0–100 | 0 |  | How unlike the jets are in width, %: at 100 from a tenth to nearly twice Width. |
| Jets | Thinner is faster (`jet_thin_faster`) | % | 0–100 | 0 |  | How much faster a jet thinner than Width comes out, and a thicker one slower, as water from a narrower nozzle, %: 0 all as fast, 50 every jet has the same thrust, 100 every jet has the same flow, so one half as wide is twice as fast. |
| Jets | Strands (`jet_strands`) | – | 1–6 | 1 |  | How many strands each jet comes out in, side by side within its width. A strand is never thinner than 1.5 degrees. |
| Jets | Gas between the jets (`jet_haze`) | % | 0–50 | 5 | yes | Gas that seeps from the whole edge without being blown, %. |
| Jets | Dice (`jet_dice`) | – | 1–99 | 1 |  | Another number throws the dice of everything random about the jets again: other places and strengths, just as random. |
| Jet life | Life (`jet_life`) | s | 0.2–20 | 2 | yes | How long a jet blows before it dies and the next one starts, seconds. At the last stop the jets never die. A note's jet lives as long as the note. |
| Jet life | Random life (`jet_random_life`) | % | 0–100 | 0 |  | How unlike the jets' lives are in length, %: at 100 from a tenth to nearly twice Life. |
| Jet life | Swell (`jet_rise`) | % | 0–50 | 30 |  | How much of its life a jet takes to reach full strength, %: 0 bursts out at once. |
| Jet life | Die away (`jet_fall`) | % | 0–50 | 50 |  | How much of its life a jet takes to fade out at the end, %: 0 stops at once. |
| Jet life | Firing waves (`jet_waves`) | – | -8–8 | 0 |  | The order jets start in. 0: all together. 1: one after another, once round clockwise in one life. 3: at three places at a time. Below 0: anticlockwise. |
| Jet life | Random start (`jet_random_start`) | % | 0–100 | 0 |  | When a new jet starts, %: 0 in the order Firing waves sets, 100 at any moment, now several at once and now none for a while. |
| Jet place and direction | Travel (`jet_travel`) | turns/min | -60–60 | 0 | yes | How fast the jets move along the edge while they blow, turns a minute (below 0: anticlockwise). At the solid's own speed they turn with it. |
| Jet place and direction | Random place (`jet_random_place`) | % | 0–100 | 0 |  | Where a new jet starts, %: 0 evenly spaced, 100 anywhere on the edge. A note's jet starts anywhere. |
| Jet place and direction | Lean (`jet_lean`) | ° | -80–80 | 0 | yes | Which way the jets point, degrees from straight out (above 0: clockwise). |
| Jet place and direction | Random lean (`jet_random_lean`) | ° | 0–80 | 0 |  | How far a jet may point to either side of Lean, degrees. |
| Jet place and direction | Sway (`jet_sway`) | ° | 0–80 | 15 | yes | How far each jet swings to each side, degrees. |
| Jet place and direction | Sway time (`jet_sway_time`) | s | 0.2–20 | 2 |  | How long one swing there and back takes, seconds. |
| Jet place and direction | Sway offset (`jet_sway_offset`) | ° | 0–180 | 0 |  | How far each jet's swing is behind its neighbour's, degrees of a swing: 0 all swing together, 180 neighbours swing opposite ways. Rounded so that it closes all the way round. |
| Jet place and direction | Random offset (`jet_random_sway`) | % | 0–100 | 0 |  | How far out of step the jets swing, %: 0 as Sway offset sets, 100 each on its own. |

- **A jet's life.** A jet swells over the first Swell of its life and fades over the last Die away, both
  as a smooth step, then the next one starts in its place, its dice thrown anew. Firing waves k starts
  jet i of n at i k / n of a life. At Life's last stop the jets are always at full strength, so Swell,
  Die away, Firing waves, Random start and Random life do nothing (`gas::acts`).
- **Chance as in nature** (0.65.0). At Random start 100 a jet starts up to 6 lives from its turn, to either
  side (`START_FAR`), so starts fall like rain: at times many jets, at times few, with Jets at once as the
  mean. Lower down it stays near its turn (half a life at most, plus 5.5 lives times the share to the
  fourth). Random strength and Random gas mix the mean with an exponential's share, at most 4 times it:
  most jets are small and a few are big, and the mean stays.
- **Their number.** Jets at once are evenly spaced. When there are fewer (by the music, or by Random number, which
  wanders from one chance number to the next in about a life), they go so that those left stay spread, and when
  there are more, they come between the others. None of those that blow moves. The last of an uneven number blows in
  part (`Control::places`).
- **Thinner is faster**, for every jet: its speed goes as 1 / width to the power Thinner is faster / 100, from a jet as
  wide as Width, so its push goes as the square of that. At 50 all jets have the same thrust, at 100 the same flow.
  Its gas goes with its speed, so that it leaves as dense.
- **What leaves the rim** is worked out on the processor once a frame at 1,024 places round it, clockwise
  from the left: gas, and the push on it straight out and clockwise (`Jets::rim`). The solver
  reads it as a texture (`Fluid::rim`, `sim_rim`) and gives it to the air just outside the rim, thinning as
  e^(-depth / 1.03 mm), none past 3.43 times that: gas at 7 a second, push at 1,176 mm a second². They are
  lengths on the screen, so a jet is as strong and as deep however big its solid is (0.80.0; they were 0.035 and 40
  radii, and a record twice as big blew twice as hard). Round Vinyl's record on the phone's second page, 29.39 mm
  from middle to rim, they are what they were.
- **The dice** are a hash of Dice, the jet's number and which life it is on, so the same settings give the
  same jets in every app, on every device.

Tests: `host::jets` (what each setting does to the rim), `gpu_fluid.rs`'s `jets` (none by default; as many
as asked, on their own sides; a stronger one reaches further and carries as much).

### Jets from notes

The engine listens to the app's sound (`host::music`, 0.69.0), and each note and hit in it may open a jet (Olex
2026-12-31: "lows control thick jets, they persist as long a low and they as strong as any low at any moment").
They blow beside the others, or alone (Jets at once 0). They are jets as the others are (0.72.0; Olex 2027-01-01:
"unify all that can be unified and organized, purge overlaps"): every slider of the jets is theirs too, but those
of when and where a jet starts and how long it lives, which the note says.

| Group | Setting | Unit | Range | Default | Music | What it is |
|---|---|---|---|---|---|---|
| Jets from notes | Lows (`note_lows`) | % | 0–1000 | 0 |  | Each low note and hit in the music (kick drum, bass) opens a jet of its own somewhere on the edge, which blows as hard as that sound is loud at that moment and closes when it ends: how hard at its loudest, % of Strength, and with as much more gas; 0 none. In all else it is a jet as the others are. |
| Jets from notes | Lows width (`note_lows_width`) | % | 10–1000 | 270 |  | How wide the lows' jets are, % of Width. Pitches between lows, mids and highs are as wide as they are high. |
| Jets from notes | Lows jets (`note_lows_jets`) | – | 1–12 | 1 |  | The most jets one low sound blows: each sound throws the dice for a number from 1 to this. Each jet is as hard as one alone, starts somewhere of its own, and has its own throw of every Random slider (lean, strength, gas, width, swing). |
| Jets from notes | Mids (`note_mids`) | % | 0–1000 | 0 |  | The same for the mids (voices, chords, snare): how hard their jets blow, % of Strength; 0 none. |
| Jets from notes | Mids width (`note_mids_width`) | % | 10–1000 | 100 |  | How wide the mids' jets are, % of Width. |
| Jets from notes | Mids jets (`note_mids_jets`) | – | 1–12 | 1 |  | The most jets one sound among the mids blows, a number by chance from 1 to this. |
| Jets from notes | Highs (`note_highs`) | % | 0–1000 | 0 |  | The same for the highs (cymbals, hats): how hard their jets blow, % of Strength; 0 none. |
| Jets from notes | Highs width (`note_highs_width`) | % | 10–1000 | 35 |  | How wide the highs' jets are, % of Width. |
| Jets from notes | Highs jets (`note_highs_jets`) | – | 1–12 | 1 |  | The most jets one high sound blows, a number by chance from 1 to this. |
| Jets from notes | Keep apart (`note_apart`) | % | 0–100 | 60 |  | How far from the jets that blow (or did a moment ago) a note's jet opens, %: 0 anywhere by chance, 100 always where it is furthest from them all, between them by chance among the places that are clear enough. |
| Jets from notes | Room in sight (`note_room`) | mm | 0–50 | 0 |  | A note's jet counts as in sight where at least this much of the gas in front of it is on the screen, mm. Each sound's first jet opens in sight, and of its others as many as that part of the edge has when all of it shows. 0: anywhere on the edge, seen or not. |
| Jets from notes | Die away after a note (`note_fall`) | s | 0.02–2 | 0.12 |  | How long a note's jet takes to die away after its sound has ended, seconds. |
| Track volume | Louder is stronger (`note_loud`) | % | 0–200 | 100 |  | How much harder the jet of a note that is loud in the track blows than a quiet one's, %: 100 as much as it is louder, by the loudest of its kind lately; 0 all alike; more, and the quiet ones blow hardly at all. How loud the phone or computer plays doesn't matter here. |
| Track volume | Louder has more gas (`note_loud_gas`) | % | 0–200 | 100 |  | How much more gas a loud note's jet carries than a quiet one's, %: 0 all alike; 100 as much as it is louder. |
| Track volume | Louder is wider (`note_loud_width`) | % | 0–200 | 0 |  | How much wider a loud note's jet is than a quiet one's, %: 0 all alike; 100 as much as it is louder. The loudest have the widths of Jets from notes, the others less. |
| Device volume | Device volume drives (`device_volume`) | – | 0–1 | 0 |  | Whether how far up the phone's or computer's volume is moves the jets, all of them, as the sliders below say. Off, it moves none of them. At volume 0 an app on a phone hears no music, so no note blows a jet either way. |
| Device volume | Stronger (`device_power`) | % | 0–300 | 100 |  | How much harder the jets blow with the volume all the way up, %: 100 twice as hard; halfway up, by half of this. |
| Device volume | More gas (`device_gas`) | % | 0–300 | 100 |  | How much more gas the jets carry with the volume all the way up, %. |
| Device volume | Wider (`device_width`) | % | 0–300 | 0 |  | How much wider the jets are with the volume all the way up, %. |
| Listening | Lows up to (`lows_to`) | Hz | 60–500 | 200 |  | Sounds below this pitch are lows, Hz, for everything that follows the music. |
| Listening | Highs from (`highs_from`) | Hz | 1000–8000 | 3000 |  | Sounds above this pitch are highs, Hz, for everything that follows the music. |
| Listening | Quietest heard (`quietest`) | dB | -60–-6 | -24 |  | The quietest sound that counts, dB below the loudest lately. |

- **Heard as an ear hears.** 66 filters split the sound by pitch, 40 Hz to 14 kHz: 12 an octave among the notes
  (160 Hz to 3 kHz), 4 elsewhere. 200 times a second of the sound's own time, whatever the frame rate, each
  one's strength is read. Treble is made up for (3 dB an octave), and a loud sound hides much quieter ones
  beside it.
- **A sound is one voice.** A peak struck just now (6 dB over what was there; below the notes and above them 3.5 dB within 20 ms,
  as a kick adds little to a bass that holds, 0.73.1) starts a voice, and so does one that swelled up and has stood out for 0.15 s. Struck again while it dies down, as a drum still ringing is, the old
  one ends and a new one starts elsewhere. A gliding sound (a kick drum's) keeps its voice. A note's harmonics
  are part of it. Noise, such as a hat, is a voice or two, not one a filter.
- **A voice lasts as long as its sound** (0.72.1). A held note goes on, as loud as it was, behind a hit that hides
  or covers it, for up to 0.4 s, and the hit is a voice beside it until it has come down to the note. A hole of
  up to 60 ms in a sound doesn't end it.
- **Its loudness** is 0 to 1 of the loudest of its part (lows, mids or highs) lately, with a memory of 12 s and as
  loudness is felt (strength to the power 0.6). So the song's volume doesn't matter, and quiet passages stay
  quieter. Hiss alone is silence. With no samples for 0.15 s the voices die away.
- **Its jet** opens anywhere on the rim by the dice and stays there. Its strength and gas are its loudness
  times a share of Strength and Gas, and its width a share of Width, by its pitch: Lows, Mids and Highs (and their
  widths) at the middle of each part, in between what lies between, and half as steeply on beyond the lowest and the
  highest (0.77.0). A part at 0 blows none, and bends no other's.
- **Louder in the track** (0.76.0), at the loudest a sound has been: its jet's strength, gas and width each go with
  that loudness to the power of their own slider (Track volume). As the sound dies its jet dies with it at any of them.
- **The device's volume** (`gases.volume`, 0.76.0) is another thing: with Device volume drives on, every jet's Strength,
  Gas and Width are 1 + slider × volume times themselves. (At volume 0 Android hands an app silence, so notes blow no jets there.)
- **It may be several** (0.73.0). The number is thrown once, as the sound starts, and each jet has dice of its own. With
  Room in sight, a place counts only if the point that far out from the rim is inside the gas's rectangle; if none
  of 64 throws does, the first counts. A sound's first jet opens there (0.77.0); of the others, as many as
  make the jets of its part (lows, mids, highs) that blow together as many there as the seen share of the rim (0.76.1). A jet keeps its place on the solid as long as it lasts.

Tests: `host::music` (a held bass, a swelling one, kicks, a chord, a string's harmonics, hats, a whole band,
volume and hiss, ringing kicks, notes held through drums, a kick over a bass, a trembling note, a note over a
ringing kick, two notes a tone apart, kicks over a held bass in a full song, a wobbling bass), `host::jets` (widths, speeds, places, several for one sound, places in sight), `gpu_fluid.rs`'s `jets` (at every setting's top the gas
holds, on coarse and fine cells).

## A solid without a source, and its picture's colours

An app that gives no source has its `Step::body` solid (`host/cover.wgsl`, 0.80.0): open from 0.995 of its radius out.
With Cover colour (`cover_colour`, %, 0) above 0 and a picture on the body, that share of what the jets blow takes the
picture's colour under each jet: the mean of three places from 0.985 of the radius in by Colour from deeper in
(`cover_deeper`, % of the radius, 0 to 50, 3). The picture turns with the body (`Gases::turn`). At 0 the gas carries
no colour, and costs nothing for it. Tests: `gas_freeze.rs`'s `jets_take_the_colours_of_the_picture_on_the_solid_as_it_turns`,
`a_solid_without_a_source_holds_no_gas`.

## Settings that follow the music

A gas's setting may follow the music (`host::follow`, 0.72.0; Olex 2027-01-01: "each parameter that can be driven by
music loudness, mid high and lows ... should have that near them"), each by a control of its own, the same for
all: those of the jets and the light behind marked in their tables, and Viscosity, Turbulence, Backscatter, Drag, Swirl, Flow speed, Rise, Grip, Cling, Spread, Fade.

| Setting | Values | Default | What it is |
|---|---|---|---|
| Music (`<name>_follows`) | 0 None, 1 Loudness, 2 Lows, 3 Mids, 4 Highs | 0 | What in the music moves it. |
| By how much (`<name>_by`) | -3–3 | 0.6 | How far. |

- At a beat b (0 to 1) the setting is times 1 + b × By, or below 0 divided by 1 + b × -By: 1 doubles it on a full
  beat, -1 halves it. It may go past its slider's end, never below its start. One at 0 stays at 0, and one at a last
  stop that stands for more than its number (Life: for ever) stays there.
- **A beat** is 0.6 of how loud the sound is, on the scale the notes are heard on, and 0.7 of how much louder it is
  than lately (0.8 s), 1 at most: a held bass moves the setting some, each kick fully. It rises at once and
  dies down in 0.12 s. Loudness is all the sound together; lows, mids and highs are split at Lows up to and
  Highs from.
- Notes' jets follow too: with Strength following the lows, every jet is harder on a kick.
- An app gets the same beats for what it moves itself (`Gases::beats`).

Tests: `host::follow`, `host::music` (a kick, a hat, a held bass), `gpu_fluid.rs`'s `jets`.

## The freeze

While the solid in a gas is paused (`Gases::pause`), with Freeze on pause on, the gas freezes: its swirls hang
where they are, as in thick cold honey that is completely still but can be stirred (`host::freeze`, 0.71.0; Olex
2026-12-31: "the viscosity of the gas should suddenly rise ... frozen pattern of the swirls"; 2027-01-01: "in front of
the movement it opens up and flows outward and around object, and then it follows surface and it closes up behind
it. So object does not create empty space").

| Setting | Unit | Range | Default | What it is |
|---|---|---|---|---|
| Freeze on pause (`freeze`) | | 0, 1 | 0 | Whether it freezes. |
| Freezing time (`freeze_time`) | s | 0.05–5 | 1.5 | From a gas to frozen through. |
| Thawing time (`freeze_thaw`) | s | 0.05–5 | 0.8 | And back. |
| Frozen viscosity (`freeze_nu`) | mm²/s, log | 10–100,000,000 | 100,000 | ν, how thick it gets: low, hot honey, high, very cold. |
| Light while paused (`pause_glow`) | % | 0–100 | 73 | How bright the gas's light still is on the screen (0.80.0). |

- The light follows the pause, with Freeze off too (0.80.0): over the Freezing time the rim light, the glow and with
  them their bloom fall to Light while paused, and what drifts in them comes to a stand; over the Thawing time all of it
  comes back. (Of light, that is the square: a screen's numbers aren't light.)

- Viscosity alone would carry a push further the thicker the gas. So the frozen gas is also held where it is by a
  drag ν / L² (Brinkman's law, a thick fluid in a fine mesh): what the solid drags along falls to 1/e over L, whatever ν is, and the
  flow stops within L² / ν seconds.
- L is 3 mm up to ν = 100,000, and ten times thinner each thousand times thicker above it: the thicker the gas,
  the less of it the solid stirs. Below about 1,000 the hold is soft: much of the gas swings along and creeps on
  after. What makes room for the solid has to go round it however thick the gas, and spreads about as far as the
  solid is wide. (A setting for how far that goes, a gas stiffer away from the solid, came and went: Olex
  2027-01-01, "it works like margin around vinyl, that's not what I want".)
- The viscosity rises by the same factor each moment, from where its hold is just felt (0.3 a second), so the
  swirls slow down all the while. What blurs or thins the gas stops first, and its swirls stay sharp. What
  changes a gas by itself (fade, spread, colour mixing, rise, cling, swirl, turbulence, backscatter)
  slows to nothing as it freezes.
- The jets stop the moment the solid is paused (Olex 2027-01-01: "jets should stop shooting right away when we
  pause"), and come back as the gas thaws.
- Frozen, it keeps its volume (no Wave speed: one that can be squeezed evens out first): what makes room for the
  solid flows round it and closes behind it. Such a flow has no swing of its own, so a solid taken back the way
  it came leaves the swirls nearly as they were.
- The flow is solved once a frame, in three pressure cycles while the solid moves, and goes along with the solid
  through the step (`sim_back_by`), so a fast swipe costs no more steps than a slow one.
- Frozen and left alone, no step is taken.
- Frozen or not, a gas says when it needs its app (`Gases::needs`, `host::rest`, 0.80.0): not once nothing blows,
  no light goes up or down, and what gas there is stands frozen or is too thin to show (under 0.001 everywhere,
  as read back from the card), for half a second. Anything told anew wakes it: its place, its body, a setting, its picture.

It is right when (`rust/tests/gas_freeze.rs`): a paused gas stays as it is and has no flow; where a solid moved
away, slow or fast, there is gas again, and none is lost; taken back, the swirls are nearly as they were; it stays
so; the thicker, the less of the gas moves; and it flows again after, none of it blown away.

## The light

A gas has one light (`host::lights`, `gpu::light`, 0.78.0; Olex 2027-01-02, through Wall's project: one light source,
no beams, the light behind and the rim light one), and may glow by itself. Each is off at 0, by itself, and then
costs nothing; with both off nothing is worked out. It replaces the light behind of 0.70.0 and what Vinyl drew itself.

| Group | Setting | Unit | Range | Default | Music | What it is |
|---|---|---|---|---|---|---|
| Base liquid | Glow (`glow_liquid`) | – | 0–4 | 1.29 | yes | How much its dye glows: it is fluorescent and gives off light in its colour as much as there is of it (0 none; with Dye 0 there is no dye to glow). A gas glows in its own colour, 1 as bright as white where it is thick. |
| Glow | From depth (`glow_depth`) | – | 0–1 | 1 |  | How much the glow follows the liquid's depth: 1 brighter where it heaps up and dimmer where it thins, as a real fluorescent layer; 0 even, whatever the depth. |
| Glow | From speed (`glow_speed`) | – | 0–6 | 0 |  | How much brighter it glows where the liquid moves fast, and in a gas mostly where it whirls fast, levelling off: a look, not physics (0 none). |
| Rim light | Brightness (`rim_light`) | % | 0–1000 | 0 | yes | How bright the lamp behind the solid in the gas (a record) is, %: its light leaves all round the solid's edge and shows where it meets gas. 0 off. |
| Rim light | Hue (`rim_hue`) | ° | 0–360 | 40 |  | The light's colour, degrees round the colour wheel. |
| Rim light | Vividness (`rim_vivid`) | % | 0–100 | 25 |  | How vivid that colour is, %: 0 white, 100 the pure hue. |
| Rim light | Edge width (`rim_edge`) | mm | 0–5 | 0 | yes | How wide the lamp itself shows past the solid's edge, mm: a bright line round it in the gas's colour, whether there is gas there or not. 0 none. |
| Rim light | Reach (`rim_reach`) | mm | 1–300 | 60 |  | How far from the edge the light has faded to half, mm: small, a thin glow close to the edge; big, it fills the screen. At the last stop it only thins out as it spreads. |
| Rim light | Through gas (`rim_through`) | mm | 0.5–300 | 10 |  | How far the light gets through thick gas before a third of it is left, mm. Short: clouds are bright on the side the light comes from and throw dark shadows. Long: it shines through them all. |
| Rim light | Scatter (`rim_scatter`) | % | 0–98 | 70 |  | How much of the light the gas stops is passed on inside it, %, and lights the gas round it: thick clouds are lit from within, and shadows fill with soft light. 0: only what the light hits straight shows. |
| Rim light | Relief (`rim_relief`) | mm | 0–20 | 6 |  | How far the thickest gas stands off the screen, mm, for the light to shade it round: bright on the side toward the record, dark on the far one. 0 flat. (A cheat: the gas itself is flat.) |
| Rim light | Dust in the air (`rim_dust`) | % | 0–30 | 2 |  | Fine dust all through the air, % of thick gas: a soft halo of the light round the edge, with the shadows the clouds throw in it. 0: light shows only on the gas. |
| Rim light | Unevenness (`rim_uneven`) | % | 0–100 | 0 |  | How unlike the light is round the edge, %: 0 the same all round, 100 patches from dark to three times as bright that reach from half to twice as far and melt into each other. |
| Rim light | Patch size (`rim_patch`) | mm | 3–150 | 30 |  | How big those patches are, mm: small, a frayed edge; big, a few wide swells. |
| Rim light | Patch drift (`rim_drift`) | times/min | 0–120 | 6 |  | How fast the patches turn into others, times a minute; 0 they stand still. |
| Gas colour | Colour variety (`gas_variety`) | % | 0–100 | 0 | yes | How far apart the gas's own colours (a cover's, say) lie in it, %: 0 one even blend of them all, 100 clouds of each that melt into each other. |
| Gas colour | Colour size (`gas_variety_size`) | mm | 3–150 | 30 |  | How big a patch of one colour is, mm. |
| Gas colour | Colour drift (`gas_variety_drift`) | times/min | 0–120 | 15 |  | How fast the patches turn into other colours, times a minute; 0 they stand still. |
| Bloom | Bloom (`gas_bloom`) | % | 0–200 | 0 | yes | How much of the gas's light, its glow and the lamp's, spills over all round it, the solid too, as bright light does in the eye, %. 0 none. |
| Bloom | Bloom size (`gas_bloom_size`) | mm | 1–30 | 5 |  | How far it spills, mm. |

- **The lamp** is behind the solid and its light leaves all round the rim. It is followed out at 1,024 places round,
  through 256 places each, weaker as 1 / distance as it spreads, and by e^(-gas met / Through gas): Beer and
  Lambert's law. So a cloud is bright toward the lamp and throws a shadow.
- **Reach** thins it once more, by 2^(-(d / Reach)^1.5), d the way from the edge: half at Reach, a seventh twice as
  far out. None at its last stop.
- **Unevenness** makes patches, brighter and reaching further in one place, dimmer and nearer in another, by one
  smooth chance (gradient noise in the plane and in time, as big as Patch size, drawn out to twice its size outward,
  or it broke up into clouds; more, and it became rays). As much light in all as an even one's, from none to three
  times as much at a place, and from half to twice as far. Patch drift runs it, in our time.
- **Edge width** shows the lamp itself as a line round the solid: e^(-d / width), in the gas's colour.
- **Scatter.** Of the light a place in the gas stops, this much is sent on evenly all round, in the gas's colour, and
  meets more gas. It is solved with holographic radiance cascades (Freeman, Sannikov, Margel 2025,
  arXiv 2505.02041) on at most 5,000 cells (30,000 gave the same picture, to 7 steps of 8-bit colour). One more
  scattering goes in each frame, so a flash takes a few frames to fill a thick cloud. At 0 none of it runs.
- **Relief** (a cheat: the gas is flat) shades the straight light as if a cloud were round and stood off the screen
  by Relief × (1 - e^(-gas)): times 1 + n · a, n how much that surface leans and a the way the light goes.
- **Dust** is a thin even gas that only light sees: it stops and scatters as the rest does, without a colour.
- **The gas's own glow** (the liquid's Glow settings, for a gas): made = 1 - e^(-0.7 gas), and light = made × (0.3 +
  1.5 made) at From depth 1, made alone at 0, times 1 + From speed × s / (1 + s), s = (spin / 20 a second)² +
  (speed / 175 mm a second)². It whitens from 0.9 to 2.4, up to 0.65. These are Vinyl's own numbers, and like the
  edge they are the screen's (sRGB), not light: linear, the same gas looked pale and flat.
- **What is seen** is the light a place meets, straight and scattered, times its colour times 1 - e^(-gas), and the
  glow. Bright light levels off, half keeping its colour, half going white, and two bright lights join softly.
- **Colours.** The app gives up to four (`Gases::tint`); each is lifted to its hue at full brightness. They are
  blended in OKLab, by shares e^(4 · Colour variety · n), n smooth chance numbers of 0 to 1 in the plane and in time:
  at 0 one even blend. Gas that carries a colour (`gas_colour`) shows that one as far as it is coloured.
- **Bloom** is the light seen, less what the solid hides, spread by a Gaussian on the coarse grid: a picture of its
  own (`Gases::bloom`), as it lies over the solid too.
- Under the solid's edge the picture goes on as it is a cell and a half outside: the cells there hold no gas, and read
  as air they drew dark and bright lines round it.
- The gas on a ring's bent grid (`GasPlace::ring`) has its glow but no lamp.

Tests: `tests/gas_light.rs` (off at 0; no lines at the solid's edge; shadows; Reach; patches; the edge; the lit and
the dark side; what Scatter fills; the glow by speed and depth; the colours; the bloom; as bright on any grid),
`host::lights`.

## Swirl's push

Swirl (`sim_force`) pushes round a whirl, across the way the spin grows. In the middle of a whirl, and along
the middle of a stream's edge, the spin is as strong either side, so there is no such way: a push of full
length there turns about from one cell to the next. On coarse cells that tore the gas into teeth a cell
wide, about twice as many as without Swirl. So the push fades out toward there: its length is
|∇ω| / √(|∇ω|² + (½ ω)²), ω the spin and ∇ω how much it grows over a whirl's half (Swirl size). It still
never gives more energy than the carry took. Test: `swirl_never_tears_the_gas_into_teeth_on_coarse_cells`
(Vinyl's jets at Cell size 4: at most 1.4 times the teeth there are without Swirl; 2 before).

## Safety nets removed

The graphics card's passes used to zero a value that was not finite or past a limit (`sim_sane`)
and cap the flow's speed (`sim_speed`). Engine 0.20.0 fixed their three causes at the root and
removed both: swirl is energy-safe, fast gas is traced in hops of at most a cell, and the solver's
grids are full floats (the grid shaders read stays half floats, which every device filters; so is a
gas's colour since 0.79.0, rounded to the nearest by `sim_half`, as some cards cut off what doesn't fit).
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
