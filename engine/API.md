# The engine's API

What an app calls to run the engine's liquid and draw it. Everything here lives in one place,
`engine::host` (`rust/src/host/`), and every app reaches it the same way: Rust apps call it
directly, Android apps through `oleroma.engine.GelChip`, which is a thin wrapper over the same calls.
An app never builds the liquid's input, works out uniforms or keeps its own copy of a setting's
meaning: it hands the engine what happened (a finger, a move, a key typed, text drawn) and draws
what comes back.

Where an app still goes around this door today, the [Divergences](#divergences) table at the end
says what, why, and whether it has to.

As of engine 0.83.1. Each part names the code it describes; the code's own comments
are the fine print.

## Who uses it

| App | How | Liquid runs on |
|---|---|---|
| Oryx (Rune, `oleroma/oryx-win` `rune/`) | `Host` in Rust, wrapped by `EngineGoo` (`src/liquid.rs`) | graphics chip (`rune/src/chip.rs`, to move to `Host::run_chip`) |
| Swipely (Android) | `oleroma.engine.GelChip` (`engine/android/src/chip.rs`, which holds a `Host`) | graphics chip, run by `Host::run_chip`, drawn by the engine onto the app's `Surface` |
| Wall (Android, Rune) | not yet: drives `engine::gpu::Fluid` (the gas) itself | graphics chip |
| Goo lab (`engine/playground`) | `Host` and `gas::Gases` in WebAssembly | WebGPU |

## Guide: one frame

```rust
use engine::host::{Host, Shape, Shown, profile, settings};

// Once.
let mut host = Host::default();
host.use_device(&device);                          // the liquid runs on this graphics chip
if let Some(v) = profile::values("oryx-win") {     // the app's defaults
    host.set_vals(&v);
}
host.dpr = 1.25;                                   // device px a CSS px
let shape = Shape { cx: 0.0, cy: 0.0, hx: 340.0, hy: 28.0, rc: 28.0 };

// When the user moves a slider (any setting, by its engine name).
host.set("nu", 0.5);

// When something happens (any of these, as it happens).
host.moved(dx, dy);                  // the window or dot moved on the screen
host.typed(caret, true);             // a character typed at the caret
host.pour_from(&shape, at, 1, None); // bucket 1 pours in at `at`
host.set_text(w, h, &cover);         // the text under the liquid changed (its zone follows)

// Every frame.
for _ in 0..host.due(frame_seconds) {
    host.step(host.step_len(), &shape, finger);
}
host.run_chip(&queue);               // the chip runs every step taken
host.shape_dome(&shape);             // the dome over the shape, made anew when its proportions change
host.uniforms(&names, &shape, &Shown { x, y, pointer }, &mut uniforms);
// Draw: bind the chip's maps (`host.chip().unwrap().liquid().maps()`) and the text map
// (`host.maps[4]`) and the dome's (`host.maps[5]`), set `uniforms`, run the look's shader.
```

Swipely does the same through one call a frame: `GelChip.frame(nowNs, x, y, r, fx, fy, pressed,
density)` steps, feeds the chip and draws. `set`, `values`, `pour` and `settings` are the
calls above under the same names.

## Reference

Units: CSS px (Android: dp), `Host::dpr` device px each. A point is given from the shape's middle.
Colours are argb `i32` (`host::argb`, `host::hsv`).

### Making it

| Call | What it does |
|---|---|
| `Host::default()` | A liquid with every setting at its default, no text, no shape yet. |
| `host.use_device(&device)` | The liquid runs on that graphics chip (made there now, unless it already is). Sets `host.gpu`: a step then only works out its input. Without a chip it runs on the processor (tests, reference scenes). |
| `host.dpr`, `host.back` | Device px a CSS px; what's behind the shape (sRGB), which the look blends the thin edge into. |
| `host.reset()` | The liquid anew; settings and text kept. |
| `profile::values(app)` | The app's defaults (`host/profiles/<app>.json`). An untouched setting follows these, so a new engine brings new defaults. |

### Settings

One list for every app: `settings::SETTINGS`, in order. Each `Setting` has `group`, `name` (the
key every call uses), `label`, `default`, `min`, `max`, `step` and `about` (the help text). An app
shows the groups in this order with these labels; only the values differ (each app's profile).

Groups, in order: Liquid, Rise, Solid, Sparkles, Base liquid, Bucket 1…8, Pouring, Glow, Body,
Skin, Light, Shape, Gel body, Moving, Surface, Text, Shallows, Performance.

| Call | What it does |
|---|---|
| `host.set(name, v)` | Sets one setting; false when there's no such name. |
| `host.get(S::NU)` | Reads one (by its `S` id). `host.vals` holds them all in list order. |
| `host.set_vals(&vals)` | Every setting at once, as an app's settings page saved them. Notices a bucket taken away and turns its liquid back into base liquid. |
| `settings::json_with(&defaults)` | The whole list as JSON with the app's defaults: what an app builds its settings page from (`GelChip.settings(app)` on Android). |
| `settings::shown(i, &vals)` | Whether setting `i` is shown now (a bucket past the count, a part switched off). |
| `rows::Slider::of(setting)`: `stops`, `stop(v)`, `value(k)`, `text(v)` (`Setting::slider`, Android `GelSlider`) | A setting's slider and the number beside it, for the app's own settings too. |
| `rows::COLOURS`, `Colour::{of, set}` (`Values::{colour, set_colour}`, Android `GelColour`) | The settings that are one colour together, as ARGB: shown as one row. `settings_json` names a setting's under `colour`. |
| `settings::lab_only(name)` | The test tools' own controls (the playground's), not shown in apps. |
| `settings::FeatureSize::saved(get)`, `.carry(get, cell, shape, vals)` | The Feature size an app saved (before 0.54.0), turned into the settings that do its work now, at the Cell size it was used with. |
| `settings::IN_CELLS` | The settings counted in cells of the grid: Finger width, Pour width, Snap swirl size. |
| `settings::log_scale(name)` | Its slider runs over the logarithm (Viscosity, Wave speed). |
| `host.buckets()`, `add_bucket()`, `remove_bucket(k)` | How many liquids there are, one more, one taken away (its liquid turns back into base liquid). |

### Shape and zones

| Call | What it does |
|---|---|
| `Shape { cx, cy, hx, hy, rc }` | The rounded box the liquid is in: middle, half width and height, corner radius. Passed to each step. |
| `host.set_outline(Some(&points))` | The shape is the app's own outline (Oryx's tab and input as one), clockwise from the middle; `None` the box again. |
| `host.shifted(dx, dy)` | The shape's frame moved round the liquid without the liquid feeling it (a window resized). |
| `host.set_text(w, h, &cover)` | **Live zone.** The text as the app drew it, device px of cover (0..255), centred on the shape. The water over it is held shallow in its zone: Host lays a floor under it for the liquid and the look draws the dip to the pixel. The zone is made again when the text changes. Oryx calls this as the user types. |
| `host.set_text_parts(&parts)` | Parts of that picture that keep a zone of their own: an icon (`circle: true`, the circle round its box) or a label (its letters), each out to Shallows › Margin as the text is (one margin for all). |
| `host.set_icon_mask(id, size, alpha)`, `host.set_icons(&icons)` | **Fixed zones.** Icons lying on the liquid (`Icon { x, y, r, mask }`, device px), each zoned in its own picture's outline (`alpha`, 0..1, `size`² spots), worked out once and kept. Swipely's icons. |
| `host.lay_icons(&mut input, px_per_dp)`, `host.dip()` | Lays the icons' dip under the input as its floor (worked out again only when the icons or the settings change) and gives it as a picture (`Dip`: spots, spacing, `shoal`, `version`) for the look to draw at every pixel. |
| `host.shallow_now()`, `host.dip_shoal()` | The shallows' depth now and the icons' dip's `shoal` now: from none at the liquid's start to Shallows › Depth over Rise time, then held. The host uses them itself (the floor, the look's `shoal`); an app that draws the icons' dip itself reads `dip_shoal` every frame. |
| `host.zone()`, `host.zones_made` | Makes the zone now (steps do it when needed); the count goes up each time, so an app knows the text map is new. |
| `host.maps[4]` | The text map: cover in RGB, the zone in alpha (the look's `shoalAt`). |
| `sdf::shoal(depth)`, `sdf::eased(d, ease, spot)` | How deep the dip is (Shallows › Depth) and its soft edge: the same maths for Oryx's text and Swipely's icons. |

How the zone is shaped is all settings (Shallows › Depth, Merge, Margin, Depth slope), so it's the
same in every app.

### Inputs: what moves the liquid

| Call | What it does |
|---|---|
| `step(.., finger)` | A finger or pointer on the liquid (one beside it pushes nothing): where (from the middle), its speed (px/s), and an extra push along it. |
| `moved(dx, dy)` | The shape moved on the screen; the liquid is carried and sloshes. `lag()` says how far the shown shape is from where the liquid feels it. |
| `placed(at, size)` | Instead of `moved`, for a window: where the shape is on the screen now, each frame. What of it was a move the liquid feels; a resize or a jump of the box it doesn't. |
| `kick(way)` | Thrown along a unit vector, as hard as Moving › Shake. |
| `switched(forward)` | A tab switch: thrown sideways and landing. `switches()` counts them. |
| `typed(at, added)` | A character typed (or deleted) at the caret: pushes out and up (or back in). |
| `stir(level)` | Kept stirred at 0..1 until the next step (Oryx while an answer is written). |
| `burst()` | One burst of swirls all through (a launcher opening). |
| `pour_from(&shape, at, k, hue)` | Bucket `k` pours in at `at` from the next step; `hue` 0..1 for a bucket with Random colours. |
| `pour(&shape, at, argb)` | The base liquid pours in, in colour `argb`. `ink()` is the colour the next pour takes. |

### Clock

The liquid steps on a fixed clock so it looks and moves the same at any frame rate.

| Call | What it does |
|---|---|
| `host.due(dt)` | `dt` seconds went by: how many steps to take now. On the chip, one step a frame as long as the frame (split in equal parts past 1/50 s), or, with fewer Liquid steps than frames, one on the frame nearest to when it falls due; on the processor, 120 a second, at most 4 at once. |
| `host.step_len()` | Each step's length, s. |
| `host.step(dt, &shape, finger)` | One step: works out everything that pushes the liquid and its input. |
| `host.advance(dt, &shape)` | `due` and `step` together, no finger. True when it stepped. |
| `host.steps` | Steps so far. |

### The liquid on the graphics chip

| Call | What it does |
|---|---|
| `Chip::new(&device)`, `chip.warm(&queue)` | The liquid on a graphics device; `warm` compiles its passes by one still step, so it can be made ahead on a thread of its own (Swipely does, so no swipe waits). |
| `host.attach_chip(chip)`, `host.use_device(&device)` | Hands the host its chip (`use_device` makes one when the host has none on that device). |
| `host.run_chip(&queue)` | Once a frame, after the steps: runs every step taken since the last call on the chip, oldest first. How many. |
| `host.chip()` | The chip: `liquid().maps()` (flow, ink, height, glints, for the look), `.grid()`, `.cell()`, `.status()`, `.rests()` (the last step was left out: the liquid is at rest and nothing new is asked of it, so its maps are as they were and needn't be drawn again), and `error()`, the first error a step gave. |
| `host.read_back(true)` | From now on `run_chip` reads the last step back into `host.out()`: what the liquid did (flow, push, swirl, kinetic, curl, its maps), for an app's sound, haptics or push-back. A step late, so nothing waits. Off by default. |
| `host.run_chip_input(&queue, &input, px_per_dp)` | One step of an app's own input on the chip, read back the same way (Swipely's dot builds its input itself, in device px). |
| `chip.run(&queue, &fed, &layer, Some(&mut out))` + `host.take_out(out)` | For an app whose host works on another thread than its graphics device (Oryx: the goo's thread and the frame's): the frame runs the host's `take_fed()` steps of its `layer()` on its own `Chip` and reads the last back into `out`; the host's thread takes it, as `run_chip` with read-back would. |
| `host.detach_chip()` | The device is going away; the next chip starts its liquid anew. |
| `host.layer()` | The liquid in real units (Viscosity, Flow index, Layer depth, Compressible, Wave speed, Rise, Grip, Spin), as the chip steps it. |
| `host.take_fed()`, `Liquid::step` | What `run_chip` does inside; an app needn't call them. |

### Outputs: what the app draws

| Call | What it does |
|---|---|
| `host.uniforms(&names, &shape, &shown, &mut out)` | The look's uniforms, four floats each, in the order of `names` (any shader's: `look::wgsl_uniforms` for WGSL), then the dot's block, its grid the chip's own once it has drawn. `Shown` is where the shape is drawn and the pointer, if any. |
| `host.maps` | On the processor: flow, dye, surface, sparkles (`make_maps` makes them); on both: the text map, `maps[4]`, and the shape's dome, `maps[5]`. |
| `host.shape_dome(&shape)`, `look::dome` | The dome over a shape, which the look lights (its `domeHeight` and `domeDepth` read the map): a membrane held at the outline, smooth over any shape. `shape_dome` for the host's rounded box, `dome::map` for any outline from its distances; made once a shape, a few milliseconds. |
| `host.out()`, `host.slosh()` | What the liquid measured last step (for sound and the app's own reactions); the surface motion. |
| `host.skin_glow()`, `host.body()`, `host.dye()`, `host.film()` | The skin's glow, the water's colour and dye, and the film under it (its colour, and how solid it is), as the settings make them. The look takes the film as its uniform `film`; an app with a shader of its own asks for it by that name (Swipely: `GelFluid.look(vals, …, "film")`), and one that doesn't draws none. The thin film's colours (Thin film › Film light) are the uniforms `iri` and `iriV`, asked for the same way. |
| `host.liquid_block(&shape)` | The rest of what the liquid is drawn by, for `liquidAt` (`look::liquid_wgsl`): skin glow, colour and dye, glow colour, how stirred it is. |
| `look::WGSL` (and `goo.agsl`, `goo.hlsl`) | The look's shader, one source (`shader/goo.look`) for every app. |

### The liquid through `engine::link`

For an app whose engine can be swapped while it runs (Oryx). What happens to the liquid is told to
`link::liquid::Liquid`, `advance` moves it on, and `shot()` is how it is then.

```rust
// Once for each engine in use (`tools::look().generation`).
let look = tools::look();
let code = look.splice_liquid(MY_SHADER);          // it calls liquidAt(p), and binds nothing for it
let mut goo = Goo::new(&device, &queue, &look)?;   // its layouts: groups 1 and 2 (`goo::GROUPS`)

// Every frame.
liquid.frame(work_ms, gap_ms);
liquid.advance(Some(seconds));
goo.show(&queue, &mut encoder, liquid.shot(), &Frame { size, half, outline })?;
goo.bind(&mut pass);                               // then draw over the shape's box
// Draw again in 1 / liquid.shot().plan.draw_fps seconds.
```

| Call | What it does |
|---|---|
| `liquidAt(p)` (in the shader) | The liquid at `p`, px from the top left of the shape's box, lit and coloured as the settings say: premultiplied sRGB, clear outside. |
| `edgeAt(p)`, `depthAt(p, soft)` | How far inside the outline `p` is, px (below 0 outside); the same from 0 up with its creases rounded over `soft` px. |
| `shoalAt(p)`, `stirAt(p)` | How much of the text's zone lies there, 0 to 1; how stirred the liquid is there (0 still, around 1 churning). |
| `Seen::stir`, `Seen::rim` | How stirred it is as a whole; what it does to the body round it, for `Trail::push_rim`. |
| `liquid.pour(at, rgb)`, `pour_new(at)` | Pours in a colour; with none, in a new one each time. |
| `liquid.frame(work_ms, gap_ms)`, `Shot::plan` | The liquid's own governor: what a frame may spend, `draw_fps` to draw at now, and bigger cells when slow. |
| `trail.step(&Stride)`, `Pose` | The tab's trail: any item number, any clock; `head_by` and `tail_by` from the item it goes to, `bend(outline)` to bend its outline as the rim wobbles (`rim_at(angle)` for a round one). |
| `tools::restore(app, &saved)` | Saved settings as the engine in use has them: run with `vals`; save `became` and forget `gone`. |
| `link::refuse(generation, why)` | The app's shader doesn't compile with that engine's look, or `Goo` refused it: back to the built-in engine. |

### Performance

The engine keeps the frame rate up itself. The app hands in what only the operating system knows
(the power mode and the screen's rate) and each frame's time; it draws at the rate the host gives.

| Call | What it does |
|---|---|
| `host.set_power(mode, screen_hz)` | `Mode::Battery` (battery saver: 30 fps), `Normal` (60 up to the screen's rate), `Performance` (120), `Custom(cap)`; never below 24. |
| `host.frame_time(work_ms, interval_ms)` | A frame ended: its work and the time since the last one. The governor drops the frame rate when frames run late and raises it again when there's room. |
| `host.fps()` | The frame rate to draw at now. |
| `host.braked()` | Only when even 24 fps can't be held: the liquid's grid is one level coarser for the session, and never with Bigger cells when slow (`brake`) off (the liquid's settings unchanged). |
| `host.pace()`, `host.hold_pace(true)` | The governor's state for a readout; holding it at its first rung (reference runs, a debug switch). |
| `host.record()`, `pace_line()` (`Liquid::take_record`, `Shot::{readout, governor, countdown, summary}`, Android `GelDot.record` and its lines) | How the goo ran: the last run of frames that lasted 2 s or more, its last 6 s, as CSV for the app to write; and lines for a debug box. |
| The Performance group | Power (Follow system, Battery saver, Balanced, Smooth, Light, Ultra; Follow system never picks the last two), then each level's frame rate, liquid steps, Cell size (px; finer costs more), most cells and sparkles; and for every level Bigger cells when slow. Every app shows this one group; the values differ per app (its profile), the names and order never. |
| `host.level()`, `host.budget()` | The level the engine runs at (Power's, or with Follow system the mode `set_power` gave) and what it may spend: `fps`, `steps`, `detail`, `sparkles`. The governor starts from the level's frame rate; the chip steps at most `steps` a second; the grid follows `detail`. |
| `engine::host::perf::{Level::of, budget}` | The same, from settings values alone, with no host (the Android bridge; Swipely's own frame governor). `Budget::quality(cells)` gives it as Swipely's `AnimQuality`. |
| `host.most_cells()` | The cost limit, the level's Most cells (on the processor at most 40,000); past it, cells get coarser. |
| `host.cell_in_use(&shape)`, `host.note(setting, &shape)` | The cell with that limit counted, px; and what a setting comes to now where that isn't the number set (cells in use, a width counted in cells in px, sparkles carried), to show beside it. |

Android: `GelChip.power(mode, cap, screenHz)` (`BATTERY`, `NORMAL`, `PERFORMANCE`, `CUSTOM`),
`GelChip.pace(workMs, intervalMs)` (gives the frame rate), `getFps()`, `isBraked()`, `GelChip.budget(vals, mode, out)` (the level and what it spends, from the settings alone).

### How much it works

What the app's effects ask of the battery: the engine adds up its work from the moment it is loaded,
and the app takes the difference between two readings, such as from the screen going off to it
coming on. Reading costs nothing to speak of and counting wakes nothing. These are measured times
and counts, not energy: only the phone's own battery readings know that.

| Call | What it does |
|---|---|
| `link::tools::work()` (Android `Work.now()`) | The totals so far, of the engine in use. On Android null without an engine, or with an engine file older than 0.58.0 (in Rust all none). |
| `w.since(&before)` (`since`) | What was added since an earlier reading. |
| `Count::Steps`, `Rests`, `Cells` (`steps`, `rests`, `cells`) | Steps taken on the graphics chip, steps a liquid at rest was asked for and didn't need, cells stepped. |
| `w.gpu_ms_a_step()`, `w.gpu_s()` (`gpuMsAStep`, `gpuSeconds`) | The graphics chip's time a step and over all of them, reckoned from one step in eight (`work::TIMED_EVERY`); none until one was timed, or on a chip that gives no times. The app's own drawing isn't in it, nor copying the maps to where the app draws them. |
| `w.cpu_s()` (`cpuSeconds`) | Time the app's threads spent handing over steps and mixing sound. The whole app's processor time is the system's to give (Android `Process.getElapsedCpuTime`). |
| `w.sound_s()` (`soundSeconds`) | How long the app's sound output was open, playing or silent. |

### "Update engine"

[PHONE-UPDATES.md](PHONE-UPDATES.md) says what is published and how it is checked; the engine does all of it.

| Call | What it does |
|---|---|
| `update::Engines::new(place)`, `start(log)`, `update(get)`, `state()` (feature `update`) | Windows and other apps on `engine::link`: the file beside the app, taken while it runs. The app gives how an address is read (`get`) and shows `state`. |
| Android `EngineUpdate.start(context, pushedAt, log)` | First thing in the process: runs the downloaded engine, unless it is off, doesn't pass its check, or the app is newer. `log` hears why it was switched off. |
| `EngineUpdate.update(context, library)` | Downloads the newest, for the next start. `Refused` says why not, in words for the user. |
| `installed`, `running`, `note`, `switchOff`, `switchOn`, `remove` | For the settings and the log. Restarting the app is the app's. |

### Starting it afresh

For when something in the engine went wrong (a liquid that broke, a picture that froze, a crackling
sound): one call, and the running engine starts afresh. The app stays open, its settings stay, and so
does the engine in use: a file taken with "Update engine" goes on being used.

| Call | What it does |
|---|---|
| `link::restart()` | Every part the app holds (`link::liquid::Liquid`, `gas::Gas`, `sound::Sounds` and `Mixer`, `tools::Pace`, `trail::Trail`) makes its engine side anew when it is next used, and is told again all the app told it: the liquid and the gas from calm on graphics passes made anew, the sound silent, the governor at its first rung. Any thread; works with any engine file. |
| `Engine.restart()` (Android Java) | The same for the bridge's objects (`GelFluid`, `GelSound`, `GelTrail`...). The graphics device takes a phone seconds, so call `fluid.chip()` (`GelChip.prepare()`) right after, on the liquid's thread. False when there is no engine, or an engine file older than 0.59.0: nothing happened. |
| `host.restart()` | For an app that keeps a `Host` itself: the liquid, governor and chip gone, settings, text and icons kept. Hand it its chip again (`use_device`). `host.reset()` starts only the liquid afresh. |

What isn't started afresh: the work counts, live-tuned values, and on Android the loaded library itself
(a new one needs the app started again).

### Gel body

The springy bag of liquid an app's goo is (Swipely's dot, Oryx's tab, the playground's box as it springs
back): the Gel body group (Stiffness, Softness, Elasticity, Damping, Density, Surface tension,
Throw from finger speed, Momentum, Max build-up, Rim wobble, Liquid pushes rim), with the liquid's
own Viscosity, Wave speed and Skin › Tightness.

| Call | What it does |
|---|---|
| `host.physics(&over)` | The gel body (`GooPhysics`) the settings make, an app's own values in `over` (Swipely's item's, `physics::Settings`) standing over the group's; `None` when it neither swings nor squashes. Its motion is `trail::GooTrail` and `body::GelBody`. |
| `host.gel_settings(&over)` | The same as plain settings. |
| `host::gel::physics(&vals, &over)` | The same from the values alone (in `SETTINGS` order), for a caller that keeps no Host: the Android bridge (`GelPhysics.ofEngine`). |
| `GelPhysics.ofEngine(vals, …)` | Android: the same from the app's engine settings and an item's own. |

### Gas

The engine's fluid as a gas (Wall's smoke), through `host::gas::Gases`, one per graphics device,
each gas by its key. It reads the engine's one settings list (`settings::SETTINGS`), as the liquid
does: one fluid model, every setting meaning the same for a liquid and a gas. Liquid › Wave
speed is how fast waves run in either (a liquid layer's √(g × depth), a gas's pressure waves; at
its slider's end the fluid is sealed and never piles up); the Rise group lifts either (on a liquid
a tilt pushing its mass), the Solid group's Grip and Spin act on a liquid's vessel walls as on a
gas's solids. Only what needs a solid inside the fluid (Solid › Cling) or a dyed gas's colours
mixing (Pouring › Colour mixing) does nothing on a liquid layer; `settings::shown` hides them from
a liquid's page (`settings::NOT_LIQUID`). What a gas runs on is `gas::all()` (`gas::uses(name)`):
Wall's sliders are made from it and the settings' own labels, groups and
ranges. Its grid's cells are a Performance level's Cell size (`gas::cell_of`).

| Call | What it does |
|---|---|
| `gases.set(key, name, v)`, `gases.get(key, name)` | A gas's setting by name, each frame as the app's scene says. |
| `gases.picture(device, queue, key, picture)` | The picture on its body (a record's cover), square round it and as it is unturned: with Cover colour the jets take its colours. A source of the app's reads it with `sim_picture`. |
| `gases.turn(key, radians)` | How far the body has turned, clockwise, and the picture with it, each frame or when it changes. |
| `gases.rate(key, steps, frames)` | How many steps a second the Performance level gives it, and how many frames a second are drawn: an app calls `step` each frame, and a frame with no step due takes none, as the liquid's. Never told, each frame steps. |
| `gases.needs(key, wgsl, &GasPlace)` | What it needs of the app now, without stepping: `step`, to be stepped and drawn (jets blow, gas shows and isn't frozen still, light goes down or up, the body moved, a setting changed), and `music`, to hear it. An app at rest stops drawing until `step` is true again; it asks with the same `uniforms` and body it steps with. |
| `gases.hear(key, rate, samples)` | The music since the last call, one channel, -1 to 1: its notes and hits may blow jets (group Jets from notes), and settings may follow it. Call it while `gas::hears(vals)` says something does, or while the app wants the beats. |
| `gases.volume(key, volume)` | How far up the device's volume is, 0 to 1, each frame or when it changes: the group Device volume moves the jets by it. Hand `hear` the music without that volume, or the track's own loudness can't be told from it. |
| `gases.beats(key)` | How hard that music beats now, 0 to 1: all of it, its lows, mids and highs, for what the app moves itself. |
| `settings::parts()` | Every setting that belongs to another: that one's randomness, what in the music it follows, by how much. An app shows it right under the other; in the settings' JSON it is `of` and `part`. |
| `gas::carried(saved)` | What the music's jets saved before 0.72.0, and the light behind before 0.78.0 (`back_*`), are in today's settings. |
| `gases.step(device, queue, key, wgsl, &GasPlace { uniforms, rect, ring, cells, body, mm, colour }, t)` | Steps it up to `t`, poured by the app's WGSL source, where it lies. With no source (`""`) the engine's own is used: `body` is solid, and nothing but the jets pours (`mm`: millimetres a design unit; `colour`: its source pours colour). |
| `gas::looks()` | Vinyl's named values to start from, every setting of each, the first its default (`host/looks/vinyl.json`). |
| `gas::all()`, `gas::acts(setting, vals)` | The settings a gas runs on, in the order to show them, and whether one does anything with the others as they are (an app greys or hides it). |
| `gas::cell_of(detail, mm)` | A Performance level's Cell size as a cell's size in design units. |
| `gas::effects_of(vals, mm)`, `gas::fade_of(vals)` | What the settings make of the fluid's effects. |
| `gases.pause(key, paused)` | Whether the solid in the gas is paused (a record that stopped), each frame or when it changes: the jets stop at once, and with Freeze on pause the gas freezes while it is and thaws after (group Pause), and its light goes down and comes back with Freeze off too: the app dims nothing itself. Go on calling `step`: frozen and left alone it takes no steps, so it costs nothing; that takes the same `uniforms` and body each frame. |
| `gases.tint(key, &[rgb, …])` | The gas's own one to four colours (linear), where it carries none: a cover's, say. Each counts as its hue at full brightness; Colour variety says how far apart they lie. White until told. |
| `gases.read(key)`, `gases.colour(key)`, `gases.status()` | What shaders read: its grid and the colour it carries. |
| `gases.light(key)` | All the light the gas sends to the eye, finished (groups Rim light, Glow, Gas colour): linear rgb on the same grid, to put on black behind the solid. The app adds no light of its own. None while the lamp and the glow are off. |
| `gases.bloom(key)` | The glare of that light (group Bloom): linear rgb on a coarse grid over the same place, to add over the solid too. None while Bloom is 0 or there is no light. |
| `gas::WGSL` | The functions an app's shader shows them with: `gas_light(texture, sampler, uv)` reads either smoothly (four reads), `gas_screen(linear, pixel)` turns the sum into screen colours (sRGB) without bands. Add in linear light, then `gas_screen` once. |

### Sound

One sound for every app (`engine::play`): the app says what happened, the engine says what the
mixer does, and the app's audio thread only hands the mixer's blocks to the speaker.

| Call | What it does |
|---|---|
| `Player::new()`, `player.set(setup)`, `json::setup(text)` | The app's sound settings (the click, the goo's sounds), from JSON (`spec/sound/SETUP.md`). Swipely's from its Settings › Sound; Oryx's its own. |
| `player.play(kind, look, at, moment, &mut out)` | A moment (an item picked, a level opened, an action run) at a place: what the mixer does (`Do`). |
| `player.settings()` | The mixer's settings and goo sounds, as commands, each time the settings change. |
| `Cmd::of(do, at_ns)`, `cmd.apply(&mut mixer)` | What every app sends its mixer (`SynthMixer`) and how the audio thread does it: notes, pulses, the liquid's motion, settings. |
| `play::presets`: `LABELS`, `RECIPES`, `SOUNDS`, `of_app(app)` (`Sounds::of`, Android `GelSound.presets`) | Ready-made sounds for an app's page: instruments, starting points of a built sound, the goo's sounds; an app's own click. |
| Android `GelSound.follow(context)` | Keeps `output` right as headphones come and go. |
| `host.sound_liquid()` | How the liquid sounds now (its surface's energy and flow, its curl and shear): two commands for the mixer, once a frame. |

### For an app that steps the liquid itself

`push`, `measured`, `settled` and `input_mut` let an app build the input around its own stepping
(Swipely's old processor dot). No app should need them on the chip path; they go when the
processor liquid goes.

### Android: `oleroma.engine.GelChip`

| Java | Host |
|---|---|
| `new GelChip(app)` | `Host::default()`, `gpu = true`, `profile::values(app)` |
| `attach(surface, w, h)`, `detach()`, `prepare()` | the app's window: the engine draws onto it |
| `set(name, v)`, `values(vals)` | `set`, `set_vals` |
| `notes(vals, mode, r)` | `Host::note`, for a dot `r` dp round |
| `settings(app)`, `shown(vals)`, `buckets(vals, k)` | `settings::json_with`, `settings::shown`, the bucket list |
| `frame(nowNs, x, y, r, fx, fy, pressed, density)` | `moved`, `due`/`step` with the finger, `run_chip`, `uniforms`, draw |
| `power(mode, cap, screenHz)`, `pace(workMs, intervalMs)`, `getFps()`, `isBraked()` | `set_power`, `frame_time` and `fps`, `braked` |
| `pour(x, y, r, argb)` | `pour` |
| `status()`, `getSteps()`… | readouts |
| `appValues(app, keys, vals)` | old Swipely setting names read from engine values (`profile::app_value`), for moving saved settings over |

### The menu: `engine::menu`, `oleroma.engine.GelMenu`

Draws an app's whole menu on one see-through surface. The app keeps the gestures, the picking, the
layout, and its icons and text, which it hands over once as pictures. The liquid in the dot is a
`GelFluid`'s, on whose graphics chip the menu draws.

| Java | What it does |
|---|---|
| `GelMenu.of(liquid)` | a menu for that liquid; it may have several, each on its own surface, with the same pictures |
| `attach(surface, w, h)`, `detach()` | draws there from now on (again when the size changed); off it once `detach` returns |
| `start()` | 0: the graphics chip isn't ready, nothing shows yet. Another number than before: it is a new chip, give every picture again |
| `picture(id, w, h, pixels)`, `forget(id)` | an icon, a letter or a label, premultiplied RGBA |
| `outline(xy)` | the icons' mask, for shapes of type `ICON` and for the liquid's walls in a dot of that shape |
| `begin()`, the entries, `show()` | a frame, back to front. Shown as soon as the screen takes it; a newer one replaces one still waiting |
| `status()` | what it draws and how long its frames take |

Colours are ARGB and places px on the surface. The entries, each a method of `GelMenu`, are 32-bit
words in `engine::menu::Frame::read`'s list: a number for which entry it is
(`engine::menu::list::op`), then:

| Entry | Words after its number |
|---|---|
| 1 `shape` | type, x, y, a, b, c, d, e, f, outline width (0: filled), colour |
| 2 `shadow` | type, x, y, a, b, c, d, e, f, blur (a Gaussian's sigma), colour |
| 3 `line` | x0, y0, x1, y1, width, colour from, colour to |
| 4 `glow` | type, x, y, radius, colour, squash, its angle, the rim's 4 lobes |
| 5 `inner` | type, x, y, radius, colour, thickness, strength, focus, clarity, bloom, finger dim, finger x, y, 1 to only add light |
| 6 `picture`, `stencil` | id, left, top, right, bottom, colour, 1 for a stencil |
| 7 `group` | left, top, right, bottom, opacity, tint: all up to `end` as one picture |
| 8 `end` | |
| 9 `pass` | merge, blend, panels' edge softness, the rest's, 1 to leave the inner glow for later; the liquid's dot (x, y, r); the finger (down, x, y); the ringing dot (x, y, r, 1) and its 4 lobes; how many shapes; 20 numbers a shape (`menu/goo.wgsl`) |
| 10 `goo` | what of the last pass draws here (0 all, 1 panels, 2 the dot, 3 its inner glow), 1 to only add light |
| 11 `melt` | a pass of shapes by name (those after it): merge, blend, panels' edge softness, the rest's, 1 to leave the inner glow for later; the finger (down, x, y) |
| 12 `level` | opacity, tint, for the shapes after it |
| 13 `rectangle` | colour, left, top, right, bottom, corner |
| 14 `band` | colour, x, y, radius, half thickness, from angle, to angle, 1 for round ends; the swell (finger down, x, y, most, reach, widening); how far out it moves |
| 15 `strip` | colour, x0, y0, x1, y1, half thickness; the swell; how far it moves (x, y) |
| 16 `background` | colour, type, x, y, radius, 1 when it sits on its panel |
| 17 `dot` | type, x, y, radius, squash, its angle, the rim's 4 lobes round its path, the tail (x, y, radius), the finger that pulls (down, x, y), its share, its limit |
| 18 `glowOnDot` | type, x, y, radius, colour |
| 19 `onGoo` | picture's id, left, top, right, bottom |

The liquid, its look and its age come from the `GelFluid`, not from the list. A list with something
broken in it draws what came before that.

`engine/android/API` holds the bridge's call count and fingerprint; a pushed engine file is taken
only by an app built with the same.

### The goo dot: `engine::dot`, `oleroma.engine.GelDot`

The dot with everything between how the app shows it and its liquid. The app moves a `GelTrail` and
draws with `GelMenu`; the dot steps its `GelFluid` on a thread of its own. One a liquid.

| Java | What it does |
|---|---|
| `new GelDot(liquid)`, `values(vals)` | the dot of that liquid; the settings, its own and the liquid's |
| `power(mode, screenHz)`, `work(workMs, intervalMs)` | the power mode and screen, and each frame's work, told as the next starts: the performance level's frame rate (`fps`) |
| `Device.read(context)`: `mode`, `screenHz` | what the phone says of both, for `power` |
| `record()`, `frameLine()`, `governorLine()`, `recordLine()`, `recordSummary()` | how the goo ran, as a file and as lines; a swipe is one run, its rests in it |
| `finger(t, x, y)`, `lift()` | the touch events |
| `begin(now)`, `row(dx, dy)` | a frame, and one item's step along its row (`items()`: the finger's speed along it) |
| `show(trail, type, pullX, pullY, share, limit, pour, density)` | the dot where the trail has it; gives `AWAKE`, `IDLE` or `ASLEEP` |
| `end(sound)`, `gone(sound)` | the frame is drawn, its signals and events to the sound; the menu is gone |
| `next(moving)` | ms to the next frame, -1 none |
| `energy()`, `flowX()`, `slipX()`, `spin()`, `ring()`... | what its surface and its body do |
| `snapCurve(vals, n, ms)` | one snap's flow and stir, for a graph |

`GelTrail.step` then `place` (a row), or `stepOver` then `placeOver` (a grid), then `getX()`... and
`GelMenu.dot(type, trail, ...)`.

### Versions

The engine's `VERSION` is semver: a call removed or changed in meaning bumps the major version, and
`CHANGELOG.md` says what each app must change. A new call or setting is a minor bump. Apps get each
release as an "Engine `<version>`" PR (README, "How apps get the engine").

## Divergences

Where an app doesn't go through the API above, or the API itself is split. "Needed?" is the
honest answer to whether it has to stay that way.

| # | What | Which app | Why it's like that | Needed? |
|---|---|---|---|---|
| 1 | The goo's motion parts as their own bridge classes: `GelBody`, `GelTrail`, `GelTaps`, `GelFeedback`, `GelDrive`, `GelSlosh`, `GelFrame` | Swipely | Swipely's Rust/Kotlin debug switch swaps each part with its Kotlin twin, the reference they match bit for bit (Olex's decision to keep it) | Yes, while the switch stays. Since 0.82.0 `GelDot` has all of them but `GelBody`, `GelTrail` and `GelTaps`; they go once Swipely runs on it. |
| 2 | Old processor liquid, `GelFluid` without `chip()` | tests | The dot before the chip liquid | No: since 0.48.0 Swipely runs only the chip liquid (its own Kotlin liquid and the processor fallback are gone); the bridge's processor path stays only for its reference tests. |
| 3 | Wall's scene files name the gas's props their own way (`viscosity` for `nu`, `spread`, `fade`, `wave`…) | Wall | They are its wallpaper packages' format | Partly: since 0.48.0 they take the engine's units and Vinyl's sliders show the engine's names and groups; Wall maps each prop to the engine's name (`Gases::set`). |
| 11 | Cling and Colour mixing do nothing on a liquid layer; Layer depth, Shallows, buckets and the finger nothing on a gas | Wall; Swipely, Oryx | Cling needs a solid inside the fluid; a layer's depth and floor need a layer | Yes: one fluid model since 0.48.0 (Wave speed for both, Gravity gone); each app shows what does something in it. |
| 4 | Oryx runs its chip on the frame's thread, its host on the goo's | Oryx (`rune/src/chip.rs`) | Its host and its graphics device live on different threads | Fixed in 0.46.0: it runs `host::Chip::run` and hands the read-back to `Host::take_out`, the same output as `run_chip`'s; its own liquid loop, read-back and measures are gone. |
| 12 | Oryx works out its shape's distances, the text's cover, the look's numbers, a pour's hue and old saved settings itself | Oryx | The engine had no calls for them | No: since 0.81.0 it has (`link::goo`, `pour_new`, `tools::restore`…); Oryx drops its own. |
| 13 | Swipely steps the liquid, shapes the goo, and carries numbers between the engine's parts itself | Swipely | The engine had no calls for them | No: since 0.82.0 it has (`GelDot`, `GelMenu`'s shapes, `GelTrail.place`...); Swipely drops its own. |
| 14 | Engine updates, the frame record and readout, number text, colour rows, the preset sounds, speaker or headphones, what a moved window does | Swipely, Oryx | The engine had no calls for them | No: since 0.83.0 it has; the apps drop their own. |
| 5 | Reading the system's power mode and screen rate | Oryx | Windows' own calls | Yes: only that (on Android `Device.read` does it since 0.83.0). The governor, its ladder and the brake are the host's (`set_power`, `frame_time`). |
| 6 | Zones: Swipely's icons fixed (`set_icons`), Oryx's text live (`set_text`) | Swipely, Oryx | Icons don't change; typed text does | Yes, accepted (Olex 2026-12-17): the engine offers both, shaped by the same Shallows settings. |
| 7 | Swipely's Finger pull | Swipely | Only Swipely's goo is touched by a finger (Oryx's tab is not) | Yes, while no other app has a finger on its goo. Finger grip is the engine's since 0.48.0 (Moving › Finger grip); Oryx's Tab knobs are the Gel body group and its tab margin Shallows › Margin. |
| 8 | Old app setting names (`profile::ORYX`, `profile::SWIPELY` key tables, `appValues`) | Oryx, Swipely | To carry settings users saved before the one list | Only until saved settings have moved over; then they go. |
| 9 | Processor liquid still in `Host` (`gpu = false`) | tests, reference scenes | The reference scenes are on the processor | For tests only, until the chip has its own reference. |
| 10 | The audio stream: AAudio (`GelSound`) on Android, WASAPI on Windows | Swipely, Oryx | Operating-system calls | Yes: only that. What plays, the mixer and its commands are the engine's (`play`). |
