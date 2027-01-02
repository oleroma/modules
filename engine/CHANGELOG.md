# engine changelog

## 0.83.1

Needs an app change: swipely, oryx-win

What Oryx and Swipely found as they took 0.83.0's in place of their own (0.83.0 has no release of its own).

- A signed engine whose `kind` is neither `release` nor `test` is refused, on the phone too. It was taken as a release.
- `update::Engines`: an update that fails is told to the log given to `start` too ("engine update: …"), not only to the page.
- `EngineUpdate.start(context, pushedAt, log)`: `log` is told why an engine was switched off as it turns out, also when that is
  20 s after the start (a library that didn't load). `note()` stays. What an older app kept in its folder goes with the engine.
- The phone's frame record keeps a swipe whole, its rests in it: a pause of 250 ms ended the run, so a swipe with a rest could
  be missing. It has the slow frames of the liquid's drift too.
- `GelDot.work` is called for every frame: the engine itself counts only those that came at the full rate for the governor.
- What an app must change: as for 0.83.0. Swipely calls `work` every frame and gives `start` its log.

## 0.83.0

Needs an app change: swipely, oryx-win

Nine more things apps did themselves are the engine's (Olex 2027-01-02: "Yes" to the list). Everything is added beside what
was there; the bridge's API number is 29.

- **A window moved and resized** (`Liquid::placed(at, size)`, `Host::placed`): the app says where the shape is on the screen each
  frame, and the liquid feels what of it was a move, and not that its box was resized or jumped.
- **"Update engine"** (feature `update`: `engine::update::Engines`; Android `EngineUpdate`): the newest published engine downloaded,
  its signature, size and hash checked, kept, and run. On Windows it is taken while the app runs (`Link::load` reads a dll now
  too), and one that ends the app twice right after it was taken is left alone. On Android it runs from the next start, and the
  app goes back to its own after a crash, a hang, or five starts that didn't last 20 s. Restarting the app stays the app's.
- **The record of how the goo ran** (`record::Recorder`; `Liquid::take_record`, `GelDot.record`): every frame's work, the liquid's
  steps, the sound and the governor, always on, the same columns everywhere, as CSV for the app to write. Lines for a
  debug box: `Shot::{readout, governor, countdown, summary}`, `GelDot.{frameLine, governorLine, recordLine, recordSummary}`.
- **How settings are shown** (`host::rows`): a slider's stops and the number beside it (`Setting::slider`, `GelSlider`), and the settings
  that are one colour together as one row (`Values::colour`, `set_colour`, `GelColour`; `settings_json` names it under `colour`).
  Goo lab shows its own with them.
- **Ready-made sounds** (`play::presets`): the instruments' names, the starting points of a built sound, the goo's sounds an
  editor offers (`GelSound.presets`), and Oryx's click (`Sounds::of("oryx-win")`).
- **The phone's power mode and screen rate** (`Device.read`), battery saver and OnePlus' and Oppo's own modes counted in.
- **Speaker or headphones** (`GelSound.follow`): `output` is kept right as headphones come and go.
- The shadow's direction and length from the lamp were the engine's already: `GelFrame.lamp`'s `out[6]` and `out[7]`.
- **The liquid drawn whole on Windows without DXC**: Windows' older shader compiler (FXC) gave up on `liquidAt`, so since
  0.81.0 such a PC drew no liquid. The edge map's size is worked out now instead of asked for at every reading.
- **What Swipely found taking 0.82.0 in**: rings that spread under a still finger keep the goo dot awake (`GelDot.next` counts
  them). `goo(GLOW, add)` goes by the settings: an all-clear skin's glow is light only added, whatever `add` says.
  `vibration` is never longer than set. `restore` leaves out of `became` what does nothing in the app.
- What an app must change: nothing to stay as it is, but Swipely must be built with this engine's classes (API 29). Each app
  takes the calls above and drops its own code for them. Oryx turns the feature `update` on in its engine dependency.

## 0.82.0

Needs an app change: swipely, oryx-win

What Swipely worked out round the engine is the engine's now, for every app (Olex 2027-01-02: "Apps should have only app
specific code"). Numbers in brackets are Swipely's own list. Everything is added beside what was there; the bridge's API
number is 28, as an app built before it has none of the new calls.

- **The goo dot whole** (`GelDot`, `engine::dot`) [1 to 6]: a frame is `begin`, `show` the trail's dot, `end`, and `next`
  says when another is due. It steps its `GelFluid` on a thread of its own, slower while it is calm, and not at all once
  nothing moves; carries the body's motion to the liquid, the liquid's push back to the body, and both to `GelSound`;
  keeps the performance level's frame rate. Its surface's energy, flow, slip and spin can be read, so no app needs a
  `GelSlosh` of its own. At rest it is drawn at the level's idle rate (`next`, `idleFps`).
- `GelFluid.values` is enough: with the settings given, what an app writes into the look, the motion, the body's colour and
  the drift changes nothing. A test says so.
- **Goo shapes by name** (`GelMenu`) [7 to 12]: `melt`, `level`, `swell`, `still`, `rectangle`, `band`, `strip`, `background`,
  `dot`, `glowOnDot`. The dot is coloured by the settings, pulls its own drop toward the finger, and bends the glow
  behind an icon as it passes. A panel's strip swells as one shape, so passes needn't be split.
- **Icons on the goo** [13]: `GelMenu.onGoo(id, ...)`, by the picture's id. **The icon mask once** [14]: `GelMenu.outline` walls the
  liquid too. **Several menus** [15], each on a surface of its own, with the same pictures.
- **The dot's motion** (`GelTrail`) [16, 17]: `place` says where it is on the screen, out of a point outside the row too;
  `stepOver` and `placeOver` go over a grid, the body thrown the way it goes; `rest`.
- **A snap as a curve** [18]: `GelDot.snapCurve`.
- **Vibration, notes, late sounds** (`GelSound`) [19, 20, 21]: `vibration`, `note`, `noteName`, `scales`, `tunes`, `shiftCents`,
  `calm`. `setup` keeps the items' sounds; an event more than 40 ms late isn't heard.
- **Settings** [22, 23]: `GelChip.restore` brings saved ones up to date; `GelChip.settings("swipely")` marks those that do nothing
  there (`lab`).
- **An engine without the menu is refused by its number** [24]: `GelMenu`'s calls count in the API now.
- **What Oryx found taking 0.81.0 in**: `Pose::bend(outline)` bends a tab of any shape as its rim wobbles, with no crease in the
  middle of a long side (`rim_at` stays for round ones). `Shot::plan`'s `cells` and `detail` say so when Bigger cells when
  slow is at work. `Shot::error` says why a liquid doesn't run when its graphics failed in the built-in engine. The
  governor alone (`tools`' `Pace`) gives the rim's lobes by the level, as the liquid's plan does: 2 at Battery, 3 at Balanced,
  4 at Smooth; it always said 4.
- What an app must change: nothing to stay as it is, but Swipely must be built with this engine's classes (API 28). Swipely
  takes the calls above and drops its own code for them. Oryx bends its tab with `bend` in place of `rim_at`.

## 0.81.0

Needs an app change: oryx-win

What apps worked out round the engine themselves is the engine's now, for every app (Olex 2027-01-02: "Apps should have
only app specific code"). Everything is added beside what was there, so an app that changes nothing runs as before.

- **The liquid drawn with one call** (`link::goo`): an app puts `Look::splice_liquid` into its shader, binds `Goo`'s two
  groups and calls `liquidAt(p)`, p in px from its shape's top left. Its colours, skin glow, maps, text shallows and
  distances to the edge come with it. Before, an app worked out the distances and the text's cover on the processor,
  handed the look 17 numbers, and moved its uniforms to where the liquid was by name; a colour it kept a copy of didn't
  follow the sliders. For what an app draws of its own round the liquid: `edgeAt(p)`, `depthAt(p, soft)`, `shoalAt(p)`
  and `stirAt(p)`. The edge map is drawn on the graphics chip, only when the outline changes.
- **First picture**: a liquid takes its first step at once where it runs, so there are maps before the first is due.
- **How stirred it is** as a whole: `Seen::stir`, by the same rule as the look at each place.
- **Tab**: `Stride::to` may be any item, below 0 too, and the clock may start anywhere. `Pose::head_by` and `tail_by`
  say how far from the item it goes to. Rim wobble (`gel_rim`) can be drawn: `Pose::rim_at(angle)`, pushed by the
  liquid with `Trail::push_rim(&seen.rim)`.
- **A pour with no colour** (`Liquid::pour_new`, `Host::pour_new`): a new hue each time, as vivid as the liquid.
- **Slow PC**: `Liquid::frame(work, gap)` gives the liquid its frames' times, so Bigger cells when slow (`brake`)
  reaches it. `Shot::plan` is what a frame may spend; `Plan::draw_fps` is the rate to draw at now, 30 at most while the
  liquid only drifts. No `Pace` beside the liquid is needed.
- **Old saved settings** (`link::tools::restore`): saved names and values in, today's settings out, with what the old ones
  became and which names to forget. Carries over Gravity, Feature size and the music jets' old sliders.
- **A look that doesn't compile** in the app's shader: `link::refuse(generation, why)` goes back to the built-in engine.
- What an app must change: nothing to stay as it is. Oryx takes the calls above and drops its own code for them.

## 0.80.0

Needs an app change: Wall

What Wall still did itself for Vinyl's gas is the engine's (Olex 2027-01-02: "App only talks to engine for its effects ...
It only manages utility app specific stuff").

- Jets are as strong and as deep on the screen however big the solid is: their push and the band they come out in are
  mm, no longer radii. Round Vinyl's record on the phone's second page nothing changes.
- New call `gases.needs(key, source, place)` says, without stepping, whether the gas has to be stepped and drawn
  and whether it wants the music, with Freeze off too once the gas has faded. An app at rest stops drawing.
- The light follows the pause by itself: the rim light and the glow fall to Light while paused (`pause_glow`,
  new, 73 %) over the Freezing time and come back over the Thawing time, with Freeze off too, and nothing drifts in them
  meanwhile. This takes the place of 0.78.0's "times `glow_liquid`, `rim_light` and `gas_bloom` by what the app has now".
- New call `gases.rate(key, steps, frames)`: a gas keeps its level's steps a second as the liquid does.
- New settings Cover colour (`cover_colour`, 0) and Colour from deeper in (`cover_deeper`, 3 %): jets take the colours of
  the picture on the solid, which turns as `gases.turn(key, radians)` says. With an empty source the body is solid by itself.
- What an app must change: Wall gives no source (`""`), drops its own dimming on pause, its cuts to strength and gas on
  page one and its rule for which frames step, calls `turn`, `rate` and `needs`, and carries coverColour and
  colourPick over to the new settings.

## 0.79.0

Needs an app change: Wall

A gas's step does about half the reading for the same picture (Vinyl's gas took 11.7 ms of a frame's 16.7 on the
phone, and over 20 in its worst seconds).

- Passes that read the same cells are one: a step of Vinyl's gas is 33 passes, were 47. At the phone's 424 × 924 cells
  two steps read 145 million cells, were 272 million (47 % fewer), and move about 455 MB, were 771 MB (an estimate).
  On software graphics that is a third less time. Not measured on a phone yet.
- The gas's colour is kept in half floats. Over a second of Vinyl's gas in eleven scenes (sealed, squeezable, swiped,
  a ring, eddies, cling, thick, paused) a colour is at most 3 steps of 255 off 0.77.0's, and 8 in one cell of a lifted
  gas. The amount of gas and the steps a frame takes are the same.
- No workgroup memory is added: it made the phone slower before (PR 47).
- What an app must change: nothing for this. It holds 0.78.0, which Wall must change for.

## 0.78.0

Needs an app change: Wall

One light for a gas, drawn whole by the engine (Olex 2027-01-02, in Wall's project: "App only talks to engine for its
effects").

- **Rim light** (`rim_*`, 12 settings) is the one light source: a lamp behind the solid, even all round or in patches
  (Unevenness, Patch size, Patch drift). It takes the place of the light behind, its rim light and its beams (`back_*`,
  31 settings, gone). Edge width is the bright line round the record.
- **The gas's own glow** is the engine's too, with the Glow settings it shares with the liquid: Glow (`glow_liquid`), From
  depth and From speed, by Vinyl's own formula. At 0 it is off and costs nothing; so is the lamp, each by itself.
- **Gas colour**: the gas takes up to four colours and Colour variety (`gas_variety`), with its size and drift.
- **Bloom** (`gas_bloom`, `gas_bloom_size`): the real light spread, over the record too.
- Rim light, Edge width, Glow, Colour variety and Bloom can follow the music.
- Fixed: dark and bright lines round the solid's edge, dust that took the colour of a trace of gas, and frames that only
  lit the gas counted as steps in the work readout.
- Vinyl's looks start as Vinyl looks today, with the edge as the lamp's: Rim light 50, Edge width 0.6, Glow 0.7.
- What an app must change (Wall):
  - Give `gases.tint` all the cover's colours, as a list of one to four, linear: `gases.tint(key, &colours)`. They
    need no lifting to full brightness first.
  - Draw nothing of the gas itself. Put `gas::WGSL` in front of the shader and show, in linear light,
    `gas_light(light, …)` on black, the record over it, then add `gas_light(bloom, …)` over both, and turn the sum into
    screen colours once with `gas_screen`. `light` is all of the gas's light: added to the app's own corona it shows twice.
    A target that holds screen colours takes `gas_screen`'s as they are.
    Where the record is a layer of its own, the gas's layer shows light and bloom together, and over the record goes
    `gas_screen(gas_light(bloom, …), …)` blended as a screen, c + b (1 - c), so that it stays as faint as it is.
    The corona, its colour pass, its edge and the glare over the record go.
  - Its sliders become the engine's: lightStrength / 100 is `glow_liquid`, and `rim_light` is
    100 × (lightStrength / 100)², both with its music; speedGlow / 100 is `glow_speed`; ringWidth is `rim_edge`; vary is `gas_variety`; bloom is half
    as much in `gas_bloom`, at Bloom size 3. packGlow and quality have no successor.
  - Carry saved values with `gas::carried` once, then forget the `back_*` ones. Values that were never saved start from
    `gas::looks()`.
  - Until the engine does the pause itself: times `glow_liquid`, `rim_light` and `gas_bloom` by what the app has now.

## 0.77.0

Every beat blows a jet, from Wall's patch (Olex 2027-01-02: "I want to see jet firing on each beat", "We don't skip any
highs or lows or mids").

- A hit above the notes is one at 3.5 dB over what was there, if it grew so within 20 ms, as one below them is since
  0.73.1. It had to be 6 dB, and hi-hats over ringing cymbals or loud guitars often opened nothing. Hats put into four
  songs, as loud as what they lay over: 80 % heard, were 66 %; 4 dB louder 87 %, were 75 %. Noise starts no more jets.
- Strength and gas go with a note's pitch as its width does, without a jump where lows, mids and highs meet: each
  part's share holds at its middle, and what lies between is in between. Beyond the lowest middle and the highest it goes
  on, half as steeply, for the width too. So each pitch has a jet of its own, and always the same one.
- With Room in sight (`note_room`) the first jet of every sound opens in sight. Its others do only
  while that part has no more jets than it would have with all of the rim in sight. In four songs, up to 5 jets a sound
  and 28 % of the rim in sight, that part has 15 to 23 % more jets than the same part of a whole rim (0.76.1: as many,
  but about a third of the sounds showed none). With Lows, Mids or Highs jets at 1 every jet of that kind is in sight.
- What an app must change: nothing.

## 0.76.1

- A record partly off the screen no longer has all its jets on the part that shows (Olex 2027-01-02: "on first screen,
  all jets are bunching up in area of rim that left on screen and it makes them much more intense"). With Room in sight
  (`note_room`) every note's jet opened there. Now as many do as that part of the rim has when all of it is in sight, and
  the others open out of sight; of the lows, the mids and the highs that sound, at least one each shows.
- What an app must change: nothing from 0.76.0 on.

## 0.76.0

Needs an app change: Wall

- What loudness does to the jets has two groups of its own (Olex 2027-01-02: "just make proper fix stop patching one on
  top of another").
  - **Track volume**: how loud each note is in the track shapes its own jet, by any of three at once. Louder is
    stronger (`note_loud`, 100), Louder has more gas (`note_loud_gas`, new, 100) and Louder is wider
    (`note_loud_width`, 0), 0 to 200 %. Until now `note_loud` moved the gas as well.
  - **Device volume**: how far up the phone's or computer's volume is. Off, it moves nothing.
    With Device volume drives (`device_volume`, a switch, off) all the jets grow with it: Stronger (`device_power`,
    100), More gas (`device_gas`, 100) and Wider (`device_width`, 0), 0 to 300 % more at full volume. At volume 0
    an app on a phone hears silence, so no note blows a jet there.
- New call `gases.volume(key, 0..1)` tells a gas the device's volume. Goo lab has a slider for it.
- What an app must change: Wall lists the two groups, calls `volume` each frame or when it changes, goes on handing
  `hear` the sound with the device's volume taken out, and drops its own switch for it. `note_loud` no longer moves the
  gas: give `note_loud_gas` the same value to keep a look. With the defaults nothing looks different.

## 0.75.0

Needs an app change: Wall

- How loud a note or hit is can shape its jet (Olex 2027-01-01: "louder bass gets stronger and thicker for example").
  Two new settings in Jets from notes, both 0 to 200 %:
  - Louder is stronger (`note_loud`, default 100, as before): how much harder a loud sound's jet blows than a quiet
    one's, and with how much more gas. 0: all alike.
  - Louder is wider (`note_loud_width`, default 0, as before): how much wider it is. The loudest have the full Lows,
    Mids and Highs width, the others less. Being narrower for being quiet doesn't make a jet faster (Thinner is
    faster), and none gets narrower than one strand (1.5 degrees) for it.
  A sound counts as loud as it has been at its loudest, against the loudest of its kind (lows, mids, highs) lately.
- These tell one sound's jet from another's. What a setting follows (Strength follows Lows, and so on) moves all the
  jets together with the music instead, and both work at once.
- What an app must change: Wall lists the two sliders and sets Vinyl's own start for them. Without that nothing looks
  different from 0.74.0.

## 0.74.0

- A note's jet opens away from the jets that blow, and from those that closed up to 0.6 s ago (Olex 2027-01-01: "fire
  next jet in space where further from any active jets so that they don't pile up"). New setting in Jets from notes:
  Keep apart (`note_apart`, 0 to 100 %, default 60): 0 opens it anywhere, as before, 100 always where it is furthest
  from them all. In between chance picks among the places clear enough, so two jets aren't always opposite.
- A frozen gas takes one step a frame again while the record moves in it. Since 0.73.0 it took two in the fast part of
  a swipe between pages at 60 frames a second, and more on slower ones. It is carried whole by the record and doesn't
  tear.
- What an app must change: nothing from 0.73.0 on. To let the person set Keep apart, Wall lists the slider.

## 0.73.2

- Loud, dense music no longer drags the frame rate down further and further (Olex 2027-01-01: "and it lags"). An
  incompressible gas (Wave speed at its last stop) takes at most 3 steps a frame, where it took up to 8: a slow
  frame asked for more steps, which made the next one slower still. A frame that asks for more runs the gas slower
  for that moment, and no step crosses more than 20 cells, so hard jets don't tear.
- What it costs in the look, in the hardest jets the sliders give on a grid of 500 x 500 cells: nothing at 60 frames
  a second, and at 30 the gas runs 6 % slower over the song, with 18 % fewer steps. Not measured on a phone.
- What an app must change: nothing from 0.73.0 on.

## 0.73.1

- A kick over a bass that holds opens a jet of its own in a full song too (Olex 2027-01-01: "lows are not firing").
  It adds less to the bass than the 6 dB a strike took, so the listener missed nearly all of them. A sound below the
  notes (160 Hz) is struck from 3.5 dB now, when it grew by that within 20 ms. In a dense mix made for it all 22
  kicks are heard, where none was; a wobbling bass opens no more jets than before.
- What looks different with the settings as they were: more low jets in full songs, and anything that follows the
  notes. No setting, default or look changes.
- What an app must change: nothing from 0.73.0 on. Wall from before it needs 0.73.0's change first.

## 0.73.0

Needs an app change: Wall

- A note or hit in the music may blow several jets, a chance number of them in chance places (Olex 2027-01-01: "I
  don't really like that it shoots jets symmetrically in all directions, it should be randomized direction and
  number of jets"). New settings in Jets from notes:
  - Lows jets, Mids jets and Highs jets (`note_lows_jets`, `note_mids_jets`, `note_highs_jets`, 1 to 12, default 1):
    the most jets one sound blows. Each sound throws for a number from 1 to this, and each of its jets for its own
    place, lean, strength, gas, width and swing (the jets' own Random sliders; Random number stays the steady
    jets').
  - Room in sight (`note_room`, 0 to 50 mm, default 0): notes' jets start only where at least this much of the gas in
    front of them is inside the gas's rectangle. 0: anywhere on the edge, as before.
- Hard jets no longer tear an incompressible gas (Wave speed at its last stop) into black holes and specks (Olex
  2027-01-01: "a lot of tiny swirls that look like it's tearing"). It took one step a frame however fast it flowed;
  now a frame in which it would cross more than 20 cells is stepped in parts, up to 8, as any other gas's is. Cost,
  on a grid of 500 x 500 cells with Wall's Vinyl look and loud music: 13 % more steps at 60 frames a second, 60 %
  more at 30. The jets of the lab's test Jets from notes cost 30 % at 60. None for jets as hard as Vinyl's look has them. Not measured on a phone.
- With the new settings untouched the jets are as they were: one a sound, where it always was.
- What an app must change: nothing to keep its look. To use them, Wall shows the four sliders and sets them in its
  Vinyl (it asked for 3, 2, 4 and 6 mm).

## 0.72.1

Needs an app change: Wall

- A note's jet lasts exactly as long as its sound (Olex 2027-01-01: "jets life should be driven by length of sound,
  if it's punchy bass it produces one thick punch of gas, and if it some long mid, it's lives while that mid is
  playing"). The listener (`host::music`) lost sounds and ran others together:
  - Kicks that still rang as the next one hit were one endless jet in one place. Each hit is a jet of its own now.
  - A held note under drums broke into several short jets, as each hit hid it or was taken for it. It goes on
    behind the hit now, for up to 0.4 s, and a kick over a held bass is a jet beside the bass's.
  - A note over a ringing kick or bass was often taken for one of its harmonics, and had no jet at all.
  - A note beside a louder one, a whole tone away, ran into it.
  - A sound that trembles about the quietest heard keeps its jet through holes of up to 60 ms.
- Settings, their defaults and the looks: all as they were.
- What looks different with the settings as they were: only the notes' jets (Jets from notes): held notes' blow
  longer and in one place, and there are fewer short ones.
- What an app must change: nothing from 0.72.0 on. Wall from before it needs 0.72.0's change.

## 0.72.0

Needs an app change: Wall

- One set of sliders for every jet (Olex 2027-01-01: "unify jet controls ... purge overlaps and inconsistencies").
  The music's jets lose their own Strength, Gas and Thinner is faster, and take the jets' sliders, randomness
  included. The group Jets from notes says only what notes add: how hard the lows', mids' and highs' jets blow and
  how wide they are, both % of the jets' own, and how long one dies away after its note.
- Each setting stands right by what belongs to it: its randomness, then its music. The groups Jet randomness,
  Music jets and Music's lows, mids and highs are gone; the light behind is in three, Light behind, Rim light and
  Light beams.
- One music control everywhere: what a setting follows (None, Loudness, Lows, Mids, Highs) and by how much, as
  Vinyl has had it, now the engine's (`host::follow`), for 25 settings of the gas, the jets and the light.
- New: Random number, how far the number of jets wanders. Thinner is faster is for every jet, from Width on. Strength
  goes to 400.
- Settings: gone are `music_power`, `music_gas`, `music_thin_faster`, `music_fall`, `music_lows`, `music_mids`,
  `music_highs`, their `_width`s, `music_lows_to`, `music_highs_from`, `music_quietest`. New are
  `jet_random_count`, `jet_thin_faster`, `note_lows`, `note_mids`, `note_highs`, their `_width`s, `note_fall`,
  `lows_to`, `highs_from`, `quietest`, and `<name>_follows` and `<name>_by` for each that may follow the music. All
  other names stay.
- What looks different with the settings as they were: nothing without music. Vinyl's looks (`gas::looks`) but Music now
  blow harder and thicker on the lows and swirl with the mids, as Wall has them. Notes' jets beside
  other jets share those's Gas and randomness.
- What an app must change: Wall. It lists the settings as `gas::all` gives them, each with `settings::parts` (or `of`
  and `part` in the JSON: random, follows, by) to draw it by the one it belongs to. It hands over
  each setting as set, no longer moved by its own bands (`driven`), and its saved band and amount become
  `<name>_follows` (None 0, Low 2, Mid 3, High 4) and `<name>_by`. It calls `hear` while `gas::hears` says so or
  it wants the beats, and takes `beats(key)` for its own sliders (brightness, bloom), so one listener with one
  set of bands drives everything. Saved `music_*` values go through `gas::carried` once. Oryx and Swipely
  nothing.

## 0.71.1

- After a pause of about two seconds, with Freeze on pause on, a gas's jets never blew again and the gas was gone
  (Olex 2027-01-01, in Wall: "Gas just disappeared"). Once the frozen gas was at rest, the jets' travel round the
  rim was divided by the gas's speed, 0, and was not a number ever after. At rest the jets now stand still, and
  blow again as the gas thaws.
- What looks different with the settings as they were: nothing else.
- What an app must change: nothing.

## 0.71.0

Needs an app change: Wall

- A gas that freezes while its solid is paused (Olex 2026-12-31: "instead of just pausing, the viscosity of the gas
  should suddenly rise, and it should freeze"). The jets stop at once, and the gas thickens over a second and a half until its swirls hang where
  they are. Moving the solid, as a swipe between pages does, stirs it as thick cold honey: the gas parts before
  it, flows round it and closes behind it. Going on thaws it
  (`engine/spec/blocks/FLUID.md`, "The freeze"). Frozen and left alone it takes no steps, so it costs nothing.
- New settings, the group Pause: Freeze on pause (`freeze`, 0 by default), Freezing time, Thawing time, Frozen
  viscosity (from hot honey, where much of the gas swings along, to very cold, where little does). Vinyl's looks (`gas::looks`) have it on.
- What looks different with the settings as they were: nothing.
- What an app must change: Wall, to have it, tells the gas `pause(key, paused)`, goes on stepping it while paused,
  and lists the new settings (`gas::all`). Oryx and Swipely nothing.

## 0.70.0

Needs an app change: Wall

- A light behind the solid in a gas (Olex 2026-12-31: "a light source behind our vinyl that will shoot light of
  different intensity in random patterns from behind our vinyl. And it will naturally light up our gas"). Beams
  leave the edge, come and go and differ by chance. Gas they meet lights up and throws a shadow; thick clouds
  pass light on inside themselves and glow from within, the deeper the more in their own colour. Fine dust in
  the air shows the beams where there is no gas (`engine/spec/blocks/FLUID.md`, "The light behind").
- The light can also shine all the way round the edge, with a falloff close to the edge or far from it, a ring or
  one whose outer edge bulges, dents and wavers, and in zones of stronger and weaker light that drift (Olex
  2026-12-31: "zones of stronger and weaker light around that reaches unevenly").
- New settings, the group Light behind: Brightness (`back_light`, 0 by default: off), Hue, Vividness, Even rim
  light, Falloff, Uneven rim light, Bump size, Bump detail, Bump speed, Uneven brightness, Bright zones, Zone
  drift, Reach through gas, Glow inside, Gas depth, Dust in the air, Beams at once, Beam width, Beam life, Beam
  travel, the beams' randomness and dice.
- What looks different with the settings as they were: nothing, and nothing is worked out.
- What an app must change: Wall, to have it, adds the picture `light(key)` (linear rgb, read as the gas's own
  grid is) to the gas's light, tells the gas its colour with `tint(key, rgb)` (linear), and lists the new
  settings (`gas::all`). Oryx and Swipely nothing.

## 0.69.0

Needs an app change: Wall

- Jets that play the music (Olex 2026-12-31: "jet creation is binded to music. Lows control thick jets, they
  persist as long a low and they as strong as any low at any moment ... the thinner the stream the faster
  it goes with same pressure"). The engine listens to the app's sound itself (`host::music`): each note and
  each hit opens a jet somewhere on the rim, which blows as hard as that sound is loud at that moment and
  closes when it ends. A bass's jet is wide and slow, a voice's or a chord's thinner, a hat's a thin fast
  needle.
- New settings, after the other jets': the group Music jets (Strength `music_power`, 0 by default: none; Gas,
  Thinner is faster, Die away), the group Music's lows, mids and highs (a strength and a width for each), and
  the group Listening (Lows up to, Highs from, Quietest heard). Lean, Sway, Random lean, Travel, Strands,
  Gas between the jets and Dice are the music's jets' too. Both kinds of jets can blow at once.
- A new look for Vinyl, "Music" (`gas::looks`).
- What looks different with the settings as they were: nothing, and nothing is listened to.
- What an app must change: Wall, to have them, hands its gas the music's samples as they come,
  `hear(key, rate, samples)` (one channel, -1 to 1), and lists the new settings (`gas::all`). An engine file
  from before 0.69.0 passes the samples over. Oryx and Swipely nothing.

## 0.68.2

- A gas's curls keep smooth edges on coarse cells (Olex 2026-12-31: "I was curious about gas in a first place
  relative to tearing, since it's most noticable on big canvas like vinyl has"). Swirl's push, which keeps
  whirls spinning, turned about at full strength from one cell to the next in the middle of a whirl and of a
  stream's edge, and tore the gas into teeth a cell wide. It fades out toward there now
  (`engine/spec/blocks/FLUID.md`, "Swirl's push"). Liquids don't use that push and look the same.
- What looks different with the settings as they were: a gas with Swirl on curls in rounder, less ragged
  shapes, the more the bigger the Cell size.
- What an app must change: nothing.

## 0.68.1

- The edges of swirls stay smooth on coarse grids (Olex 2026-12-31: "there's still some tearing occasionally on
  edges of swirls"). Three things broke them, all at Cell size 1.5 and up the most:
  - The shade of a steep slope was cut off at full black, a hard line round the shadow beside a swirl. It fades
    out now (`shadeLeft`, `engine/spec/look/SPEC.md`).
  - A glowing ink's faint edge ended at the first of the flow map's 255 steps, a whole cell at a time. The map
    holds the square root of the glow now, so its first step is far too faint to see.
  - A finger that moved further in a step than its pour is wide left a row of dots of ink, and a dent at each. Ink
    and push go all along its way now, as much in all (`engine/spec/blocks/FLUID.md`, "A pour").
- What looks different with the settings as they were: the darkest shadows are a little softer, and a very fast
  finger draws a line. A slow one draws as before.
- What an app must change: nothing.

## 0.68.0

- The edge of a round shape stays smooth on coarse grids (Olex 2026-12-31: "it's still tearing ... I would
  say 1.5 cell size is edge where tearing start be quite visible"). When a shape was thrown, the light on its
  edge broke into teeth a cell wide: the surface's slope and depth beside the edge were read off single
  cells, which jump at each step of the grid's stair. They are fitted to the cells round now
  (`engine/spec/blocks/FLUID.md`, "The surface beside a wall").
- Fixed: 0.67.0 broke ink into stripes and blobs on fine cells (Cell size 0.8). Don't use 0.67.0.
- New setting for gases, Flow speed (`flow_speed`, 5 to 100 %, 100 by default, group Gas): the gas in slow
  motion, the same strands and curls that much slower, and no thicker (Olex 2026-12-31: "make gas slower
  without increasing viscosity"). The record still moves and turns at its own speed.
- What looks different with the settings as they were: the edges of a thrown or stirred shape are smooth.
- What an app must change: nothing. An app that lists a gas's settings (`host::gas::all`) shows Flow speed.

## 0.67.0

- The engine draws the same picture with about half the work (Olex 2026-12-31: "120 percent faster while
  having all simulations smooth, beautiful and pixel perfect while costing little to no battery"). On
  software graphics, old and new in turns, a finger stirring and pouring: Goo lab's liquid 1.9 to 2.1
  times as fast (48 passes a step, now 32), an Oryx panel 1.9 to 2.05 (54, now 38), Swipely's dot 1.7 to
  1.9 (34, now 24), Vinyl's gas 1.5 (47, now 41). Not measured on a phone or a real graphics card.
- The ink is carried in fewer, longer substeps: whole cells pass a side at once, and only what a flow
  empties a cell by counts, not what runs straight through it (`engine/spec/blocks/FLUID.md`). A pour dyes the water all along the way it came, so a fast stream takes as much as before.
- The flow takes a third fewer passes: the pressure stops at the first grid that one pass settles, its
  first sweep scales the last step's pressure, the flow, the mass and what shaders read land in one pass,
  a gas and its colour are carried, blurred and shown together, and Swirl's passes run only when Swirl is on.
- What looks different with the settings as they were: nothing to the eye. The flow is the same; the ink
  differs by 1 to 2 in 255 on average while stirred hard, most at the edge of a fast stream.
- What an app must change: nothing. No new settings, none changed.

## 0.66.0

Needs an app change: swipely

- A realistic thin film on the goo's skin (Olex 2026-12-30: "realistic but fast"): the colours of a soap
  bubble or oil on water, from real light interference. The film's thickness is its colour: thin
  where the liquid is shallow or stirred, and Carried by the liquid says how much of that pattern stays
  when the liquid stops. New settings, in the new group Thin film: Film light (`iri_light`, 0 by default: no film),
  Thickness in nm, Refractive index, Follow depth, Stretching, Carried by the liquid, Evens out and Drainage
  (`iri_thickness`, `iri_index`, `iri_depth`, `iri_stretch`, `iri_carried`, `iri_evens`, `iri_drain`).
- The colours are a formula in the look, not a table: nothing new to load or bind, and nothing is worked
  out while Film light is 0 (`engine/spec/look/SPEC.md`, "The thin film").
- What looks different with the settings as they were: nothing.
- What an app must change: Wall and Oryx nothing. Swipely's own shader draws the film when Swipely asks
  `GelFluid.look` for `iri` and `iriV` beside its other names and sets those uniforms (the look
  declares them); until then it draws none. With a film on, the height map's alpha is the film's
  thickness (whole with none, as before), so that map must not be premultiplied.

## 0.65.0

- A gas's jets come truly at random where their randomness says so (Olex 2026-12-28: "they don't produce
  random bursts in different places around rim organically, it looks somewhat stable"). A jet's start
  strayed half a life from its turn at most, so nearly as many always blew, all about as strong. Now, at
  Random start 100, they start at any moment, now several at once and now few; and with Random strength
  and Random gas most jets are small and a few are big (up to 4 times the mean). How many blow and how
  hard stays the same on average.
- What looks different with the settings as they were: gases with Random start, Random strength or
  Random gas above 0 (Vinyl's "Random bursts"). The looks with those at 0 are the same to the bit.
- What an app must change: nothing. No new settings.

## 0.64.0

- A gas's strands stay smooth when it takes few steps a second (Olex 2026-12-28: "why swirl strands
  become jagged when it's low"). What the sources push now goes in half before the gas is carried and
  half after, with half the last step's pressure before (`Effects::halved`). Pushed all before, the
  gas ran together at a jet's foot and left in knots, one a step: 58 % too thick at 30 steps a second
  where it is now 9 % (test `a_strong_jet_is_as_thick_in_few_long_steps_as_in_many`). A step takes as
  many passes as before.
- What looks different with the settings as they were: every gas with jets or a push, at any rate of
  steps. Jets are a little wider and less glaring at the foot, as they already came out in very short
  steps. Liquids: nothing.
- What an app must change: nothing.

## 0.63.0

Needs an app change: swipely

- The engine draws an app's whole menu (`engine::menu`, on Android `GelMenu`; Olex 2026-12-28: Swipely's
  panels all drawn in Rust): the goo of panels and fans with the liquid in its dot, backplates and their
  shadows, icon backgrounds, icons, letters, labels, inner glows, and dimmed levels, on one surface of
  the app's. The app says what shows as a list, back to front, each frame (`engine/API.md`, "The menu").
- It looks as Swipely's own drawing: 37 menus checked against Swipely's unchanged shaders
  (`engine/spec/menu`).
- The menu draws on a thread of its own, so the app's main thread never waits for the screen or the
  graphics chip.
- What looks different with the settings as they were: nothing.
- What an app must change: nothing; an installed app takes this engine as it is. Swipely, to have its
  menu drawn: a `GelMenu` beside its `GelFluid`, on one see-through surface, in place of its shaders
  and canvas. `GelMenu.of` is null on an older engine file.

## 0.62.0

- Jets are the engine's (Olex 2026-12-27: "each effect should be controlled separately", 2026-12-28:
  "goolab is where we test real engine, not webpage"): the solid in a gas (Wall's record,
  `GasPlace::body`) blows them from its rim, whatever the app's own source pours. Each jet is one of its
  own, and each thing about it has one setting and a randomness of its own. 24 new settings, in the
  groups Jets, Jet life, Jet place and order, Jet direction and Jet randomness (`jet_count` to
  `jet_dice`; `engine/spec/blocks/FLUID.md`, "Jets"). They came from Goo lab's page, which had them
  for itself in 0.61.1.
- Jets at once (`jet_count`) is 0 by default: no jets. A liquid has none, so its pages don't show them.
- Vinyl's looks (`gas::looks`, `host/looks/vinyl.json`): Random bursts, the default, Big even curls,
  Long strands and Running wave.
- `gas::all` and `gas::acts`: a gas's settings, and which of them do anything now.
- `gpu::APP_UNIFORMS_MAX` is 512 bytes again (8,704 in 0.61.1, for the page's jets).
- What looks different with the settings as they were: nothing.
- What an app must change: Swipely and Oryx win nothing. Wall's Vinyl, to have them: hand the gas every
  `jet_` setting by name (Strength, Gas and Gas between the jets times how far the record plays, 0 to 1),
  take the noise jets out of its own source and drop their sliders, and start from the looks.

## 0.61.1

- The graphics card's fluid runs in a browser too: Goo lab, the engine live in a web page
  (`engine/playground`), takes the place of the old playground and the desktop lab.
- A fluid's own uniforms may be up to 8,704 bytes (`gpu::APP_UNIFORMS_MAX`, 512 before): room for what
  leaves a body's rim, worked out by the app.
- What looks different with the settings as they were: nothing.
- What an app must change: nothing.

## 0.61.0

- A switch for squeezing (Olex 2026-12-27: "add switch for compressablity so i can be sure its not what
  ruins effect"): Liquid › Compressible (`compressible`, on by default). Off, a liquid or a gas never
  piles up, whatever its Wave speed says, and Wave speed keeps its value for when it is on again. It is
  the same as Wave speed at its last stop.
- What looks different with the settings as they were: nothing.
- What an app must change: nothing where the app's page is made from the engine's list. Wall's Vinyl
  names the engine settings it shows, so it adds `compressible: engine(1)` beside its `wave`, and hands
  it to the gas by name as the others.

## 0.60.0

- The goo's shell can be a thin film (Olex's Swipely, 2026-12-27): where the liquid is dry you see only
  the film in its own colour, or straight through it. New settings, in Skin: Film opacity
  (`film_opacity`, 0 to 100 %, 0 by default: no film), Film hue, Film vividness and Film brightness
  (`film_hue`, `film_saturation`, `film_brightness`). It lies under the liquid over the whole shape;
  no light changes its colour, and reflections and glow lie over it.
- Dry is dry. The liquid's depth reaches 0 (the look stopped at 0.04 of the even depth and the map a
  hair above none), and there it covers nothing, glows not at all and has no
  slope to light, whatever its dye. Only Flow clearness keeps the least tint it always left calm water
  (0.04 of the even thickness at 100 %, in proportion below, none at 0), so Oryx's look stays as it was;
  over Shallows at Depth 0 that goes too.
- Liquid brightness (`liquid_brightness`, Base liquid › Brightness, 1 by default): dark colours, down to
  black. The buckets have it too.
- What looks different with the settings as they were:
  - the thinnest spots, below 0.04 of the even depth, are clear instead of faintly coloured (not with Flow clearness at 100 %, Oryx's look);
  - liquid poured over a shallow text or icon keeps its colour, only thinner: the base liquid's
    colour no longer mixes back in there;
  - a wave beside a text or icon at Shallows › Depth 0 no longer spills colour over it, and over any
    shallows it heaps less.
- Clear where thin stays: it also clears liquid at its even depth, which Oryx's look is built on.
- `@host optional` uniforms in goo.look may be a float4.
- What an app must change: Wall and Oryx nothing. Swipely's own shader takes the film when Swipely asks
  `GelFluid.look` for `film` beside its other names and sets that uniform (the look declares it);
  until then it draws none. The other changes come with the engine.

## 0.59.0

- The engine can be started afresh while the app runs (Olex 2026-12-27: "we should be able to restart
  engine from within app"): the liquid and the gas from calm on graphics passes made anew, the sound
  silent on a stream opened anew, the governor with nothing learnt. Settings, text, icons and surfaces
  stay, and so does the engine in use (`engine/API.md`, "Starting it afresh").
  - Rust apps: `engine::link::restart()`. It is the app's own side of the link, so it works with any
    engine file, older ones too. `link::current()`'s generation goes up as on a swap.
  - Android: `oleroma.engine.Engine.restart()`. Each object starts afresh on its next call, on the
    thread that calls it. `Engine.API` stays 27: an app built before it came still takes this
    engine (`optional_table`), and with an engine file older than this it returns false.
  - `Host::restart`, `Governor::restart`, `Feedback::restart`, `play::Player::restart`.
- What an app must change: nothing has to. For the button, beside "Update engine": Wall and Oryx call
  `engine::link::restart()`; Swipely calls `Engine.restart()`, then `fluid.chip()` on the liquid's
  thread. Each needs this engine built in once.

## 0.58.1

- Wave speed no longer breaks Wall's gas (Olex 2026-12-27: "It completely breaks everything when I
  change it"). From about 400 mm/s to just under the slider's end the air ran away from the screen's
  right and bottom edges, a tenth more each step, until everything was white. What the pressure solve
  left unsettled in a step was packed air, and it left too much: its coarser grids' answer was read
  from slightly the wrong place along those edges, and its coarsest grid wasn't settled. Both are now
  exact, in as many passes as before.
- Gas poured from a source brings its own air, at rest pressure: at a soft Wave speed (below about
  20 mm/s) the jets blew the air off the record's rim and the gas tore loose in a jagged ring; now it
  streams from the rim, and fast jets drive bright fronts. A sealed gas (the slider's end, Vinyl's
  default) looks as it did.
- A gas's frame is stepped in parts where its flow or its jets cross many cells, as a liquid's is
  (`Fluid::frame_with`): at 30 frames a second strong jets tore it into shreds at any Wave speed below
  the slider's end.
- Liquids look and move as they did.
- Wave speed's slider runs from 2 to 500 mm/s, and its last stop is incompressible (Olex 2026-12-27:
  "lets just use same slider like in demo"). It ran from 0.1 to 5000: from about 120 up every speed
  looks nearly the same. A value saved above 500 is incompressible too, so Vinyl's 5000 still is.
- A setting can name its slider's last stop: `last` in the settings list (`settings::last_stop`).
  Wave speed's is "Incompressible".
- What an app must change: nothing. To show the name, write `last` in place of the number when the
  setting stands at its most.

## 0.58.0

- The engine counts how much it works, so an app can show what its effects ask of the battery (Olex
  2026-12-27: "see how intense it working, how much it draws"). `engine::work`: steps taken and steps
  a resting liquid didn't need, cells stepped, the graphics chip's time (one step in eight is timed,
  the rest reckoned from those), the processor's time handing steps over and mixing sound, and how
  long the sound output was open. Totals since the engine loaded; an app compares two readings.
  Rust apps call `link::tools::work()`, Android apps `oleroma.engine.Work.now()`.
- The thread that watches the tune file sleeps while the engine is idle. Until now it woke the
  processor twice a second for as long as the app ran. A tune file changed meanwhile is taken as
  the engine next works.
- The engine opens its graphics device with timestamps on, where the chip has them.
- `Engine.API` stays 27: an app built before `Work` came still takes this engine (`optional_table`
  in `engine/android/src/lib.rs`).
- What an app must change: nothing has to. Swipely and Wall get a battery page from these counts,
  and Swipely's own look for tuned values once a second can go: a look each frame is enough.

## 0.57.0

- Wall can take a new engine without an app build (Olex 2026-12-25: "Wall should also support engine
  swap"), by the same signed download as Swipely's (`engine/PHONE-UPDATES.md`):
  - The phone's library also exports the engine's table (`engine_api`), and `engine.txt` says its
    version (`link`). `engine::link::Link::load` takes a library in on Android and Linux.
  - `engine::link::gas::Gas` (feature `share-vulkan`) is called as `host::gas::Gases` is. The built-in
    engine's gases run as before; an engine file's run on the app's own Vulkan device
    (`gpu::same_device`), and the app reads their grids where they are, uncopied.
  - `link::tools::settings_json` and `budget`: the settings list and what a level spends, in the engine
    in use.
- What an app must change: Wall draws its gas with `link::gas::Gas` and gets its "Update engine".
  Swipely and Oryx: nothing.

## 0.56.0

- A finger beside the goo pushes nothing (Olex 2026-12-25: in Swipely the "finger never is on top of
  the goo"). Until now it pushed the liquid at the edge nearest to it at 0.4 of its strength, and
  dragged the surface pattern with its whole speed. On the goo it pushes as before (`Shape::holds`).
- What an app must change: Swipely hides Finger width and Finger grip, which do nothing for a dot no
  finger is on, and needn't hand the liquid a finger. Oryx and Wall: nothing.

## 0.55.0

- The phone can take a new engine by itself, with no PC and no app build (Olex 2026-12-24): CI signs the
  library and publishes it at a fixed address (`phone-engine.yml`, `engine/phone.sh`), for every
  release and for any branch it's started on. `engine/PHONE-UPDATES.md` has the address, the format
  and what an app checks.
- `Engine.useEngine(lib, label)` runs a library the app downloaded and checked, and `Engine.source()`
  says its label. An engine file is made read-only before it's loaded.
- `Engine.API` is 27. Its fingerprint now also covers what the goo's look needs from the app (the
  `@host` lines), so a downloaded engine never meets a shader that can't feed its look.
- What an app must change: Swipely gets its "Update engine" (`engine/PHONE-UPDATES.md`). Oryx and
  Wall: nothing.

## 0.54.1

- The liquid on the graphics chip starts three to four times faster on Windows: its fifty or so passes
  compile side by side, on every core (`gpu::side_by_side`), not one after another. On the PC's Radeon
  780M a start of Oryx's goo, and each swap of engine.dll, took 7.4 s of compiling, and now 2.1 s.
- On a device of its own ([`gpu::handoff`]) the engine opens only the graphics card the app draws on:
  asking `wgpu` for its list made a device on every card, which wakes a laptop's second one. It needs
  Rune's copy of wgpu-hal, which engine.dll is now built with, as Oryx is.
- Its Windows tests in CI run on Microsoft's current software card: the one in Windows gave the solver
  numbers that are none now and then, and crashed.

## 0.54.0

- One setting for one effect (Olex 2026-12-24, on Feature size: "those settings must be separate").
  **Feature size (`feature_cells`) is gone.** It set how far the finger and the pour reach and, in a
  shape, the sparkles' and shine's scale, but not the swirls a snap throws up, which were always 0.2
  to 0.4 of the dot. Each is its own setting now, in cells of the grid as Feature size was, one for
  every level:
  - **Finger width** (`finger_width`, group Moving, 3 to 40, 7.7 as made): how wide a push at one
    spot is (a finger's, a typed character's, the stream's). Not how hard: that is Finger grip's.
  - **Pour width** (`pour_width`, Pouring, 3 to 40, 7.7).
  - **Snap swirl size** (`snap_swirl`, Moving, 3 to 40, 3.85: 7 px of 1.82 px cells, as in a dot of
    14 px radius until now): the random swirls of a snap, a tab switch, a burst and Swirls when moved.
    Small ones are many, big ones few, so they stir as much of the liquid.
  - The sparkles' scale is their Size alone, and the shine's is fixed (as at 14 px). They no longer
    follow a level's Cell size: at Balanced they are as they were, at the other levels as before 0.53.
- What an app must change:
  - Every app: a saved `feature_cells` (or `feature`, px) goes through
    `settings::FeatureSize::saved(..)` and `carry(..)` once: Finger width and Pour width take its
    cells as they are; in a shape (not Swipely's dot) Sparkles › Size is also multiplied by its px / 14.
  - Swipely: the three rows come from the engine's list by group, their px in `GelChip.notes`. A dot
    whose radius isn't 14 dp keeps its swirls as they were at `snap_swirl` = radius / 2 / Cell size.
  - Oryx: `Host::ripple_asked` and `settings::feature_cells_of` are gone; `Host::ripple` is 14 px (at
    most half the shape), whatever the settings. A governor's liquid cells are
    `perf::Budget::dot_cells(perf::DOT_R)`, the level's own.
  - Wall: a gas's Turbulence mixes as a 14 px wide jet does, not as Feature size's cells made it, and so
    no longer changes with Cell size: Vinyl's `feature_cells` goes and its Turbulence becomes 0.6
    (8.4 px / 14; a saved one times 0.6). `gas::effects_of` and `Gases::effects` take no cell size, and
    `gpu::Step::cell_across` is gone.
- An app that steps its liquid itself calls `Host::widths` after `Host::settled` (`FluidInput`'s
  `feature` is `finger_width`, `pour_width` and `swirl_width`).

## 0.53.0

- One setting never silently changes another's value (Olex 2026-12-24: the "engine should not change one
  parameter silently depending on other"). The grid held 3.1 to 40 cells a Feature size, so a small
  Feature size forced finer cells than Detail asked for, and a big one coarser. Now Cell size alone
  sets the grid, exactly, and Feature size is counted in its cells.
  - Detail is called what it is: **Cell size**, px, each level's own. Its names (`detail`,
    `light_detail`…), values and ranges are as they were.
  - **Feature size** is in cells: `feature_cells`, 3 to 40 in steps of 0.1, 7.7 as made (14 px of
    Balanced's 1.82 px cells, as before). One for every level, so its size on the screen follows the
    level's Cell size. It moved to the Performance group, under Power; the Grid group is gone.
  - For a gas (Wall's) it is so many of the gas's own cells. `gas::effects_of` and `Gases::effects`
    take a cell's size.
  - Swipely's dot: its grid no longer changes with Feature size (it had as many cells across as
    Feature size held of Detail's), and Feature size now sets how far the finger and the pour reach in
    it, which it didn't. As made, both are as they were.
  - A shape's outline is sampled as finely as its grid needs, not always 20 times a ripple: a small
    Feature size in a big shape made millions of samples.
- The other hidden links between settings are gone or said (Olex 2026-12-24, on the list of them: "Yes,
  all of them"):
  - The cost limit is a setting of each level, `light_most_cells`… (250,000 cells, Ultra a million, as
    the constants were). `CHIP_MOST_CELLS`, `CHIP_MOST_CELLS_ULTRA` and `Level::chip_most_cells` are gone.
  - The governor's brake has a switch: `brake`, "Bigger cells when slow" (on, as it was);
    `Governor::may_brake`.
  - Pushes go by a length of their own (`pushes::UNIT`, 14 px), not by Feature size: a tab switch, a
    snap, typing, the stream, how far the liquid sloshes, and the surface's waves and Surface size.
  - Glow from speed and from stirring too: the chip's flow map holds `pushes::UNIT`s a second, not
    ripples, so the same flow glows alike at any Feature size (`FluidInput::push_unit`; a dot an app
    steps itself: its radii, as it was). The processor's liquid still reads ripples there.
  - Swirl size has no hidden "one cell" at 0: at least and by default 0.29 mm (one cell at 1.82 px).
    It stays in mm, not cells: whirls counted in cells got finer with a finer grid (Wall build 80).
  - Swipely's dot: its cells are as big as Cell size says whatever the dot's size (they were counted
    for a dot of 14 dp), from 8 to 124 across (16 to 80); made anew once it is a tenth bigger or
    smaller. `FluidCore::MAX_N` is 124, `GelFluid.MAX_W` 126, bridge API 26.
  - How many sparkles at 0 is none on the graphics chip (it was 20).
  - `Host::note(setting, shape)`: what a setting comes to now, to show beside it (the cells in use when
    they are bigger than Cell size, Feature size in px, the sparkles the level carries). Through
    `engine::link`: `Values::notes`; for Swipely's dot, `GelChip.notes`.
  - Said in their descriptions, as they stay: Feature size is at most half the shape, Backscatter's
    swirls are as wide as the layer is deep, Tightness adds to Surface tension.
- What each app must change (a saved Feature size is in px under the old name `feature`; unread, it
  goes back to 7.7 cells):
  - All: a saved `feature` becomes `feature_cells`, once: px over the Cell size of the level the app
    runs at (`settings::feature_cells_of`), so it stays as big. `S::FEATURE` is `S::FEATURE_CELLS`.
  - All: `Host::note` beside the settings it speaks of.
  - Swipely: no "Grid" card in Animation › Liquid. `LiquidGrid.MAX_N` is 124 (its maps' bitmaps and
    the picture's columns). `GelChip.budget` given 9 numbers says whether the governor may brake: hand
    it to `GelGovernor.mayBrake`, or the switch does nothing there.
  - Oryx: its own reckoning of the grid (`src/liquid.rs`) takes `Host::ripple_asked` for the px
    Feature size was. Oryx (Rune) takes the settings by name through `engine::link`: only the group
    its settings open on.
  - Wall: Vinyl's `feature` (8.4 px) is `feature_cells` 3.6, at its 2.35 px cells.

## 0.52.0

- The whole engine an app uses can be swapped while it runs (Olex 2026-12-24: "we don't want to
  rebuild whole app when we adjust engine"): `engine::link` now gives an app the settings list, the
  liquid, the look's shader, the tab's trail, the frame-rate governor and the sound, each from the
  engine file in use (`engine.dll`), told again what it was told when another is installed.
  - `link::liquid::Liquid`, `link::tools` (`Values`, `Setting`, `look`), `link::motion` (`Trail`,
    `Pace`), `link::sound` (`Sounds`, `Mixer`), `link::maps` (`Maps`, `Bound`).
  - Feature `share`: the liquid runs on a graphics device of the engine's own and an app reads its
    maps on the card (Direct3D 12), or as bytes elsewhere (`gpu::handoff`).
  - `look::MAPS_WGSL`: the maps and how the look reads them, as the app's shader's second group.
- `pack::API` is 2: an engine file and an app must both be from 0.52.0 on.
- A chip readied ahead of its first shape (`Chip::warm`) starts over for the real one: its sparkles
  were left bunched up in the middle.
- The engine's own device compiles its shaders with the `dxcompiler.dll` beside the app, else with
  Windows' own, never with one it finds on the PATH.
- What each app must change:
  - Swipely, Wall: nothing. (`Host::slosh` gives the surface liquid itself, no longer the link's.)
  - Oryx: moves onto `link` whole (breaking: `link::{Fluid, LinkedPushes, LinkedSlosh, profile,
    look_hlsl}` are gone). An app's defaults alone are `host::profile::values`.

## 0.51.0

- No faint cross in square goo (Olex 2026-12-24, Swipely's small goo: "in corners light is a bit
  darker than on straight edges and it creates cross"). The dome the look lights stood as high as
  the nearest edge is far, which folds along a square's diagonals. Now it is a real membrane's, held
  at the shape's outline and pushed up evenly from below (`engine::look::dome`): smooth over any
  shape, and over a circle the round drop it was. The engine makes it once a shape, as a map; the
  look's `domeHeight` and `domeDepth` read it. New: `Host::shape_dome` (`host.maps[5]`),
  `dome::of_box`, `dome::map`, `GooLook.dome` (API 25).
- What each app must change:
  - Swipely: an app build with the new engine.aar, its shader reading the domes of its icon shape,
    rounded square and squircle.
  - Oryx: the frame's dome made with its distance field, and read in its shader. Without it the
    frame is lit as before.
  - Wall: nothing (its gas has no dome).

## 0.50.0

- Performance (Olex 2026-12-23: "try to make our engine as fast and efficient as possible ... for UIs
  on phones or laptops ... but also crank it up"): the chip's liquid does 36 to 46 % fewer passes a
  frame and less than half the work of a frame while ink moves, for the same picture (the ink within
  1.5 of 255 of one carried four times as fine, the flow within 0.2).
  - Ink: carried in as many substeps as the most the flow takes out of any cell asks for
    (`TAKEN_STEP`), not as its fastest flow would: about 2.4 times fewer. What passes each cell's
    sides is worked out once a frame, and the water has a grid of its own, so a pass reads 2.6 times
    less. None at all until something is poured, nor once it has all faded.
  - Friction: as many passes as the flow's real speed needs (`Effects::fastest`), about a quarter.
  - Sparkles: their flow without squeeze starts from the last step's and takes 6 sweeps, 60 before,
    and comes out closer. No sparkles, no work on them.
  - A liquid at rest (still for 2 s, with nothing new asked of it) takes no steps at all until
    something moves it: `Liquid::rests` says so, so an app needn't redraw it either. Swipely's
    bridge draws its maps no more then.
- Two more performance levels, picked by Power only (Follow system never does): Light (30 frames and
  steps a second, 4 px a cell, no sparkles) for small panels on battery, and Ultra (up to 240, 0.8 px
  a cell, up to four times the cells and three times the sparkles) for a device that needn't spare
  anything. Settings `light_*` and `ultra_*`, Power 4 and 5. The other three are as they were.
- The frame rate climbs back after a load has gone: Swipely stayed at 40 fps after music. The
  governor no longer learns what a rung costs against the next (a load that came or went between two
  was taken for the rung's own cost), and keeps the calm time it has gathered over a pause, so
  swipes shorter than a second add up (`Governor::ratio_up` is gone, `GelGovernor.ratioUp` gives 1).
- What each app must change:
  - Oryx, Swipely, Wall: nothing in code; the new settings and Power's two choices show up in the
    list. An app that reads the liquid's fields itself finds the water in `Liquid::water`, no longer
    in `Liquid::fields`' last layer (breaking; none does).
  - Swipely: an app build with the new engine.aar (the settings list is longer).

## 0.49.0

- Review fixes (the review of 2026-12-22, its numbers in brackets):
  - A liquid keeps going when its grid changes: a shape that grows, shrinks or gets a tail carries
    its flow, mass, inks and sparkles over by place (`gpu::regrid`), where a new size made a new
    liquid, at rest and all plain water (2), and Swipely's tail stretched the dot's liquid out
    with it (7). A wall that moves in pushes the liquid once, wherever the grid is made anew: the
    push never arrived when the shape grew, and was left over as sloshing otherwise (11, 12).
  - A new swipe (`FluidInput::fresh`) starts with the liquid still, not in the last one's flow (8).
  - The slosh a move gives is held to its limit as the chip's liquid runs, not as the processor's
    did, which stood still (10): hard drags may slosh less than before at the same settings.
  - The liquid heeds the shallows under a newly chosen tab at once, not only after the text or
    the box changes (13).
  - Spread goes as far as it says on any grid and at any Feature size, for liquids (more substeps)
    and gases (a blur of its own in stages, `sim_spread`); it was held to a quarter of a cell's area
    a step, so its upper end did nothing on a fine grid (22).
  - Wave speed at its end (sealed) with text or icons at a Depth above 0 no longer blows the flow
    up: the pressure and the flow count the same open share of each side (24).
  - Backscatter no longer changes how hard Swirl spins the eddies up (25).
  - Liquid steps below 20 a second no longer run the liquid in slow motion: the time between steps
    counts whole (23).
  - `Host::stream` gives the pour's place in the picture, so Surface › Rings under the stream can
    ring there (26).
  - `Host::reset` keeps the screen's rate, the power mode, what the governor learnt and
    `read_back` (33).
  - Buckets removed or added between two steps, as while paused, keep their own liquids:
    `FluidInput::removed` is a list (35).
  - A frame that comes a little early still steps the liquid: Battery saver no longer stutters (36).
  - Goo lab: "Take Oryx's own settings" reads them where Oryx saves them (32). Zoom, size, text size
    and buckets stay as set on every tab and after a restart (34). The Gas scene's Viscosity box
    shows its value at the start (37). Each scene shows its own graphics error until it is reset (38).
  - Android bridge (API 24):
    - A click on the 65th or later item of a level no longer crashes (`MOST_YS` 256; a longer level
      counts by list order) (1).
    - No call waits for the sound stream to open or for the liquid's graphics device: a thread of
      the sound's own opens and closes it, and steps give an empty liquid until the chip is ready.
      `GelFluid.step` is a plain native, no longer `@CriticalNative` (4).
    - A new swipe never shows the last one's liquid: `PIC` is -1 until its own first picture, waited
      for up to 4 ms (9).
    - A graphics chip the phone resets is made anew; one that couldn't be made is tried again at the
      next swipe (27).
  - Sound:
    - Goo sounds open the stream themselves after quiet seconds, and never pile up (16).
    - A held state sound fades with its state instead of swelling as it lets go (17).
    - Every rim hit and landing of quick swipes plays; a new snap calls off only what hasn't
      happened yet (18).
    - Repeated clicks keep all their notes (256 voices, 20 sounding at most) (19).
    - Goo sounds on pick, open and run take the thickness and settling of the goo they land in (20).
    - A new sound bank lets the old one's notes end as they were (21). Ten reference blocks (sound
      "edges" 74 to 83) differ on purpose; their test names them.
    - Sounds cut off by a lost headset don't play at the next swipe (28).
  - What each app must change:
    - Oryx: `Host::stream(shape)` is `Host::stream(shape, shown)` (breaking), `shown` the shape's
      middle in the picture (`Shown::x`, `Shown::y`), CSS px; the result goes straight into
      `Shown::pointer`. `FluidInput::removed` is a `Vec<usize>`, an `Option<usize>` before
      (breaking; only for an app that sets or reads it itself).
    - Swipely: an app build with the new engine.aar (bridge API 24); no code of its own changes.
      `PIC` is -1 at each swipe's start too.
    - Wall: nothing in code. Vinyl's Spread (1.7 mm² a second) now holds at a fine Detail too, where
      it was cut short (at Detail 1 and 60 steps a second, to about 0.36): a fine grid's gas is as
      soft as a coarse one's.

## 0.48.0

- Parity (Olex 2026-12-18: "we want parity in how our effects work in all apps, that means we don't
  hide any settings or keep some hidden parameters"):
  - Moving › Snap kick scales the snap throws an app gives in its body (`Body::ticks`), so Swipely's
    dot snapping to an item throws its liquid as hard as Snap kick says, as Oryx's tab switch does.
  - Swipely's bridge takes the buckets and pours from Pouring › From bucket (`Host::liquids`,
    `Host::item_pour`): in the item's hue while that bucket has Random colours on, as Oryx's tab
    pours in its icon's hue. `host::hue_of` is the engine's (Oryx's own copy is gone). A bucket
    taken away in the app's settings turns its liquid back into base liquid (`set_vals`).
  - `Host::stream`: where the pour falls, the look's pointer in an app with no finger on its liquid,
    so Surface › Rings under the stream ring under Oryx's tab pour.
  - The gas's settings are in the liquid's real units (breaking for Wall): Viscosity, Spread and
    Colour mixing mm² a second, Fade seconds (how long it takes to thin away, 0 never, as the
    liquid's), Rise mm a second², Cling mm a second, Swirl size mm (0: a cell, as Swirl size 1 was;
    `Effects::swirl_size` is design units now, so a finer Detail draws the same whirls sharper
    instead of finer: Olex 2026-12-18, Wall build 80 "granular"); the gas and the liquid share one set of settings (Olex 2026-12-18: "ALIGN EVERYTHING"):
    the gas gets Grid › Feature size (what stirs it: its jets' width) and Liquid › Turbulence (its
    own eddies too small to draw, Prandtl's mixing length 0.075 × Feature size × its speed, mixing
    its flow and, ÷ 0.7, its gas, so strands thin out smoothly at any Detail as a coarse grid's own
    blur once made them: Wall build 84 "curdled milk") and Backscatter; Swirl, Swirl size and
    Swirl energy move to the Liquid group and the liquid has them too (`Layer::swirl`,
    `swirl_size`, `swirl_energy`; 0, 0 and 1 by default: no change), and Liquid › Drag (the
    flow slowing by itself besides its floor, `Layer::air_drag`; 0: no change);
  - One settings list (Olex 2026-12-18: "nothing that controls simulation should be app
    specific"): `GAS_SETTINGS` is gone; a gas reads `settings::SETTINGS` by name. What only a gas
    uses is there too: Liquid › Wave speed, the Rise group (Rise, Rise across, Rise down: both 0
    now means up the grid, no longer not-a-number), the Solid group (Grip, Cling, Spin) and
    Pouring › Colour mixing (whether a gas carries colour is `GasPlace::colour`, no longer a
    not-a-number Colour mixing). `settings::shown` hides them from a liquid's page
    (`settings::NOT_LIQUID`, `liquid_uses`).
  - Pouring › Spread is mm² a second for the liquid too (it was a share, 0 to 3): 0.44 is the old
    1 at the default ripple (Feature size 14 px); Swipely's old `goo_ink_diffusion_pct` reads
    through the same curve. `GasPlace::mm` (millimetres a design unit)
    turns them into the grid's. Squeeze is gone: Gas › Wave speed (mm a second; 0 never piles up)
    sets the same, as what drives it in a gas. `gas::cell_of` makes a Performance level's Detail
    the grid's cell. Goo lab's Gas scene takes the same settings (`gas::effects_of`, `fade_of`).
  - A text part (`host::Part`) has no margin of its own: it lies out to Shallows › Margin as the
    text does (breaking for Oryx: its tab's own Shallow margin is gone).
  - One fluid model (Olex 2026-12-18: "i told you how architecture must look"): every setting works
    for a liquid and a gas alike. Liquid › Wave speed (`wave`, mm a second, log; 6.64 = the old
    Gravity 0.003 at 1.5 mm, Swipely 21.01) replaces Gravity (breaking: `Layer::gravity` is
    `Layer::wave`, `Layer::wave_of(g, depth)` gives it from a gravity; Compressibility reads
    through it, `profile::heaps`); its slider's end (5000) is sealed (`settings::wave_of` 0). The
    liquid takes the Rise group (a tilt pushing its mass, `Layer::rise`, `rise_way`) and Solid ›
    Grip and Spin (its vessel's walls, `Layer::grip`, `spin`); the gas takes Flow index. Only Cling
    and Colour mixing are left gas-only (`NOT_LIQUID`). `gas::USES` / `gas::uses` list what a gas
    runs on; Goo lab's Gas panel and Wall's sliders are made from it with the settings' own labels,
    groups and ranges.
  - Moving › Finger grip (`finger_grip`, 0–2, 0.8): how much the finger's own movement drags the
    liquid, in every app with a finger on its goo. It was a constant (`LiquidPhysics::grip`), and
    Swipely's own Finger grip slider did nothing on the chip; Swipely's saved one carries over
    (`goo_slosh_direction_pct`).
  - Oryx's `gooInkSpread` reads through a curve to Pouring › Spread's mm² a second (old 100% =
    0.44), so its saved spread looks the same.
  - What each app must change: Swipely and Oryx drop their own Finger grip and tab margin; Wall
    takes its sliders from the engine's settings (`{"engine": name}` in its manifest); Wall passes `mm` and gives its scenes' props in these units, and
    its grid from the level's Detail; Swipely shows the bucket cards, From bucket and Snap kick;
    Oryx passes `Host::stream` as the look's pointer.
- No setting breaks the liquid (Olex 2026-12-18: "get rid of breaking parameters or uncontrollable
  behaviors"):
  - Moving › Drift (`drift`, 0 to 4, 0 by default): the slow wander that keeps a liquid moving
    while nothing touches it is a setting, a cheat. It was always on at its most (4), hidden in the
    old rules' Temperature, and a thin liquid (Viscosity 0.012, Oryx's and Swipely's) never
    settled: left alone it ran faster and faster. 0 now, so a liquid left alone comes to rest; an
    app that wants the old idle wander sets Drift 4.
  - Rise (a tilt) in a liquid tilts its level: the pull goes in with the pressure's push across
    each cell's sides (`Effects::lift_tilts`), so a layer pulled to its slope stands still (it
    streamed round the wall forever, faster the thinner), and sealed it moves nothing. A cell run
    dry holds no flow (below 5 % of the rest depth its flow fades out): the empty cells a strong
    pull left fell at full speed forever.
- Buckets are Goo lab's alone (Olex 2026-12-18: "its just a feature to test liquid mixing in
  goolab", "leave buckets for goolab only"): Pouring › Buckets, From bucket and every Bucket k
  setting are `settings::lab_only`, so no app profile holds them and an app's pages leave them
  out. An app has its one liquid (Base liquid): what an item pours is that liquid in the item's
  own colour (`Host::item_pour` is gone; Swipely's bridge pours `ink_color` from the base
  liquid). The Android bridge loses `GelChip.buckets` (API 23).
  - What each app must change: Oryx pours its tab with `Host::pour` in the tab's colour and drops
    its Liquids page's buckets; Swipely drops its bucket cards and From bucket.
- GPU maps (Olex 2026-12-18: "we want our phone to work less hard and to draw faster without CPU
  round trips"): the liquid's maps stay on the graphics chip. Sparkles, the without-squeeze flow,
  the readings and the glint and wall events are made there (`gpu/sparkles.rs`); a step reads back
  about 184 bytes and is one submission. Swipely's bridge opens the device with Vulkan's Android
  hardware-buffer extensions, takes in the app's ring of 8 `HardwareBuffer`s (`GelFluid.maps`) and
  draws each frame's last step's maps side by side into the next of them (`ATLAS_*`, input
  `MAPS_LATER`, output `PIC`/`PIC_N`; API 22). On the phone Swipely's liquid took 0.85 ms a frame
  instead of 1.6, its look the same.
  - What each app must change: Swipely gives its buffers and draws from the newest finished
    picture (`ChipMaps`); its ink is drawn raw, as Oryx's (no depth-darkened ink of its own). Oryx
    and Goo lab get real sparkles: their chip's 4th map (`maps()[3]`) is the glints at the glint
    grid's size, no longer a 1×1 placeholder, and Oryx's Rune binds it.

## 0.47.0

- Shallows › Rise time (`shallow_rise`, seconds, 0 by default: there at once as before). Olex
  2026-12-18: "on initial swipe liquid sloshes all around our dot and then our depth around icon or
  text gets applied gradually squeezing out the liquid". From the liquid's start (a new swipe, the
  launcher opening: `FluidInput::fresh`, or `Host::reset`) the water over the text or icons goes
  from its full depth to Depth over Rise time, for the flow (the floor rises and squeezes the
  water out) and the drawn dip alike. Each new icon on the liquid (Swipely: each item activated)
  starts at full depth and sinks over Rise time again; text, once in, follows the typing at once.
  The shallow area grows in over the same time (Olex 2026-12-18: "shallow area actually grows and not
  spawns all together"): its edge moves out along its own distance field, from the shape shrunk to
  nothing to its whole zone and Margin (`icons::grown_reach`; the text's zone keeps its layers'
  distances and is redrawn, the icons' dip picture is redrawn, each step until it is in). `Host::shallow_now` (the depth now), `Host::dip_shoal` (the icons' dip's `shoal`
  now). Android: the dip's `shoal` (`GelFluid.DIP_SHOAL`) is written every step, so an app reads
  it every frame, not only when the dip's version changes (Swipely: `LiquidCore`).

## 0.46.0

- (0.45.0 was never released: a tag by that name was made by mistake on unmerged work, so this release skips it.)
- One Performance group in every app (Olex 2026-12-18: performance settings he can tune to a good-looking
  low): Power (Follow system, Battery saver, Balanced, Smooth) and, for each level, its frame rate,
  liquid steps, detail and sparkles. Detail moved here from Grid: it is the Balanced level's detail
  (same name `detail`, same default, so saved values carry over). `Host::level`, `Host::budget`,
  `perf::budget`; the governor starts from the level's frame rate, the chip steps at most the level's
  steps a second, the grid follows its detail, the sparkles its share. Apps hand in the system's power
  mode as before (`set_power`) and show the group; their own quality pages go. Android:
  `GelChip.budget(vals, mode, out)` (API 21), what the level spends from the settings alone.
- The host runs the liquid on the graphics chip itself (#25 Single entry point, step 1; Olex
  2026-12-17: one engine API for every app). `engine::host::Chip` is the liquid on one graphics
  device (`Chip::new`, `Chip::warm` to compile its passes ahead on a thread of its own);
  `Host::attach_chip`, `use_device`, `detach_chip`, `chip` and `run_chip(queue)`, once a frame
  after the steps, which feeds the chip every step taken. `Host::uniforms` fills the look's grid
  block from the chip's own grid, so no app copies it in. Goo lab and the Android bridge
  (`GelChip`) use it; their own copies of this are gone. Apps on `take_fed` + `Liquid::step` keep
  working; Oryx should move to `Host::run_chip` (its `rune/src/chip.rs` loop and grid copy go).
- The host keeps the frame rate up itself (step 2): `Host::set_power(Mode, screen_hz)`,
  `frame_time(work_ms, interval_ms)`, `fps()`, `braked()`, `pace()`, `hold_pace()`; the engine's
  governor runs inside it, and its brake (only when even 24 fps can't be held) makes the chip's
  grid one level coarser. Android: `GelChip.power`, `pace`, `getFps`, `isBraked` (API 18). Apps
  hand in only the system's power mode and their frames' times; their own governor wrappers go.
- What the chip's liquid did comes back through the host (step 3): `Host::read_back(true)` makes
  `run_chip` read the last step back into `Host::out()` (flow, push, swirl, kinetic, curl, the
  maps; a step late, so nothing waits) and the surface follows it; `Host::run_chip_input` steps an
  app's own input (Swipely's dot) the same way. Fixed: `FluidCore::read_chip` gave nothing back for
  any shape bigger than a dot's grid (Oryx's pill): the output maps now grow to the grid.
  An app whose host is on another thread than its device runs `Chip::run(queue, fed, layer,
  Some(&mut out))` and hands `out` to `Host::take_out` (Oryx), the same output as `run_chip`'s.
- Swipely's dot runs through its host (step 3): the Android bridge's `GelFluid` hands its chip
  liquid to the host (`Chip::warm` on its own thread, then `run_chip_input` with the read back)
  and its own device loop and layer are gone. Icons lying on the liquid are a host feature:
  `Host::set_icon_mask`, `set_icons`, `lay_icons` and `dip` (each icon's zone worked out once
  from its outline, the zones melted into one dip, the floor under the liquid), moved unchanged
  from the bridge, so the dip is the same to the pixel.
- One sound API (step 4): the mixer's commands are the engine's (`play::Cmd`: `of`, `apply`,
  `liquid`), with `Player::settings` and `play::churn`; `Host::sound_liquid` gives how the liquid
  sounds from the host. The Android bridge's own copy is gone; Oryx's own (`src/sound.rs` Cmd,
  churn) should move onto these with its Engine PR.
- One gel body (step 3): a Gel body settings group (Stiffness, Softness, Elasticity, Damping,
  Density, Surface tension, Throw from finger speed, Momentum, Max build-up, Rim wobble, Liquid
  pushes rim; defaults as Olex has them in Swipely, Oryx's Tab knobs as they were) and
  `Host::physics(&over)` / `gel_settings` (with the liquid's Viscosity, Gravity, Skin tightness).
  Goo lab's box springs back as that gel body: Moving › Snap-back speed and Snap-back bounce are
  gone. Android: `GelPhysics.ofEngine` (API 19). Swipely's Body and skin sliders and Oryx's Tab
  knobs should become this group.
- Old bridge classes no app uses are gone (step 5): `GelMixer`, `GelOut`, `GelBank` and `GelSwing`
  (Swipely's sound is `GelSound` since 0.43; the mixer and bank cases stay checked in Rust).
  Android API 20.
- Gas through the same facade (step 6): `host::gas::Gases` runs each of an app's gases by key, its
  settings by name (`GAS_SETTINGS`: Liquid › Viscosity, Pouring › Spread and Fade as the liquid's,
  a Gas group for Rise, Swirl, Squeeze, Drag, Grip, Cling, Spin). Wall should step its gas
  through it rather than `gpu::Fluid`.
## 0.44.1

- The ink's carry reads its cells straight from the textures again, not through a tile in the
  workgroup's shared memory (0.44.0). The tile was faster on the PC's graphics card but two to four
  times slower on the phone's (Adreno 840: Swipely's ink pass 9.8 ms a frame against 4.8 ms,
  Goo lab's 26 ms against 6.1 ms), enough for Swipely to drop to 40 fps whenever anything else
  used the phone, such as Wall's Vinyl playing (Olex 2026-12-17). One path for every device; the
  output is the same to the bit. Nothing for the apps to change.

## 0.44.0

- The chip's height map is whole (alpha 1 everywhere). Since 0.41.0 its alpha held what of each
  cell the shallows' floor leaves open; Android's bitmaps premultiply, so Swipely read the depth
  and slope under its icons as next to none: a ring of depth round each icon (Olex 2026-12-17,
  Swipely build 619: "banding like before", as build 611's). The look draws the dip from the
  app's own zone and never read that alpha. Test `the_height_map_is_whole_under_the_shallows`.
- Ink held in cells under shallows at Depth 0 no longer shows as the grid's squares: the look
  shows the ink as much as the water over the floor (Goo lab, Olex 2026-12-17).
- The chip liquid steps about twice as fast on the graphics chip, its output the same to the bit.

## 0.43.0

- Swipely's whole sound lives in the engine (Olex 2026-12-17: "get swipelys sound system and put
  it into our engine, and then after that, swipely should use it from engine"). `engine::play`:
  `Player` takes an app's settings as JSON (`spec/sound/SETUP.md`: the click, its effects, the goo's
  sounds, an item's own over them), decides each menu moment's click as swipely's `ClickSound` did
  (scales, tunes, an item's own note, character, speed, glide, chord, repeats, Hold) and the goo
  sounds on it (chance, gap), and gives the vibration's shape (`pulses`), the settings' graph
  (`wave`, `pitch`), the sliders' preview and the editor's audition. `click`: an item's own note and
  gel body (`ClickAt::note`, `GooAt`), the bank's Menu card switch (`ClickSetup::menu_on`), a built
  tone in `ClickTuning`. Android: `GelSound` (API 17) plays it all on the real-time stream, which it
  opens at the first sound and closes after 2 s of silence itself, keeps the last seconds as
  click-capture.wav (Record sound), and counts the liquid calm with no frame for 300 ms.
  Swipely must move to `GelSound` (its Kotlin synth is gone); `GelMixer`/`GelOut` stay for now.
  (0.42.0 was tagged by mistake on this branch before it merged; 0.43.0 is the release.)

## 0.41.0

- The text's shallows follow its letters (Olex 2026-12-16: "grow it and then shrink merged, so
  our mask can follow our letters precisely if we want", "really fast and smooth, so that it
  doesn't interrupt our typing"). `engine::sdf`: a picture's signed distance (marching squares'
  edge, nearest piece carried in two sweeps, strips on several cores), `sdf::closed` (grown,
  measured again, shrunk) and `sdf::zone`. `Host::set_text` makes the zone at once from the
  whole text: Text › Grow and Shrink (now the text's too, default 6 and 6; Oryx 6 and 6), Margin
  round that, Edge softness over the margin; a part's own margin; an icon's part the circle round
  its box. The zone is the text map's alpha (red, green and blue stay the cover) and the floor's
  cover; the look thins the water to it at every pixel on the graphics chip too (`shoal`).
- The water's edge over the text is as sharp as its zone (Olex 2026-12-17: Oryx's rough edges
  "of depth map", then "same double depth problem swipely had", "banding"). The text is a dip
  drawn at each pixel, as Swipely's icons are: the floor under it only holds the water back
  (drag) and pushes none off, so no water piles round the text a cell coarse; the height map's
  blue is the water's surface (smooth across the text's edge; dry land at rest), and the look's
  dip is taken away at each pixel from the zone (`shoalAt`) rather than the cell's share of it.
- One dip for every app (Olex 2026-12-17: "it must work like swipely", one engine): Oryx's text
  is drawn as Swipely's icons are. `sdf::eased` (full inside, easing off over Edge softness of
  the shape's radius, `sdf::SOFT_R`: an icon's, or half the letters' height) and `sdf::shoal`
  (the look's dip: 1 − Text depth) serve both; the look's dip is `bd − shoal · shoalAt` alone,
  with no dry land of its own (that drew the text at full depth inside a thin dark line, the
  double edge of Oryx builds 282 and 283; test
  `the_texts_dip_has_one_edge_its_dry_land_drawn_as_its_thinnest_water`). Edge softness now
  eases whatever the Margin (at Margin 1 it had a third of a pixel; test
  `edge_softness_eases_the_texts_dip_off_over_the_letters_radius_as_swipelys_icons`). Swipely
  draws as before.
- Text and icons are a floor under the liquid as deep as Shallows › Depth, for every app
  (Olex 2026-12-17: "where depth is 0, water cant pass there, so it naturally avoids that zone",
  "if depth is 1 ... disabled completely"). Each side between cells passes as much as the water's
  depth across it (the pressure's push, the flow's carry and the inks' alike): at Depth 0 the
  liquid goes round, and thin water rubs hard on its floor, so it squeezes in only where pushed
  hard. It pushes no water off, so no ring piles round it; the floor is the same per-pixel zone
  the dip is drawn from, so the flow's edge and the drawn edge lie together and slope alike.
  Swipely's icons lay their dip under the liquid the same way. No cells are made walls any more
  (the old dry land stepped with the grid), and Drag and Rise time are gone: no knobs but the
  depth (tests `the_liquid_goes_round_text_at_depth_0_and_gets_over_it_the_more_the_deeper`,
  `at_depth_1_the_text_leaves_the_liquid_as_it_is`, `an_icon_makes_a_dip_for_the_look_and_the_same_floor_for_the_liquid`).
  The one way the apps differ: Swipely's icons are fixed, so their zones are worked out once;
  Oryx's text changes as it is typed, so its zone is worked out on each change (Olex: "our
  engine should allow both").
- One "Shallows" settings group for every app, text or icons: Depth, Merge, Margin, Depth slope
  (was Edge softness: Olex "lets call it depth slope"). Merge replaces Grow and Shrink (Olex
  2026-12-17 card "Merge + Margin"): the shape grown and shrunk back by as much, so gaps and holes
  close and the outline stays; Margin alone takes it outward (Grow above Shrink did the same
  twice). Swipely's icons now use Margin too (swipely profile Merge 4, Margin 2 dp: its old Grow
  6, Shrink 4).
- A part (the tab's icon or label) and the text round it make one zone: each has its own
  distance, margin and soft edge, melted into one (the most of them), where a part's margin was
  taken inside a box round it and the zone stepped at the box's straight edges (Olex 2026-12-17,
  Oryx build 287: lines between the tab and the input, "they must be one shape"; test
  `a_part_and_the_text_round_it_make_one_zone_with_no_box_edges`).
- Swipely's icons' zones are measured by the engine's own `sdf::closed`, as Oryx's text: once
  for a fixed icon and kept; the text's on each change. The bridge's own exact distance pass is
  gone (the edges move under half a pixel).
- Removed: the line boxes round the text (`lines`, `LineBox`, `PartZone`), Text › Corner radius
  (`shallow_round`), `FluidInput::shallow_margin` and `shallow_round`, `Floor::parts` and
  `TextPart`. An app hands only its cover and parts (`Host::set_text`, `Host::set_text_parts`).

## 0.40.0

- An app's own liquid runs on the graphics chip (Swipely, Olex 2026-12-15: "same look like
  before, just with new better engine"). Android bridge `GelFluid.chip()` steps the app's liquid
  input on the chip and hands back the flow and maps its own goo shader reads (API 9 to 16):
  sizes in dp from device px (`DENSITY`), a fluid's passes compiled once whatever its size,
  `GelChip.prepare` making the device ready on a thread of its own, what the chip gives back read
  a step late (no step waits for it), the app's settings making its liquid and look whole
  (`Host::settled`, `GelFluid.look`), the app's own pushes as Oryx's (`Host::push`,
  `Host::measured`) and the surface liquid handed back (`SURFACE`). The height map reaches the
  app with alpha 255 (Android premultiplies bitmaps).
- On the chip, moving parts of the shape drag the liquid as on the processor, and the liquid in a
  part that closes flows back to the liquid that stays (walls give back): before, the dot slowly
  drained swipe after swipe. The chip's dye shows as the processor's, its share times the depth.
- An icon on an app's liquid is a dip drawn by the look at every pixel (`GelFluid.DIP`): its
  smooth distance zone, from the icon's own picture grown then shrunk (holes closed), worked out
  once, measured to the outline's segments and read as a cubic B-spline, easing over Edge softness
  (1 = the icon's radius); the liquid itself runs as with no icon. Text › Grow and Shrink;
  `TextPart.given`. An app may declare the look's optional `shoal` and `shoalAt` itself: the
  look's stubs are left out where the app declares them (`look::splice`, `GooLook.splice`).
- Text › Rise time 0 lays shallows at once; above it a new cover or a resized grid eases in.
- A cell's shallows cover is the exact share of it the floor covers (`Floor::mean`): it read up
  to 1.5 times too full, unevenly cell by cell, which also roughened Oryx's text shallows.

## 0.39.0

- At Text depth 0 no liquid gets onto the text (Olex 2026-12-15: "if text depth is at 0, it
  should not allow any liquid behind it", "it still must falloff smoothly"). Where the text's
  zone covers a cell fully, the cell is dry land; the zone's soft rim (Text › Margin, Edge
  softness) is a beach the water thins up onto. Above 0 nothing changes.
- The shallows' zone round each line is a rounded box (Olex 2026-12-15: "make corners of that
  shallow area rounded, controllable"): new setting Text › Corner radius (`shallow_round`, px,
  10; 0 square, at most half the zone's height), `FluidInput::shallow_round`. The zone is worked
  out from each line's box straight (out to the margin, eased over Edge softness) in place of
  widening and blurring the cover.
- An app runs its liquid exactly as Goo lab does through `Host` (Olex 2026-12-15: "There should
  be 0 difference between how goolab and oryx win work!"): `Host::set_outline` gives the shape's
  own outline (CSS px from its middle) in place of the rounded box, `Host::shifted` says where a
  resized box's middle went (the liquid keeps its place on the screen), and `Host::stir` keeps
  it stirred for a frame (an answer being written). Nothing changes for an app that doesn't
  call them.
- Parts of the text can keep zones of their own (Olex 2026-12-15: the tab's icon "should have
  separate shallow zone that goes all around its circle backplate", its label its own, with the
  tab's own margin): `Host::set_text_parts(&[Part])` (a box of the text's device px, a circle
  round it or a box round what the cover holds there, its own margin in px),
  `Floor::parts`/`TextPart`. Without parts nothing changes.
- Dry land under the text shows as land right to its edge: it showed the nearest water within
  three cells, as the shape's walls do, so a small zone (a label at Margin 0) looked gone.

## 0.38.0

- Liquids only look different; they all move alike (Olex 2026-12-14: "it should be just very
  nice effect of dyed liquid mixing"). `Bucket::nu` and `Bucket::density` are gone with the
  settings Base liquid › Viscosity, Density and Bucket › Viscosity, Density; Viscosity is back
  in the Liquid group (key `nu`). Each liquid's weight shook the flow a cell at a time (a grain
  in the colours). The liquid no longer hands the flow a mixture texture.
- A little poured stays a little (Olex 2026-12-14: "poured liquid eventually wins over base one
  even if i poured a little"). The water's amount is carried too (a layer of its own) and each
  liquid moves as its share of that water, in substeps of at most a quarter of a cell: shares
  stay between none and all and the amounts are kept exactly. Before, each liquid was carried on
  its own and set back to none where it went below, which made liquid from nothing; and a cell
  could give all its water in a substep, its shares running away into a lattice of dots.
- Each carry pass moves every liquid at once (one dispatch a pass, not one a liquid), so the finer
  substeps cost no more dispatches than before (Olex 2026-12-14, Goo lab build 9: "it lags").
- A squeezable gas's pressure, carried from step to step, starts each step from the smaller of
  its two scalings (by the step's length over the last's for what spans many cells, and the
  other way for what spans a cell), never from more than it comes to. Since 0.32.0 a step of
  25 ms after one of 0.2 ms took 125 times the push in near-empty cells beside a swiped record,
  and Squeeze about 0.3 ran away on Olex's PC (test
  `gas_squeezed_or_not_survives_frames_that_come_unevenly`, now at seven squeezes round 0.3).
- Goo lab: the right panel's category tabs wrap onto as many lines as they take; past the
  panel's edge they could be reached only by searching.
- Liquids only mix (Olex 2026-12-14: "lets take them out and focus on mixing just liquids";
  "base liquid should not be different from any other buckets liquid"). Oily liquids and
  reagents are gone: `Bucket::oily`, `Bucket::reacts`, `Reaction`, `FluidInput::reaction`,
  `Host::reaction`, the settings Oily, Reagent and the Reaction group, and the passes that kept
  oily liquids apart and made reagents react (cs_mix). The base liquid's settings are a bucket's.
- A pour takes the place of what flows through it (Olex 2026-12-14: "when i pour one bucket
  and then other one, first one does not change"): at Pour's rate and, besides, at the rate the
  water flows through the pour, so what a stream carries off is the poured liquid. Before, a
  stream sucked the water round the pour through it faster than the pour took its place, and
  about a quarter of what it carried was the liquid that was there.
- Each bucket has its own Random colours tick (Olex 2026-12-14: "each bucket then should have
  its own random colours tick"): Bucket › Random colours (off as made; its Hue is hidden while
  it's on), `Host::random_colours(k)`. Pouring › Random colours is gone; the Oryx and Swipely
  profiles turn it on for bucket 1, as they had it for every pour.
- What's poured stays in the water (Olex 2026-12-14). The liquids' layers are carried cell by
  cell, as much leaving one cell as enters the next (flux-form semi-Lagrangian with a limited
  slope, one way then the other, in substeps of at most two cells), in full floats (the texture
  array is Rgba32Float). Before, they were traced back to where they came from in half floats,
  and every pour drained: a drop of oil about 5 % a second even in still water. Only Fade and
  pours take a liquid out now. The liquid's maps take twice the graphics memory for the layers.
- No surface tension (Olex 2026-12-14: buckets of lower surface tension "spreads into boiling
  manner", "fractal noise that can start glitching uncontrollably"; "give me either clean mixing
  effect or nothing"). The Marangoni pull is gone, with `Bucket::tension` and the settings
  Base liquid › Surface tension and Bucket › Surface tension: a drop of lower tension kept the
  water churning in cell-sized noise long after it spread, and an oily one ran away. The
  mixture texture is now weight, thickness's log, how oily. Goo lab: the right button pours only
  while held, and the left button never pours.
- Liquids alike mix as one liquid (Olex 2026-12-14: with every bucket set as the base, where
  they met the water kept "boiling", even after it settled). The water carries only each poured
  liquid's share (and the colour it came in, and the reagents), a layer each of one texture
  array; what a cell is made of (weight, surface tension, thickness, how oily, dye, glow) is
  worked out from the shares and what each liquid is now, against the base liquid, in full
  floats (`Fluid::mixture`'s texture is Rgba32Float; its surface tension is against clean
  water's). Before, each property was carried as its own field beside the share, corrected on
  its own and stored in half floats, and where they drifted apart the surface was pulled a cell
  at a time. Up to eight buckets (`FluidInput::buckets`, `bucket_count`, `pour_from`,
  `removed`; `FluidInput::bucket` is gone); a bucket taken away turns its liquid back into base
  liquid. Settings Pouring › Buckets (1 to 8) and Bucket 5 to 8; `Host::buckets`,
  `add_bucket`, `remove_bucket`. Goo lab: the base liquid and the buckets in a left panel
  (add, remove), the other settings' categories as tabs in a row that scrolls sideways, and a
  panel over the liquid to pick the bucket that pours.
- The liquid on the graphics chip has the shallows under text again (Olex 2026-12-13: "liquid
  does not interact with it like before"): the floor rises under the text by 1 − Shallows of
  the depth, the water runs off it and piles round it (the pressure seeks the water's top),
  thin water over it rubs harder (a layer's floor drag goes as one over its depth squared) and
  Text › Drag rubs besides; the look sees the shallows through the height map's alpha.
  `Effects` gains `shallow` and `shallow_drag`; the fed grid's fourth float is the cover; the
  grid's uniforms gain `k10` (208 bytes).
- The text keeps the liquid clear round it, so a liquid text field stays readable (Olex
  2026-12-14: "all swirls all motion goes around text with margin", "margin should be
  controllable"): the floor rises under the text's zone, the text widened by a new setting
  Text › Margin (px, 6), easing off across it. Shallows reaches nearly 0 now (a twentieth of
  the depth): no hard island, the thin water rubs so hard on its floor that swirls and stirring
  die down there, and the flow goes round it. `FluidInput::shallow_margin` (radii). The zone is a box round each line of text (its first
  letter to its last), widened by the margin, so lines near each other merge into one zone; the
  look no longer thins the water to the letters' exact outlines on the chip (Olex: "we dont need
  exact outlines of text"). Shallows is now Text › Text depth (key `shallow`, 0.4): 1 the
  water is as deep over the text as elsewhere, 0 it keeps out (a fiftieth of the depth stays),
  never a hard edge. New Text › Edge softness (0.3): how far the zone eases from the text's
  depth to the liquid's across the margin (0 a step at the margin's end, 1 all the way).
- One liquid, and a pour is more of it in another colour (Olex 2026-12-14: the liquid and the ink
  "have some kind of boundary" where they mix; "lets start from single liquid with same strength
  and other settings. what would change is only colour we pour"). On the chip the ink map holds
  how much of the water is poured liquid (alpha) and its colour; the rest is the liquid as it
  started. The look (new optional uniforms `wdy`, 1 the map holds shares, and `wdq`, the dye a
  poured share holds) gives every share the same dye, the liquid's own Strength, and adds them as
  dyes in one water add, so a pour can differ in nothing but colour: a pour in the liquid's own
  colour can't be seen. (A first build gave pours their own Strength, 1 against the liquid's 0.46:
  a first pour into the liquid went from near solid to see-through at its edge, a hard edge.)
  Settings: Liquid colour › Hue, Saturation, Strength, Glow, for the liquid poured or not; the Ink
  group is Pouring › Hue, Random colours (new checkbox: a new colour each pour; was Hue -1),
  Pour, Spread, Fade (new, seconds, 0 never: poured colour goes back to the liquid's). Ink
  Saturation and Ink's glow are gone, and Glow › Brightness; the Glow group keeps From depth,
  From stirring and From speed. A pour's colour is the liquid's, its hue turned
  (`Host::pour_colour`, since replaced by buckets, below). Goo lab shows an on/off setting as a checkbox. Swipely's
  `goo_liquid_glow_pct` maps to `glow_liquid`; its `goo_ink_saturation_pct` is no setting now.
- Buckets: any number of liquids, each its own (Olex 2026-12-14: "versatile and powerful mixing
  of different liquids dyed to different degrees of intensity", "a bucket system"). Every
  liquid, the base one too, is a `Bucket`: Colour (Hue, Vividness), Dye (0 clear water to 100 full
  ink, %), Glow, Viscosity (mm²/s), Density (g/cm³), Surface tension (mN/m), Oily, Reagent. The
  water carries what is poured as shares of it, in four fields (linear in the shares, so any
  number of pours costs the same; the rest is the base liquid, read live), and mixes as real
  mixtures do: colour a straight blend by dye (Olex chose it: clean, no mud), glow by dye,
  viscosity by its logarithm (Arrhenius), weight and tension by share.
  - Weight: a heavier spot presses outward along the floor (Ripa's depth-averaged layer,
    − g h ∇ρ / 2ρ), so a heavy pour slumps and spreads under the lighter water.
  - Surface tension: the surface pulls toward higher tension (Marangoni, ∇σ / ρ h), so soap
    bursts out over water. What lowers the tension is on the surface, as much as the water under
    it brings, so where the layer thins the pull eases (without it a soap's pull, never diluted,
    ran away).
  - Oily liquids keep apart from watery ones at an edge about two cells sharp (a conservative
    phase field, Chiu and Lin 2011, moving each phase's fields with it) and never spread into them.
  - Reagents 1 and 2 react where both are (second order) into Reaction's colour, glowing as it
    forms and fading over Glow time (chemiluminescence).
  - Thickness: each cell's viscosity and floor drag times its mixture's (`gas_thickness`).
  Settings: Liquid colour is Base liquid (Hue, Vividness, Dye in %, Glow, Density, Surface
  tension, Oily, Reagent; its viscosity is Liquid › Viscosity); Bucket 1 to 4 (as made: ink,
  syrup, oil, soap); Pouring › From bucket, Random colours (now a new hue for the bucket's
  liquid), Pour, Spread, Fade; Reaction › Hue, Vividness, Dye, Glow, Speed, Glow time. Pouring ›
  Hue and `Host::pour_colour` are gone: `Host::pour_from(shape, at, bucket, hue)`, `Host::bucket`,
  `Host::base_bucket`, `Host::reaction`; `Host::pour` pours the base liquid in another colour.
  `FluidInput` gains `base`, `bucket`, `reaction`. `gpu::Fluid::mixture` hands a fluid what it is
  made of (`sim_mixture`, binding 12) and an app's WGSL may give `gas_thickness`. The look drops
  `wdq`; with `wdy` the ink map holds the mixed liquids (colour × dye, dye) and the flow map's
  blue their glow. `liquid_dye` is now 0 to 100 (profiles 46).
- Goo lab builds and installs through the pipeline (Pipe): modules gains `.agents/hooks/quick-test`,
  `build` (Goo lab, version 0.1.0-<build>) and `install` (closes Goo lab, installs, starts it).

## 0.37.0

- The liquid's glow is controllable by what lights it, in a Glow group of its own (Olex
  2026-12-13): Brightness (was Liquid glow), From depth (1 brighter where the liquid heaps, as a
  fluorescent layer is; 0 even), From stirring (the hidden Flow glow, 3, now a slider: glowing
  plankton lights up where the water is sheared) and From speed (new, 0 none: brighter where it
  moves fast, a look). The look takes a new uniform `glw` (x: 1 − From depth, y: From speed);
  an app that sets none gets today's glow.
- The liquid's colour and glow and the inks' are set apart (Olex 2026-12-13: "configure it
  granularly"): a Liquid colour group (Hue, Saturation, and Strength: how strongly the liquid
  itself is dyed, 0.46 as before, 0 clear water) and in Glow, Liquid's glow and Ink's glow (1
  each, as before): each dye glows by its own, by its share of the light the dye swallows where
  it is (`inkShareAt`). The look's `glw` takes them in z and w, less 1 (0 as before).
- The settings sit in one list, grouped by what they are: Grid, Liquid, Sparkles, Liquid colour, Ink, Glow,
  Body (Milky, Fullness, Flow clearness, Clear where thin), Skin (Tightness, Skin glow and its
  thickness and clarity, Edge bloom), Light (was Lamp), Shape, Moving, Surface, Text. The
  engine knob `liquid.ink_spread` is gone: it multiplied Ink › Spread, the same thing twice.
- Backscatter no longer rips a deep layer (Olex 2026-12-13: on a layer deeper than about 1 mm it
  "completely rips the liquid"). Its kick was a new random field every step, as strong as all
  the energy the eddies took at once: it flickered, its noise kinked along straight lines, and
  where much was taken it spiked the flow past 100 radii a second. Now the noise drifts smoothly
  from one to the next over `SCATTER_TIME` (0.2 s, an eddy's turnover), its slope runs on
  smoothly (quintic), its strength is read over 3 × 3 cells, and each step's push is as weak as
  a push that keeps its way must be to give the same energy (√(dt / 0.2 s)). It goes to 2 again
  (above 1 a cheat). Tests
  `backscatter_at_its_most_never_rips_a_deep_layer` (his settings: 0.0075 of the layer at the
  height map's ends before, 0 now) and `backscatter_keeps_the_layer_lively_and_never_runs_away`.
- Goo lab runs the liquid on the graphics chip only: the Processor switch and the engine knobs
  (which drove only the processor's liquid) are off its panel.

## 0.36.2

- A thick liquid no longer collapses. The graphics chip solves viscosity on coarser grids too,
  and a coarser cell counted as open when half the cells it stands for were: beside a wall it
  pushed back too hard, and at a high Viscosity (Olex 2026-12-13: "high values break the liquid
  and make it collapse entirely") the flow grew each step until all the liquid was in a few
  cells. Now a coarser cell is open only where all its cells are (test
  `a_stream_into_a_thick_deep_liquid_never_runs_away`: fastest flow 127 radii a second before,
  3.2 now).
- A strong stream no longer rips the liquid into bursts. At Stream 3 the flow crossed about 25
  cells in one step, more than carrying the mass and pressing it back can hold, and spots emptied
  where fast flows met. A frame the fastest flow would cross more than 4 cells in is now stepped
  in parts (8 at most), the fastest speed read back from the card a frame late (test
  `a_strong_stream_never_rips_the_layer`: 11.5 % of the layer at the height map's ends before,
  none now).
## 0.36.1

- The graphics chip's ink no longer scatters into specks on a fine grid. Its spread was the spread
  of the ink that was in a cell, added to the ink the flow had carried in from elsewhere: on a
  fine grid (Olex 2026-12-13: Detail 1) the flow moves the ink several cells a step, and a
  stream's ink "glitches out of that spot and fills the whole shape" with specks of every
  colour. Now it is the spread of the ink where the cell's ink came from (test
  `ink_a_jet_pours_on_a_fine_grid_stays_whole_not_specks`: 56 % of the inked texels were specks,
  none now).

## 0.36.0

- The graphics chip's liquid remembers the shear it went through: carried with the water and
  eased toward the shear where it is over half a second (`STIR_MEMORY`), kept in the height
  grid's second channel (now `Rg32Float`) and handed to the look in the flow map's alpha (its
  square root against 80 a second; 255 still means none, as the processor's liquid gives).
  Flow clear and Flow glow (`flowStirAt` in `shader/goo.look`) read that instead of the shear at
  one instant. Olex 2026-12-13: a jet's two swirls each showed "2 dark dots from left and
  right": where a swirl's own shear and its neighbour's cancel, read at an instant the water was
  still, and with Flow clear below 0 still water shows clear. Ink shows the stretch it went
  through on its way, and the water flows on through those spots (test
  `inside_a_jets_swirls_no_spot_reads_as_still_water`: least over middle 0.09 at an instant,
  0.54 remembered). The processor's liquid and the apps' looks are unchanged (their alpha is 255).

## 0.35.0

- Two new liquid settings, the same for every engine (the processor's liquid ignores both):
  **Turbulence** (1 = real physics: a thin layer's own small 3D eddies mixing it, Elder's
  ν_t = 0.067 · √0.003 · depth · speed; 0 = a purely 2D flow; above 1 a cheat) and
  **Backscatter** (0.3: the share of the energy those eddies took that comes back as small
  random swirls the size of the depth; above 1 a cheat). Olex 2026-12-13: richer motion
  grounded in physics, with every cheat labelled and on a slider. In a deep layer the big swirls
  now break up and fade instead of settling into two or three; in a thin one both are small.
- `material::Layer` gains `turbulence` and `backscatter` (`Layer::eddy_mix`), `gpu::Effects`
  gains `turbulence`, `backscatter`, `backscatter_size` (additive; defaults off). The apps'
  profiles gain both at their defaults.

## 0.34.0

- A finger (and Goo lab's right-button stream) only pushes the liquid: the wake that stamped
  small eddies off its flanks is gone (`blocks::push::wake`, `FluidLook::wake`), on the graphics
  chip and on the processor when it is given a layer (the apps' own liquid never had it). Olex
  2026-12-13: the stream was "too turbulent, granular". A steady stream now leaves a fifth of the
  small eddies (test `a_steady_stream_pushes_a_smooth_flow_not_a_spray_of_small_swirls`), and
  its push is whole (the wake took 0.3 of it), so the stream pushes harder at the same Stream
  strength.
- Goo lab's stream points steadily: out from the shape's middle where it is pressed, then the
  way the pointer moves (it wandered at random).
- The test that held the processor's and the chip's liquids within a quarter of each other is
  gone (the chip's has no Calm, keeper or wake now; the processor's keeps its look rules until it
  goes); a setting still moves both the same way.

## 0.33.0

- The graphics chip's liquid has no swirl keeper and no Calm any more (Olex 2026-12-13): its
  flow is physics alone. The keeper, a look rule copied from the processor's liquid, spun small
  swirls up about 2.4 times; a spinning layer's middle sinks with its spin squared, so each
  emptied to a twentieth of the layer and a sloshed liquid filled with dark dots, "like chia
  seeds in water". Now a swirl's middle keeps about 0.65 of the layer a second and a half
  after a stir at the default Viscosity, 0.88 at 0.3 (test `a_swirls_middle_dips_only_as_deep_as_its_spin_asks`). `gpu::Keeper`, `Effects::keeper`
  and its five passes are gone (breaking only for code that set it: no app does).
- With no Calm, the chip's liquid at the default Viscosity (0.012 mm²/s, Oryx's own, which its
  profile depends on) settles only slowly after a stir; 0.3 to 1 (water) settles in seconds.
- The chip's small eddies are now about two thirds of the processor's (whose keeper spins them
  up), and its heaps up to a third bigger; the tests that compare the two compare flow and heaps.

## 0.32.0

- The graphics chip's liquid no longer makes mass from nothing. Where the flow pulled apart by
  more than a cell a step (a shape shaken hard, a fast stir on a slow screen), the carry asked
  cells for more liquid than they held and filled the gap from nowhere. Shaking Goo lab's shape
  at Gravity 0.003 left 3.5 times the liquid's mass over; putting Gravity to 1 after that made
  the stiff layer throw it about until the mass had grown 6e10 times and the flow map was full
  ("it freaks out very violently and then it breaks"). The carry now goes one way across the
  grid and then the other, each side's sweep held between its neighbours', so a cell gives what
  it holds and no more: the open cells' total moves by less than 1e-6 in every case measured
  (tests `gravity_turned_up_on_a_shaken_liquid_makes_no_mass`,
  `a_heavy_liquid_stirred_behind_another_window_makes_no_mass`).
- The pressure pushes the flow by the mass it moved. Next to a dry or thin cell under a stiff
  layer, the plain pressure slope is a whole layer's weight across one cell: the flow there
  jumped to 4238 radii a second (362 cells a step, 30 times the wave speed) while only a film
  crossed. Now it is at most about 17 cells a step in the same runs. Where the layer is even,
  and in a sealed fluid, nothing changes.
- A liquid that can't be squeezed (Wall's gas when sealed) skips the mass carry altogether.
  Squeezable, the carry reads more cells than before (about 130 texel reads a cell a step).
- The look: Flow glow and Flow clearness count the flow's shear only, not its turning. The
  middle of a swirl, which spins as one piece and stirs nothing, was lit as the hardest-stirred
  place (2.3 times the glow, and its clearness gone), so every swirl the keeper kept spinning
  showed a bright dot at its middle for as long as it lasted, though the liquid is thinnest
  there. Now the middle stays as calm liquid and reads darker on black, as a dip should; the
  swirl's edge and wakes light up as before (a flow sliding past itself counts the same as it
  did, a flow stretching 1.4 times as much). Every app's flow glow changes with it, and the
  golden pictures are drawn anew (test `the_middle_of_a_swirl_is_not_lit_as_stirred`).

## 0.31.0

- The graphics chip's liquid surface is the liquid itself: its height is the layer's depth (how
  far it heaps over its rest depth), its tilt that depth's slope. Before, it was a made-up
  height, dipped in every swirl and where the liquid ran fast and eased toward that, so each
  small swirl the keeper kept spinning showed as a shiny dot that lasted. A swirl on a level
  layer now leaves the surface level (test `a_swirl_on_a_level_layer_leaves_the_surface_level`).

## 0.30.0

- One set of liquid settings wherever the liquid runs. Goo lab's Grid group holds Feature size
  (px) and Detail (px a cell); Liquid holds Viscosity (mm²/s), Flow index, Layer depth (mm) and
  Gravity (share of Earth's). The processor's liquid and the graphics chip's both read these
  six, so switching between them shows the same liquid. (They read different settings before:
  Grid was empty with the liquid on the chip, and the two showed two liquids.)
- Gone from the list: Cell size, Most cells, Swirl size, Density, the old Viscosity step,
  Temperature, Eddies, Slip, Compressibility and Steps a second, and the list no longer says
  where a setting does anything (`settings::runs_on`, `On`, the JSON's "on"). The look rules
  (Calm, the swirl keeper, the finger's grip) are fixed and the same on both: Oryx's liquid as
  it was set (Density 1.37, Viscosity step -35, Temperature 100, Slip 1, Eddies 2).
- The processor's liquid takes its numbers from the six: its ripple is Feature size and its
  cell Detail (coarser past 40,000 cells, the ripple kept); the glass's drag 3 ν / d² and the
  viscosity even its flow out, thickening or thinning with the Flow index as on the chip (a new
  block, `blocks::push::friction`); its waves run at 0.68 of √(9810 × Gravity × depth) mm/s
  (its squeeze holds it up too; at the full speed it heaped two thirds as high as the chip's),
  stepped in up to 6 parts where they are too fast for the grid; its finger sheds the chip's
  wake at half the strength. It steps 120 times a second.
- Processor against chip, a 2 s stir read at 2, 4, 6 and 8 s (processor / chip). Defaults: flow
  0.83–1.06, heaps 0.75–1.38, small eddies 0.59–0.79. Viscosity × 10: flow 0.75–1.03, heaps
  0.63–1.15, small eddies 1.1–1.4 (both nearly smooth). Gravity × 10: flow 1.02–1.30, heaps
  0.84–1.0, small eddies 0.74–1.13. Detail 0.9: flow 0.80–1.04, heaps 0.75–1.21, small eddies
  1.4–1.9. Feature size 28: flow 0.76–0.84, heaps 0.81–0.99, small eddies 1.3–1.5. So flow and
  heaps are mostly within a quarter; on finer cells the processor still shows more small eddies
  (its carry keeps cell-sized eddies the chip's wears down).
- The processor's liquid at the defaults is not what it was at Oryx's old settings: it flows
  about a tenth slower after a stir, heaps about as high, and shows 0.45–0.7 of the small eddies
  (the layer's drag and viscosity are new to it). `FluidCore` itself is unchanged for the apps:
  with the new `FluidLook` numbers at 0 it is bit for bit what it was (the reference traces
  pass).
- App profiles hold the six in place of the old settings (an older profile's old names are
  passed over). The apps' own settings read from them as before and come out as today: Oryx's
  and swipely's Viscosity step from Viscosity (the viscosity whose drag calms a liquid at rest
  as fast as the app's step does: Oryx -35 is 0.012 mm²/s, swipely 37 is 0.23) and their
  Compressibility from Gravity (1 at 0.003, 0 at 0.009); Density, Temperature, Eddies, Slip
  and Steps a second are no setting any more and stay at each app's values. Goo lab's Swipely
  tab is closer to Oryx's liquid than to swipely's own now (swipely's Eddies 1, Slip 0 and
  sealed liquid are not in the six).
- Goo lab's saved settings.json: the old names are passed over, the six keep what was saved
  for the chip (or their defaults).

What apps change: nothing to build. `FluidLook` gains `wave`, `wake`, `drag`, `viscosity`,
`flow_index`, `shear` and `shear_time` (0 or 1: the liquid as before; a literal needs
`..Default::default()`). `host::settings::shown` takes no `chip`; `S::CELL`, `MOST_CELLS`,
`RIPPLE`, `DENSITY`, `VISCOSITY`, `TEMPERATURE`, `EDDIES`, `SLIP`, `COMPRESS` and `RATE` are
gone (oryx-win reads settings by name: `fullness`, `lamp` and the rest are still there).
`profile::AppKey` gains `back`.

## 0.29.0

- The graphics chip's liquid looks as the processor's does: it has the processor's swirl keeper
  (a look rule, not physics; fixed, no setting, at the processor's default Eddies 2). Each step
  the flow loses to the processor's Calm (0.7 of its rates) and the keeper spins the small
  eddies up with at most 0.95 of the energy Calm took, so it can never add energy. The chip's
  feeder also feeds the processor's Drift, so a liquid left alone wanders as the processor's
  does and is never fully still. Defaults: Viscosity 0.006 → 0.012 mm²/s, Layer depth 0.6 →
  1.5 mm, Gravity 0.01 → 0.003 (its range now starts at 0.001); the liquid's per-cell swirl is
  off. Against the processor at 2, 4, 6 and 8 s of a 2 s stir: flow within 14 %, heaps within
  24 %, small eddies 0.72–0.89 of its, surface tilt 0.60–0.82 (it stays lower after the stir).

Breaking, what apps change: `engine::gpu::Effects` gains `keeper: Option<Keeper>` (`None`
leaves a gas as it was; Wall's literal already ends `..Default::default()`, so nothing to
change). The uniform block is 192 bytes. Apps that show the chip's liquid get the new
defaults and a liquid that drifts at rest.

## 0.28.0

- The graphics chip's liquid shows small eddies. A finger now leaves a wake: the chip's feeder
  sheds small eddies off each flank behind it (`blocks::push::wake`), none faster than 0.7 of the
  layer's wave speed. The layer's shear through its depth (3 |v| / d) now thickens or thins the
  liquid and its drag on the glass, so a fast stream is held and a slow one runs on. Defaults:
  Viscosity 0.3 → 0.006 mm²/s, Layer depth 5 → 0.6 mm; the swirl gives back only what the carry
  smoothed (strength 2.4). Against the processor after a 2 s stir: small eddies 0.6–1.3 of its
  (were 0.05), surface tilt 0.56–0.72 (was 0.3), flow within 18 %. The processor's fine eddies
  come from its swirl keeper, which the chip does not copy.

Breaking, what apps change: `engine::gpu::Effects` gains `depth` and `shear_time` (Wall's
literal in `core/wall/src/direct.rs` adds `..Default::default()`; 0 depth leaves the gas as it
was). `FluidCore::feed` takes the fastest a shed eddy may turn (`f32::INFINITY` for none). The
uniform block is 176 bytes.

## 0.27.0

- The liquid on the graphics chip has six physical settings: Feature size (px), Detail (px a
  cell), Viscosity (mm²/s, default 0.3: it calms as the processor's liquid did), Flow index, Layer
  depth (mm) and Gravity (share of Earth's). Goo lab shows them when the liquid runs on the
  graphics chip, and the processor's old settings when it runs there; app profiles keep their old
  keys and gain the new ones at defaults.
- Viscosity is real across its range: solved with the glass drag for the end of each step
  (multigrid for thick fluids), so oil and honey are as thick as their number says, where before
  nothing above about 1 mm²/s was any thicker.
- Detail only changes how finely the liquid is drawn; a grid over 250,000 cells is drawn coarser
  and Goo lab's readout says so.
- The chip's liquid steps once a frame shown, and a frame longer than 1/50 s in two or three
  parts: single long steps made a fast-stirred layer run away, which the old limit on stiffness
  (waves of ten cells a step) had hidden; that limit is gone.
- Steps a second, Most cells, Compressibility and Sealed are no longer settings of the chip's
  liquid (`Effects::wave` 0 still seals a fluid, as Wall's gas uses). A corrected carry
  (MacCormack) kept no more of the small eddies than the cubic carry, so the carry is unchanged.

Breaking: `material::Layer` is now `{ nu, flow_index, depth, gravity }`.

## 0.26.1

- Sealed (Compressibility 0) no longer runs away on some grid sizes. The pressure solve's coarser
  grids halved rounding down, so an odd grid's last row or column had no coarser cell; along a
  wall there the sweeps' leftovers never settled, and from the last step's pressure they grew step
  by step until the flow filled the shape with noise. Each coarser grid now rounds up, an odd
  count's last cell part inside the grid. Wall's gas grids (640 × 81) get the new coarser sizes.

## 0.26.0

The fluid on the graphics card keeps its mass, one physical model (Olex: "bring our engine to
physically based structure"; `spec/blocks/FLUID.md`, "The physical model").

- Each cell holds its mass (a new grid, `Fluid::mass`), carried across cell sides by the flow as
  swept-mass fluxes at any speed and moved by the pressure's push, never made, lost or below
  empty. The liquid no longer goes dim after the first stirs: its depth sank from 159 to 133 in
  13 s of stirring, and the glow that follows it with it.
- Pressure from the material: `Effects::wave` (design units a second, the speed of its pressure
  waves; 0 sealed) replaces the held pressure (`Hold`) and the gas re-packed from it (`Pack`).
  The solve weighs each side by its mass (shallow water, Casulli). `Effects::squeeze` still works
  and maps onto a wave speed. Changing it while the fluid runs no longer glitches it out.
- `Effects::flow_index`: thinning or thickening when stirred (Carreau).
- What the read grid shows of the gas is its amount times the mass where it is.
- `material::Layer` (density, centipoise, flow index, °C, depth mm, Compressibility) and
  `Host::layer()`; `gpu::liquid::Liquid::step` takes the layer. Liquid settings: "Layer depth"
  (mm), and Compressibility now runs its waves at √(g depth / (1 + 99 c)): 1 heaps as the
  processor's liquid did, 0 sealed. The liquid's swirl keeper is off.
- The pressure solve is no longer singular at walls for squeezable fluids, and a moving wall packs
  the fluid before it.

Breaking, what each app changes: `Effects { .. }` written out in full needs `..Default::default()`
(or `wave` and `flow_index`); `Liquid::step` takes `&Layer` (`host.layer()`).

## 0.25.4

- The liquid on the graphics chip heaps up as the processor's does: `Effects::squeeze` now goes up
  to 4 (`SQUEEZE_MOST`: pressure waves half a cell a step), and the liquid's full Squeeze is that.
  At the gas's softest (1) its piles were a third as high, so its shine and the glow that follows
  how deep it is faded after the first stirs. The gas's own range (0 to 1) is unchanged.

## 0.25.3

- The liquid on the graphics chip (`gpu::liquid`) behaves as the processor's does after a stir:
  - Its ink is carried as the processor carries it (forward, traced back, corrected and kept within
    what it came from: a new `cs_ink` pass), so stirring no longer pales it or runs its colours
    into mud.
  - Its swirl keeps eddies half a radius wide (`Effects::swirl_size` from the cell size) instead of
    single cells, which broke the stirred flow up into grain.
  - Its surface reads the spin over the dot's own cell spacing, either way round, as the processor's
    does (it read each cell's own, signed).
- Goo lab opens without a console window on Windows.

## 0.25.2

- `Effects::cling` settles the gas (and its colour) in passes of their own after the carry. Worked
  out from the gas before it was carried, it moved gas that had already gone and made bright blobs
  and stripes in Vinyl's jets.

## 0.25.1

- `Effects::cling` moves the gas across cell sides, taking it from the side it leaves, so gas is
  only moved, never made: in 0.25.0 the gas gathering at the body's edge grew without bound at a
  strong cling (Vinyl's gas vanished at 100 %). A side is crossed at most a fifth of a cell a step.

## 0.25.0

#21 Cover colour, Cling: gas can settle round the body and cling to its edge.

- `Effects::cling`: the gas settles toward the body (`Step::body`) through the air, as fog
  settles, fastest at its edge and slower as 1 / r² further out, and comes to rest against the
  edge, gathering there in a layer. The gas and its colour settle alike. 0 (the default): none.
- Apps that build `Effects` field by field add `cling: 0.0`.

## 0.24.0

#21 Cover colour: the gas on the graphics chip can carry colour.

- `Effects::colour`: `Some(mix)` carries the colour each source pours, written by the app's new
  optional `fn gas_colour(p) -> vec4<f32>` (linear colour, and how much of the gas poured there
  is coloured). Colours ride the flow with the gas, fade with it, and mix where gases meet, and
  `mix` (design units² a second) blends them faster than the gas spreads. `None` (the default):
  no colour, and no cost.
- `Fluid::colour(key)`: the colour shaders read (red, green, blue, and the share of the gas that
  is coloured).
- `Fluid::picture(key, ...)`: a picture the app hands over (sRGB bytes), which the source reads
  with `sim_picture(uv)`: a record's cover, say.
- Apps that build `Effects` field by field add `colour: None`.

## 0.23.0

#20 One engine, step 2 begins: the goo's liquid runs on the graphics chip too.

- `engine::gpu::liquid::Liquid`: the liquid from the same input as the processor's
  (`FluidInput`), drawn into the same maps the look reads (flow, ink, height; glints empty for
  now), so the look's shader takes it unchanged. Its flow and depth are `Fluid`'s (the depth is the
  squeezed gas); the ink and surface are its own passes. Not yet: sparkles, shallows under text,
  readings for sound.
- `FluidCore::feed`: a step's input worked out on the processor (the grid fitted to the shape, its
  walls, what pushes the liquid), without moving the liquid.
- `Host::gpu` and `Host::take_fed`: the host works out each step's input for the graphics chip and
  leaves its own liquid still. `Fluid::fed`: what a fluid was fed, on the card.
- Goo lab: "Liquid runs on: Processor / Graphics chip".
- Apps change nothing.

## 0.22.0

#20 One engine: the gas can rise any way on the screen, and apps can feed the fluid cell by cell.

- `Effects::lift_way`: which way the gas rises instead of the grid's y (x right, y down), its
  length the share of the lift that way, so an app can hand it gravity from the phone's tilt
  sensor (held up: all of it; lying flat: none). `None` keeps the grid's y.
- `Fluid::feed`: four floats a cell for the next step, read in the app's WGSL with `sim_feed(p)`
  (the liquid on the graphics chip will feed its walls and pushes this way). Apps that feed
  nothing read 0.
- Breaking: `Effects` has a new field. Apps that build it field by field add `lift_way: None` (or
  `..Effects::default()`).

## 0.21.1

#20 One engine: a wide Swirl size makes bigger rolls. The whirl's way round and where it grows come
from the spin averaged over its width, its strength from the cell's own spin: the average alone was
weak wherever swirls of both ways shared the width, so a wide size only weakened the push. Swirl
size goes up to 128 cells. At 1 nothing changes. Apps change nothing (Wall's Vinyl and Goo lab
widen their sliders).

## 0.21.0

#20 One engine: the gas on the graphics card (`engine::gpu`) costs every frame the same, and its
eddies can be wide.

- One step a frame, as long as the time since the last frame (at most 1/20 s). Before, a set rate
  asked for one or two steps a frame; a chip that couldn't keep up ran one on a frame and two on
  the next, and the frame rate waved (Vinyl at High on the phone).
- Breaking: `Step::rate` is gone. Wall drops its gas node's `rate` (and Vinyl its "Steps a
  second"); Goo lab drops its "Steps a second" slider. Nothing else changes for the apps.
- Eddies are kept spinning over whirls up to 64 cells wide (was 16): the spin is averaged once a
  step across x and down y (two small passes), where the force pass read it again round every point
  it looked at (about a hundred reads a cell). At Swirl size 1 nothing changes.

## 0.20.1

#20 One engine: the fluid on the graphics card (`engine::gpu`) runs its passes as compute
dispatches in one compute pass a frame, in place of about 45 render passes a step. On the phone each
render pass cost the processor 25 to 45 ms a frame in all while the graphics chip needed about 5, so
Vinyl stuttered at High. The results are the same to the byte (Vinyl's shots after 1 and 4 seconds
match 0.20.0's), and the API is unchanged. The grids are now storage textures too: the device must
write `Rgba32Float`, `Rg32Float`, `R32Float` and `Rgba16Float` from compute shaders, as WebGPU's
core does. Apps change nothing.

## 0.20.0

#19 Gas effects: the fluid on the graphics card (`engine::gpu`) loses its safety nets and gains
the goo's effects. Only Wall's gas changes; swipely and Oryx don't use it.

- Root fixes in place of the healing: swirl puts back at most the energy drag and the carry's
  smoothing took (it fed itself before), fast gas is traced back in hops of at most a cell, and
  the solver's grids are full floats (half floats overflowed). `sim_sane` and `sim_speed` are
  gone. A test keeps swirl from adding energy.
- Sharper: the flow and the gas are carried with a cubic kept within its neighbours (less blur),
  and the pressure settles by over-relaxed Gauss-Seidel sweeps instead of Jacobi.
- New `engine::gpu::Effects`, given to the new `Fluid::step_with`: Squeeze (the flow can be
  crushed: its pressure rises as it packs and pushes back, solved for the end of the step, so it
  holds at any setting; the gas is as thick as its pressure packs it, read from the pressure
  every step and never added up step by step, so it stays bounded and lets go when the push ends;
  tests check it packs, holds, and stays bounded where a record's jets meet), Grip at walls, Lift (rise), Spread and Spin.
  `Fluid::step` steps with all of them off.
- The grid is the still air: it no longer moves or stretches with what it is round. A solid body
  (`Step::body`: centre and radius, frame by frame) moves through it, pushing the gas aside as it
  slides and grows and dragging it as it spins; the gas it leaves behind stays where it was. The
  step splitting and the grid's own motion are gone (a moving ring smeared, sheared and lost its
  gas, and split steps cost up to 8 times as much while it moved). A test swipes Vinyl's record
  between pages on a still screen grid: its old gas stays put and fades, and the flow settles;
  others check a still solid stirs nothing, a moving one shoves the gas aside, and a spinning one
  drags it round by grip.
- The pressure settles by a multigrid cycle each step (ten sweeps left grid-wide pressure
  unsettled, so the gas breathed and rebounded), gas beside a wall that draws back no longer
  takes the wall's speed, past a ring's outer edge the flow falls off as in open air, and gas
  entering at an open edge comes in empty instead of re-reading the edge cell.
- True speeds on a ring: the flow is kept in design units a second, and its divergence and spin
  count each cell's size, so gas no longer speeds up as it flows out to the ring's bigger cells
  (an outward jet now slows as it spreads, as a real one does). Swirl gives back only what the
  carry's smoothing took, not drag's (the gas's own friction), and never counts a moving solid's
  speed as the gas's.
- Lighter on the phone: the pressure and gas grids hold only the channels they use; a step on
  Vinyl's screen takes 45 graphics-card passes, not 62 (one sweep each way in the pressure cycle,
  coarser grids down to about 8 across, the carried pressure only for a squeezable gas), and a
  late frame runs at most 2 steps instead of 4, so it doesn't make the next one later. The gas's
  status shows the passes a step.
- Every frame steps, its steps spanning exactly the time since the last frame (`Step::rate` is
  now the fewest steps a second): at 120 Hz the gas ran 0 or 1 steps a frame, standing still one
  frame and jumping the next while the record moved every frame. Squeeze stays the same at any
  frame rate. A test checks gas stirred and swiped at no squeeze never packs anywhere.
- A squeezable gas's pressure, held from step to step as a push over a step, is scaled to each
  step's length: with frames coming unevenly (a swipe draws at once), a short step read it many
  times too big and the gas packed without bound and vanished (build 50). A test drives frames
  0.2 ms to 25 ms apart at every squeeze.
- The grid shaders read gives how fast the gas swirls either way round, over each cell and the four
  beside it, in place of its spin: a cell's spin falls to nothing in a thin line wherever the
  swirl turns the other way, and Vinyl's "Glow where fast" drew thin dark lines through the gas.
- Fix: a grid too tall for its rows (at most 1024) kept its cells across and squashed them, so its
  gas no longer lined up with its solid (Goo lab at its finest detail). It now gets fewer cells
  across, square.
- Fix: Spread blurred the gas where each cell is but added it to the gas carried in from
  elsewhere, so the more blur, the more gas, into checkered white blobs. It now blurs the gas
  being carried; a test checks blurred gas never grows.
- `Step` gains `body` (`None` keeps a still solid as before): Wall sets it for Vinyl's record,
  whose gas moves to a still screen grid. To offer the effects Wall calls `step_with`.
- `Effects` gains Viscosity (the flow drags on itself, carried where it came from as Spread is;
  its friction is never put back as swirl) and Swirl size (the eddies swirl keeps spinning are
  this many cells wide, from the spin averaged over that width). New `gpu::cells_across`: the
  liquid's grid rule (cells this big unless that is more than the most cells) for the gas. Tests
  check a thick flow calms sooner without gaining energy, and wider swirls roll the gas into
  bigger whirls.
- Goo lab's Gas scene gets the gas's sliders (with Vinyl's defaults) in Vinyl's sections, named as
  the liquid's where they mean the same (Cell size, Most cells, Swirl size, Steps a second,
  Viscosity, Eddies, Slip, Squeeze, Spread), plus Jet thickness; its disc moves through the
  stage's still air: dragged, and scaled with the scroll wheel. The liquid's Ripple is now named
  Swirl size.

## 0.19.1

Fix: the apps' copy of 0.19.0 didn't build. Its `Cargo.toml` named the graphics-card test
(`tests/gpu_fluid.rs`), which the copy leaves out (`engine/sync.sh` copies `Cargo.toml` and
`src/`), so Cargo refused the whole crate in Oryx and Wall. The test now gates itself on the
`gpu-test` feature, and `tests/sync_copy.rs` checks that a fresh copy reads as a crate. No other
change.

## 0.19.0

#17 Fluid: the engine gets a fluid on the graphics card, `engine::gpu` (feature `gpu`, wgpu 30,
the same as Rune's), moved as is from Wall's gas (oleroma/Wall `core/wall/src/gas.rs`): a
stable-fluids solver in fragment passes over a rectangle or a ring grid round a shape, with the
app's sources written in WGSL. Vinyl's `wall shot` pictures through it are byte-identical to
Wall's own. Goo lab shows it as its Gas scene. `spec/blocks/FLUID.md`: liquid and gas are one
simulation, Liquid and Gas its presets.

- Additive: nothing that swipely or Oryx call changed, and the feature is off for them
  (swipely's library leaves it out). Wall joins `engine/apps.json` (source, `core/engine`).
- Wall must change (its first Engine PR): depend on `engine` with feature `gpu` and hand its gas to `engine::gpu::Fluid`,
  giving Rune's uniform block as binding 0 (`engine::gpu::Step::uniforms`).

## 0.18.0

No crackle on the phone's speaker. A phone speaker can't play below a few hundred Hz; low notes
(such as Soft at note 42, about 92 Hz) stacked by a rapid swipe only overdrove it, and it
crackled, while headphones played them cleanly. `SynthMixer.output` says where the mix plays:
on `Output::PhoneSpeaker` a plain fourth-order high-pass at 300 Hz (`SpeakerCut`) drops what the
speaker can't play. Every note under 300 Hz already plays its own overtones (`Voice`), so the note
is still heard at its pitch, and the speaker's cone moves about a third as far. The cut bends
nothing, so it adds no tone of its own (`tests/speaker_crackle.rs` replays the rapid swipe and
checks this). A near-pure tone under about 600 Hz still came out of the speaker grainy (the
speaker's own distortion), so on the speaker a note under 600 Hz gets a fuller series of its own
overtones (`Voice::SPEAKER_OVERTONES`, up to 1.6 kHz), which carries most of it where the speaker
plays cleanly. `Output::FullRange`, the default, plays the mix as before, bit for bit.

Sounds built from the ground up: `Instrument::Built` plays the partials a `Tone` on the
`Patch` describes (how many, up to 8; tilt, from a near-pure tone to nearly flat; hollow, the
even harmonics away; stretch, from in tune to a bar's or glass's; damping, the high ones dying
first; and the strike's noise). It gets no overtones the voice would add (on any output), so it
sounds as built. Every other instrument plays as before, bit for bit (`tests/built_tone.rs`).

- Android: `GelMixer.output(FULL_RANGE | PHONE_SPEAKER)`, and a note's slots grow from 32 to 38
  (`GelMixer.TONE_*`). Engine API 5: an app built on 0.17 doesn't take a 0.18 engine file pushed
  to it, and the other way round.
- Apps: swipely sets it from where its click stream is routed, and follows headphones coming and
  going. Oryx calls nothing that changed.

## 0.17.1

Style pass (#16, `docs/style-pass.md`): choices are named, and values that travel together go
as one bundle. No behaviour changes: every reference trace, and the sound bank's output over
its whole test run, come out bit for bit as in 0.17.0. Apps need no change: the Android bridge
and the link to engine.dll send the same numbers and names as before, and Oryx calls nothing
that changed.

- Sounds play as `Play::Strike` or `Play::Hold` instead of a true/false "held"; a drone is a voice
  or a tone by name; a state's edge is `Unknown`, `Off` or `On` instead of 0, 1 and 2 (both
  mixers).
- The sound bank hands what it starts (which sound, its source, levels, envelope, delay, random
  number, Strike or Hold) to its synth, grain and tone parts as one bundle instead of seven values.
- A note draws each block's slice (samples, pitch bend, decay start) from one bundle.
- `Slosh::step` and `LinkedSlosh::step` take one `SloshStep` instead of eleven values; the grid
  is an `Option` instead of a has-grid flag.
- Triggers are `Trigger` (Pick … Bubble, or a `State`'s `While`, `Starts`, `Ends`) instead of
  numbers; `Sound::trigger` is `Option<Trigger>`, `bank::Sound::strike` a `Vec<Trigger>`. Stored
  banks keep their trigger names; the app's trigger numbers read as before.
- Instruments are `Instrument` (and a note's `Wave`) instead of numbers; a Synth source's
  `notes` is `Notes::Click` or `Notes::Instrument` instead of the click being instrument -1.
  An instrument number past the list (never sent by the apps) now plays the ratchet in full,
  where it mixed the ratchet's partials with another instrument's decay.

## 0.17.0

The engine plays sound on Android: `GelOut` plays a `GelMixer` through Android's real-time audio
stream (AAudio). The phone's audio thread mixes each block the moment the speaker needs it,
behind a fixed buffer of one mixed block and two of the phone's bursts (6 to 12 ms), so a struck
note is heard after only that buffer. The app keeps feeding the mixer from its own thread: while a stream plays, its calls queue
and the callback takes them before each block, so the audio thread never waits for the app.

- `GelOut.open(mixer, capture)`: low latency, exclusive where the phone allows, stereo float at
  48 kHz; null where the phone gives no such stream (the app keeps its own `AudioTrack`).
- It measures itself: how late the last struck note reaches the speaker (`latencyMs`, from the
  stream's timestamps), how often it ran dry, its modes, burst and buffer, and a block's mixing cost.
- It keeps the last 8 s it played when asked (`capture`), for swipely's "Record sound".
- Engine API 3 (`engine/android/API`): an app built on 0.16 doesn't take a 0.17 engine file pushed to
  it, and the other way round.
- Apps: swipely plays through it when the Rust engine runs, and calls `GelMixer.render` only when
  it has no stream.

## 0.16.1

Code cleanup (#15): the shared code rules applied. No behaviour changes: every reference trace,
golden picture and the full inner state of the liquid, sound, gel body, governor and blocks come
out bit for bit as in 0.16.0. Apps need no change.

- Complexity limits: clippy fails any function over 100 lines or past complexity 20
  (`clippy.toml`, each crate's `[lints.clippy]`). The generated shader code is exempt.
- Every function past them split into named parts: the liquid's step, flow, surface, ink and
  shed light; squeeze; the gel body's step; the governor's frame; the pushes; the surface slosh;
  the host's uniforms; reading a blocks recipe; a voice's start and render; the bank mixer's play
  and render; the sound sources; the default bank (one function per sound); the Android
  bridge's call table; and the long reference tests, in Rust and the Java bridge's.
- `fluid.rs` and `sound.rs` are folders now, one file per part (`fluid/`: step, flow, sparkles,
  surface, ink; `sound/`: voice, wobble, room, goo_bank, mixer). Paths in the API are unchanged.

## 0.16.0

App profiles: each app's goo defaults set in Goo lab and shipped in the engine. Additive.

- `host::profile`: one profile per app (`host/profiles/<app>.json`, the settings list's names),
  each app's own settings read from it in its own names and units (`keys`, `app_value`;
  `from_app` the other way), and `link::profile`, the profile of the engine in use: a newer
  engine file brings newer defaults with no app build. `settings::LAB_ONLY` names Goo lab's
  own controls, which no profile holds.
- Oryx's profile is Oryx's look and liquid today (a test in oryx-win holds them equal); its grid,
  gel body and frame rates stay its own. Swipely's profile is swipely's Settings → Goo and Lamp
  defaults today (a test holds them equal); its gel body, dot and each item's own look stay its own.
- Android bridge: `oleroma.engine.Profile` (`use("swipely")`, `get(key, fallback)`, `on`,
  `reload`), the app's own settings from the engine in use. A new call, so `engine/android/API`
  is 2: an engine file pushed before this release isn't taken by an app built on it.
- Goo lab: Lab, Oryx and Swipely tabs. An app tab shows its goo in its shape with its profile,
  marks what's changed from the saved profile (•) and what the app on this PC set itself
  ("app: …", Oryx's config.json), and saves the tab as the app's defaults (the profile file in
  this repository), reverts it, or takes the app's own settings.

## 0.15.0

The pushes in the engine file. Additive (`pack::API` stays 1): an app built on 0.15.0 takes later
changes to how the liquid is pushed with a new engine.dll or phone library, no app build.

- `link::LinkedPushes`: `engine::pushes` (the box's motion as felt, a switch's kick, a typed
  character's push, the open burst, the stir) and its surface liquid, run inside a loaded engine
  file as a new kind, "surface", or built in when none is loaded. The same numbers either way
  (a test runs both). `pack` reads and writes `pushes::Feel` and `pushes::Finger`.
- `engine::host`, the host part: what Goo lab did around the engine, for every app. The one
  settings list (`host::settings`, moved from the playground), the liquid in a rounded shape on
  a fixed clock, text held shallow, the pushes (through `LinkedPushes`, and the liquid through
  `link::Fluid`, so both follow a loaded engine file), the look's five maps and its uniforms.
  Goo lab and the playground now run on it, with the same picture to the bit (a scripted session
  of drags, pours, a stream, switches and typing hashes the same before and after).
- `LinkedPushes::switches` counts a switch or kick at once, not at the next step (as `Pushes`).
- Oryx moves onto it (its next Engine PR): its own copy of the pushes goes, and its surface liquid
  is now stepped with one ripple as its unit, as swipely's and Goo lab's (it used twice the
  radius before), so Oryx's surface sloshing may look a little different.

## 0.14.0

One grid. A shape's grid cells are now exactly as big as Liquid detail asks (the dot's own at the
same detail), instead of the nearest of a few fixed sizes √2 apart; Most cells still coarsens them,
now a little at a time. An app at the dot's 40 cells (Oryx, swipely) gets the same grid as before
unless Most cells caps it, where the grid is now as fine as the cap allows instead of one √2 step
coarser. A shape's grid may take up to 208 cells across the dot's span (`MAX_N_SHAPE`, 40 a
ripple; the dot itself stays at 80).

- Goo lab: the grid first. Grid group: Cell size (px), Most cells (the cost limit: a bigger shape
  gets bigger cells, its ripples with them) and Ripple, in cells (Oryx's and swipely's 7.7; up to 40, past 15 untested).
  Detail, Ripple size and Full detail up to are gone. The stats show the grid, the cell and the
  ripple in px, and say when the shape caps the ripple. A settings search box.

## 0.13.0

The look in WGSL, for WebGPU, and the playground: the engine in a web page. Additive: the apps' AGSL,
HLSL and Rust look are unchanged.

- The shader generator writes `look/goo.wgsl` too (`engine/shader/gen/src/wgsl.rs`): WGSL's stricter
  rules handled in the generator (a number given for a vector is made one, `?:` is `select`,
  parameters copied into locals), the uniforms in one block `U`, each a `vec4f`; the host gives the
  host functions, optional ones too (as HLSL's). `look::WGSL`, and
  `look::wgsl_uniforms()` (their order). Checked on a graphics card against the look's Rust: worst
  channel 1 of 255.
- `playground/`: the liquid in a circle, rounded square or pill that the mouse drags (sloshing as
  Oryx's window does, springing back with a switch's kick when let go), a right-button stream of ink,
  text typed in the shape held shallow (Shallows, and `shoalAt` to the pixel),
  every setting and the liquid and look knobs on sliders, copy as tune.json (see `playground/README.md`). Its own crate, not sent to the
  apps.
- Fix: the liquid's colour no longer drains away (Oryx's colour loss, also seen in Goo lab: the
  liquid kept moving and only Reset brought the colour back). A refit (the shape or window
  changing size) carried the water's depth over to the new grid but not the depth the ink was
  last measured against, so with text's shallows each refit scaled the ink by the wrong amount;
  it now carries both (`playground/tests/colour_loss.rs`). Apps change nothing.
- Sparkles turn off the shallows as off a wall: where the water over a letter is thinner than
  `shallows::FLAKE_DEPTH` (0.7 of full depth) a sparkle can't pass, and one the floor rises under
  slides off (`Shallows::keep_out`). Only with shallows on (Oryx's text, Goo lab's text): swipely,
  which has none, is unchanged. At Shallows 0.7 and above sparkles still pass over.
- `pushes`: what an app does to its liquid (the shape moving, a finger, a tab switch, a typed
  character, a burst, being kept stirred) turned into the liquid's and the surface liquid's input,
  in one unit at the app's side (px and seconds) and one surface size (a ripple) inside: `Pushes`,
  `Feel`, `Finger`, `Body`, `Pushes::measured`. Goo lab uses it; Oryx and swipely next. Additive.
- `lab/` (Goo lab): the same liquid in a native desktop window (Rune UI) with sliders, installable
  on Windows. Not sent to the apps either.

## 0.12.0

Engine reload: the engine can run as a file of its own next to an app, swapped with no app build. Additive: an app that loads no file runs its built-in engine exactly as before.

- `pack`: values by name packed into bytes (`Pack`, `read`, `Val`, `Fields` for the liquid's input, output, look, motion, physics, slosh and grid). The app and an engine file may come from different engine versions: new names get their defaults, unknown ones are ignored. `pack::API` (1) changes only if the format itself does.
- `link`: the table an engine file exports (`Api`, `api()`), `Link`, `install`, `current`, `status`; `Fluid` and `LinkedSlosh` (the liquid and surface liquid, built in or in the file, starting again from calm on a swap and falling back to the built-in engine if the file fails a call); `look_hlsl` (the look of the engine in use). `tune::watched`.
- `engine/dll`: `engine.dll`, exporting `engine_api`. `engine/dev.sh oryx-win|swipely`: builds only the engine on the PC and hands it to the running app.
- Android: `Engine.useEngineFile(pushed, privateDir, appUpdatedAt)`, `Engine.source()`, `Engine.fromFile()`, `Engine.API`; the look comes from the library that runs. `engine/android/API` holds the bridge's number and fingerprint, kept true by a test.
- Apps must change nothing for this release; to use it, oryx-win switches its liquid to `link::Fluid`/`LinkedSlosh` and loads the file, and swipely calls `Engine.useEngineFile` and restarts on `EngineSwap`.

## 0.11.0

Shallows from shapes: the app can give what lies on the liquid as rounded boxes (a fast SDF) instead of drawing a cover image, so its edges are exact at any grid size, joined by a smooth min, and the look can draw their edge to the pixel. Additive: `marks` defaults to none, and everything else is as before.

- `shallows::Marks` (`shapes`, `blend`: a smooth min joining them, `sd`, `cover`), `smooth_min` and `Placed` (a `Shape` at a point), re-exported in `fluid`; `Shallows::rise_with` (floor and marks).
- `FluidInput::marks`.
- The height map's alpha is 255 less each cell's shallows cover while there are any (255 otherwise, as before).
- The look: `shoal` (optional uniform) and `shoalAt(p)` (optional host function, new to the generator: `@host optional float ...`, which `goo.agsl` defines as 0): the shallows' edge drawn to the pixel from the app's shapes. Left out, the look is as before.
- Spec: `spec/fluid/DOMAIN.md` ("Shallows", Marks); tests `shallows`.

## 0.10.0

Live tuning: the hidden numbers behind the goo's physics, liquid, look and sound change while an app runs, from a JSON file, with no build. Additive: until a tune file sets a knob it keeps its built-in value, so nothing changes for an app that doesn't tune, and every reference scene still matches.

- `tune`: `KNOBS` (31 knobs, each with its part, name, built-in value, range and plain description), `get`, `watch(path)` (a thread looks at the file about twice a second; a broken file keeps the last good values), `generation` (apps poll it once a frame and apply their settings again when it moves), `status` (one line for a debug box), `knobs_json` (written next to the file as `tune-knobs.json` when watching starts and again after each change of the file, with the values now and a `status` line, so a check needs no screen).
- Tune file: `{ "physics": { "ring_hz": 6 }, "liquid": { "wall_grip": 8 }, "look": {...}, "sound": {...} }`, only the knobs it changes. Values outside a knob's range are held inside it and reported.
- Android: `oleroma.engine.Tune` (`watch`, `generation`, `status`).
- The shader's own look numbers aren't knobs yet: they come with shader reloading.

## 0.9.0

Shallows: what lies on a shape's liquid (oryx-win's letters, tab icon and label) makes the water under it thin, and putting something on the liquid stirs it. Additive: off by default (`shallow` 1), and with it off every output is as before; every swipely reference scene still matches bit for bit.

- `blocks::push::shallows` (re-exported in `fluid`): `Floor` (the cover the app draws) and the Shallows pusher (`rise`, `lift`, `block`, `drag`, `hold`). The flow goes round a shallow, or partly over it the deeper it is.
- `FluidInput::floor`, `shallow` (1 off .. 0 thinnest), `shallow_drag`, `shallow_soft`, `shallow_rise`.
- `FluidCore::depth_at(x, y)`: the liquid's depth at a point.
- Spec: `spec/fluid/DOMAIN.md` ("Shallows"); tests `shallows`.

## 0.8.0

The liquid in a shape (oryx-win's frame) moves as real liquid when its box moves, and fast swirls stay smooth. Additive: every new setting defaults to the old behaviour, and every swipely reference scene still matches bit for bit.

- `FluidLook::soft_edges` (0..1) and `jm::soft_limit`: the flow map, the surface's dimples and tilt, and the depth ease into their limits instead of pinning there in flat, hard-edged patches. 0 is today's look.
- `FluidInput::move_slosh` (0..3; 1 is the box's own motion as felt, more slops harder): real sloshing. The liquid lags its box's speeding up (each tick a 60th of a second of it, eased into a most and slowing as the liquid runs fast), piles up against the back wall and rolls back as a wave; with it a wall moving in on a resize pushes the liquid at its own speed, like a piston.
- `FluidInput::move_swirls` (0..1, default 1): the random swirls everywhere that rush one way, now an amount.
- A shape's random swirls start at points that wander all over it (and turn now and then) instead of at fixed places, so they never repeat a pattern. A dot's are as before.
- The look's `mapSmooth` (an optional uniform: an app may leave it out, 0): the flow and height maps read through a cubic B-spline instead of straight between cells, so the grid's cells never show in the light on the liquid. oryx-win turns it on; swipely, leaving it out, draws as before. The shader generator takes `@host optional uniform float` lines for it.
- `FluidInput::swirl_burst`: one burst of those swirls in a step (oryx-win: when its panel opens).
- Spec: `spec/fluid/DOMAIN.md` ("The box moving", "Edge softness"); tests `fluid_slosh`, `soft_edges`.

## 0.7.0

The goo's look as one shader source for both apps (`engine/shader/goo.look`, spec `spec/look/SPEC.md`), so swipely and oryx-win draw the same picture. Additive: nothing an app calls changes; an app takes the look when it changes its shader to splice it in.

- `engine/shader/gen`: makes the look into AGSL, HLSL and Rust (`engine/rust/src/look/`), checking every name.
- `look`: `AGSL`, `HLSL`, `splice` (puts the look in at an app shader's `// @look` line), `goo::Goo` (the look in Rust, over what the app gives it) and `rt` (the shader languages' vectors and built-ins).
- Android: `oleroma.engine.GooLook` (`agsl`, `splice`); the AGSL ships in engine.aar's jar. Checked by `LookReference` in the host tests.
- Golden pictures (`spec/look/*.png`): eleven scenes on a round dot, which the phone's and the PC's shaders must match to within 2 of 255.
- One look change from swipely's shader, as oryx-win already has it: Flow glow and Flow clearness read the flow a fixed distance apart (swipely's own cell, 0.13 radii) on any grid, so they look alike at every Liquid detail; at swipely's 40 cells nothing changes.

## 0.6.0

The engine as building blocks (`engine/BLOCKS.md`): shapes, stuff, pushers and outputs that snap together, so new effects pick blocks instead of needing a new engine. Additive: everything an app calls is unchanged, and every swipely reference scene still matches bit for bit (the liquid now runs on the blocks).

- `blocks::grid`: Shape. `Grid` (cells, wall mask, cell centres, `near_range`, `fill_walls`), `sample`, and `Domain` (still re-exported as `fluid::Domain`).
- `blocks::field`: Stuff. `Liquid` (flow, pressure, curl), `Depth`, `Ink`, `Sparkles`.
- `blocks::push`: Pushers, one per file: `splat` (`poke`, `twirl`, `dab`), `drift`, `tiles`, `rim`, `swirl_keeper`, `grip`, `squeeze`, `carry` (the flow, and any amount with `carry_scalar`), `pile` (`weigh`, `settle`, `heap`), `calm`, `sparkle` (`ride`).
- `blocks::look`: Outputs. `readings` (swirl, squeeze, total, top) and `picture` (the flow picture).
- `blocks::sim`: recipes as JSON (`Sim::from_json`, spec `spec/blocks/RECIPES.md`): an SDF shape (box, circle), named fields, and blocks in any order, plus three new ones (`spread`, `fade`, `buoyancy`). Recipes carry `dims` (2 for now).
- `blocks::sim::BLOCKS`: every block's settings (name, unit, range, default), written as `spec/blocks/blocks.json` (`blocks_json`) for editors; recipes are clamped to it.
- Wires (`blocks::sim::Wire`, `Reading`): a reading (speed, swirl, squeeze, a field's total or top) drives any block's setting, with sound v2's driver model (`bank::Drive`: amount, from, to).
- `blocks::shape`: the dot's own shape (`DotShape`: head, lobes, icon mask, round-cone parts) and the recipes' `Shape`; `push::walls` (Carried by walls).

## 0.5.0

Sound bank v2 (`engine/spec/sound/SLOTS.md`): each sound is a source, an envelope and fixed slots the sim's drivers plug into. Additive: v1's `SynthMixer` and everything an app calls are unchanged, and every swipely reference scene still matches bit for bit.

- `bank`: the model (`Bank`, `Sound`, `Source`, `Env`, `Hold`, `Drive`), read from and written to JSON (`Bank::from_json`, `to_json`), so both apps read the same presets. A v1 bank (`SoundBank.toJson`) is carried over as it is read (`bank::carry`): its sounds play to the sample as v1's.
- `bank::mixer::BankMixer`: plays a bank. Fed as `SynthMixer` is, plus `modes` (the gel body's, `GelBody::modes`), `menu` (pick, open, run) and `click` (the click's notes, played as the bank's click sound).
- Four sources: Synth (v1's instruments, and the click), Body modes, Liquid noise (with bubbles), Particles (Hann grains, capped per second).
- Never crackles: every level, pitch and filter moves sample by sample, gates open and close over at least 5 ms, nothing above 11 kHz. Fuzzed over random banks of every source and slot (`tests/bank_v2.rs`: no clicks, clipping, DC or content above 12.5 kHz).
- Presets rebuilt around the new sources (`Bank::presets`, spec `v2/presets.json`): the gel's modes ring on the snap, hum while it wobbles, thump on landing and plop on the rim; the liquid hisses, bubbles and splashes with its eddies and shear; flakes sparkle as grains; the click keeps Olex's v1 effects.
- Android: `oleroma.engine.GelBank` (bank JSON in, `carry`, `normal` and `presets` for the editor, `modes(GelBody)`), checked by `BankReference` in the host tests.
- `sound::fx::reading`, `strike_by`, `live_by`, `sound::main_decay_ms` and `Voice::top_hz` are public for it; `fx::strike` and `fx::live` give the same numbers as before.

## 0.4.0

The liquid fills any shape, not only the dot. Additive: the dot and everything an app calls are unchanged, and every swipely reference scene still matches bit for bit.

- `fluid::Domain`: a shape as a signed distance (`Domain::polygon` makes one from an outline), given as `FluidInput::domain`. Ink pours, and the body's push and the core flow are read, at `FluidInput::pour_x`, `pour_y`.
- Its grid grows with the shape at the dot's cell size (Liquid detail), and its cells coarsen past `FluidInput::most_cells` (40,000 by default). Sparkles keep the dot's density over the area.
- New outputs say the grid's size: `cells_x`, `cells_y`, `reach_x`, `reach_y`, and the glints' `glint_cols`, `glint_rows`, `glint_cell`.
- `material::LiquidPhysics`: swipely's `LiquidPhysics` (the liquid's settings to its motion), so an app gets the same motion from the same settings. Spec: `engine/spec/material`.
- A shape that changes keeps its liquid where it was: `FluidInput::shift_x`, `shift_y` say where the new shape's middle is in the old one's, and its walls that moved push the liquid by them or draw it after them.
- A shape's liquid wanders all through it as the dot's does (the dot's drift in each dot-sized tile), never still.
- A shape's cells come in fixed levels round the dot's 40, each twice the last's area (80, 56, 40, 28 …): it takes the finest level no finer than Liquid detail that keeps under Most cells, so it only ever runs on a few grids, each tested (`tests/fluid_resolution.rs`).
- A shape's look reads the flow at the dot's own cell spacing on any grid (its surface's swirl, smoothing and slope, and the peak speed its calming follows), so a finer or coarser grid keeps its character: from 32 to 80 cells it moves and calms within about 20 % of 40 cells (`tests/fluid_resolution.rs`). The dot reads its own cells, as before.
- A shape feels a move all through it: the dot's push and eddies in each dot-sized tile of the shape, instead of round its middle.
- `click`: swipely's click maker (`ClickTuning`, `RatchetSynth.fill`, `SoundFx`, `Melodies`, and the sound parts of `ClickSound`), so an app turns a click's settings into the notes `SynthMixer` plays. Spec and reference cases: `engine/spec/click`.
- The governor changes only the frame rate, down to 24 fps; the liquid steps at its own rate, so it looks the same at any frame rate. Its one change to fidelity is a brake, last on the ladder: the grid one level coarser (levels 80, 56, 40, 28, `CELLS`), and it sticks for the governor's life while the frame rate climbs back. It no longer lowers the liquid's rate, sparkles or rim lobes (`MIN_LIQUID_HZ`, `MIN_SPARKLES`, `MIN_RIM_LOBES` are deprecated). Apps pick the grid once at launch with `governor::pick_cells`, from a few timed steps of their own liquid. Spec and cases: `engine/spec/governor`.
- A shape's ink moves every other step, by both steps' time at once (`INK_EVERY`): it drifts slowly, so it looks the same, and a step costs about a fifth less. Its calming peak is rounded only where the liquid is fastest. The dot's ink is unchanged.
- Spec: `engine/spec/fluid/DOMAIN.md`. Rust only for now: the Android bridge gets it when swipely needs a shape.

## 0.3.0

The frame-time governor, new: it keeps the frame rate up by lowering fidelity to what the device manages right now, and raising it again when there is room. Additive: nothing an app calls changed.

- Modes: battery 30 fps, normal (Balanced) 60 up to the screen's rate, performance (Smooth) 120, custom its own cap; never below 24 fps.
- One ladder from the user's settings down: the frame rate above what the mode keeps, then fidelity, liquid grid first (cells, liquid rate, sparkles, rim lobes), then the frame rate down to 24.
- Down fast (3 frames over budget), up slowly (1 s of room, longer after a bounce), learning what each step costs.
- Rust `engine::governor`, Android `oleroma.engine.GelGovernor`; spec and reference scenes in `engine/spec/governor`. A fixed governor stays at the settings, so bit-exact runs are untouched.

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
