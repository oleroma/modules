# playground

The engine in a web page: the liquid in a shape you drag about, with a stream of ink, drawn with the apps' own look,
with every setting on a slider. Nothing to install: one HTML file that opens in Chrome or Edge, on a
computer or an Android phone (it needs WebGPU).

## What's on the page

- **The shape**: Oryx's input as the launcher opens (680 × 56 px, corners 28, ripple 14: at Zoom 1
  and the browser at 100 % it's as big on screen as in Oryx), or a circle, rounded square or pill of the engine's liquid (`engine::fluid`, the same
  code swipely and Oryx run) in the middle of the page. **Drag** it with the left button (or a finger):
  the liquid sloshes as Oryx's liquid does when its window is dragged (the same felt motion, Slosh
  when moved, Swirls when moved). **Let go** and it springs back to its place, wobbling, and the liquid
  is thrown as a tab switch throws Oryx's (Snap kick). Hold the **right button** (or a second finger)
  for a stream of ink that follows the pointer, a new colour each press. **Tap** to pour a
  new colour. **Type** in the shape: the text rides on it, and the water under the letters goes
  shallow (the engine's Shallows: the floor rises under them, the water flows round them), thinned
  to the pixel in the picture as in Oryx's input. **Shake** throws it sideways; **Pause** and
  **Reset liquid** do what they say.
- **Settings**: the engine's one list (Performance, Liquid, Sparkles, Ink, Look, Lamp) with its default
  values: the liquid's six physical settings (Feature size, Cell size, Viscosity, Flow index, Layer
  depth, Gravity), the rest as the apps have them. **Shape**: which shape, its size, the ripple size
  (as big as the circle, it's swipely's dot) and Oryx's "Full detail up to". **Moving**: Oryx's Slosh
  when moved and Swirls when moved, the snap kick, the snap-back's speed and bounce, the stream's
  strength. **Zoom** blows up the finished picture, each pixel a square, as a photo editor zooms:
  the liquid, its grid and the picture stay at real size. The stats line shows the engine's time a
  step (ms), to compare with Oryx's log. **Text**: its size, and Oryx's Shallows, Drag, Softness and Rise time.
- **Engine knobs (tune.json)**: the engine's hidden numbers for the liquid and the look, the same knobs
  as the apps' `tune.json`. **Copy tune.json** gives the changed ones, ready to drop into an app.
- A dot beside a name marks a value that differs from the apps'; double-click the name to put it back.
  The page remembers your values in this browser.

## How it's built

- `src/goo.rs`: the shape. Turns the settings and the mouse into the engine's inputs and the look's
  uniforms, as oryx-win's `liquid.rs` and `gel_shader.rs` do for its frame (swipely's `GooPass`), and
  makes the four maps the shader reads. The liquid stays in the shape's own frame; dragging moves
  where it's drawn and the liquid feels the move.
- `src/lib.rs`: the functions the page calls (WebAssembly, no bindings library).
- `web/host.wgsl`: the shape's own part of the shader (its distance, a rounded rectangle; the maps, `main`). The look itself
  is the engine's `goo.wgsl`, made from `engine/shader/goo.look` like the apps' AGSL and HLSL, and
  spliced in at the `// @look` line by the page.
- `web/index.html`: the page. It draws the text into a picture (device px, centred on the shape)
  that the engine takes as its Shallows floor and the shader as `shoalAt`.
- `src/cpu.rs`: the same picture drawn on the processor with the look's Rust, for the tests and to
  check a browser's picture.

## Build and check

```
bash engine/playground/build.sh          # writes build/playground/index.html
cd engine/playground && cargo test --release
node check.js                            # headless Chromium: it stirs, pours and draws
cargo run --release --example compare -- ../../build/playground/check
```

`compare` judges the browser's picture against the processor's from the same uniforms and maps, by the
look's rule between graphics cards (`engine/spec/look/SPEC.md`). First check, 2026-12-02 (Chromium's
software WebGPU): worst channel 1 of 255, no pixel off by more than 2.
