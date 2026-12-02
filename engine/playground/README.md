# playground

The engine in a web page: the liquid, stirred by a mouse or a finger, drawn with the apps' own look,
with every setting on a slider. Nothing to install: one HTML file that opens in Chrome or Edge, on a
computer or an Android phone (it needs WebGPU).

## What's on the page

- **The pool**: a round pool of the engine's liquid (`engine::fluid`, the same code swipely and Oryx
  run), filling the page. Drag to stir it; tap to pour a new colour where you tap. **Shake** throws it
  sideways, as a tab switch throws Oryx's liquid. **Pause** and **Reset liquid** do what they say.
- **Settings**: the apps' own settings (Liquid, Sparkles, Ink, Look, Lamp) with their default values,
  so a value found here means the same in the apps. **Pool**: its size, the ripple size (as big as the
  pool, it's swipely's dot) and Oryx's "Full detail up to".
- **Engine knobs (tune.json)**: the engine's hidden numbers for the liquid and the look, the same knobs
  as the apps' `tune.json`. **Copy tune.json** gives the changed ones, ready to drop into an app.
- A dot beside a name marks a value that differs from the apps'; double-click the name to put it back.
  The page remembers your values in this browser.

## How it's built

- `src/goo.rs`: the pool. Turns the settings into the engine's inputs and the look's uniforms, as
  oryx-win's `liquid.rs` and `gel_shader.rs` do for its frame (swipely's `GooPass`), and makes the four
  maps the shader reads.
- `src/lib.rs`: the functions the page calls (WebAssembly, no bindings library).
- `web/host.wgsl`: the pool's own part of the shader (its distance, the maps, `main`). The look itself
  is the engine's `goo.wgsl`, made from `engine/shader/goo.look` like the apps' AGSL and HLSL, and
  spliced in at the `// @look` line by the page.
- `web/index.html`: the page.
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
