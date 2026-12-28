# Goo lab

The engine live in a web page: the same Rust and shaders the apps run, built for the browser
(WebAssembly and WebGPU), stirred by mouse or finger with every setting on a slider. Tests and demos
of engine work are shown here. It opens in Chrome or Edge, on a computer or an Android phone.

**The page: [Goo lab](https://claude.ai/artifact/EmaKgwwYc9T9fLXjTwsEh5)** (private to Olex). It is
always updated at that link, never published as a new one.

## What's on the page

- **Three looks to start from**, each with its app's values: Swipely's dot, Oryx win's bar, and Vinyl's
  record in its gas. Under them, where a look has any, named starting values (Vinyl: Random bursts, Big
  even curls, Long strands, Running wave, Vinyl's own).
- **The settings are the engine's own list**, read from the engine as the page starts: a new setting
  shows up by itself, once `settings::liquid_uses` or `gas::uses` names it. A gas also has the
  record, the light and its jets: Vinyl's own, or the lab's, where each jet is one of its own with a
  setting for each thing and a randomness for each. Greyed settings do nothing at the moment.
- **Hold for the app's values** shows the app's look while it is held. **Copy what I changed** gives the
  values to paste to Claude. The page remembers what was changed, in that browser.

Olex's screen shows its true speed; here in the cloud a software graphics card draws a few frames a second.

## Add a test

Add it to `web/tests.json`: a `name`, the `look` it starts from (as on its button), a `note` that says
what to look for, and in `set` the settings that differ from the app's, by their engine names. It becomes
a button under Tests. With `"start": true` it stands under the looks instead, and the one with
`"opens": true` is what its look opens with in a browser that has no values of its own yet.

## Build, check, update the page

```
bash engine/playground/build.sh          # writes build/playground/page
node engine/playground/check.js          # each look in headless Chromium; pictures in build/playground/check
cd engine/playground && cargo test --release   # the same without a browser
```

`check.js` takes the names of the looks to run. The native tests need a graphics device (Linux without
one: Mesa's lavapipe) and save their pictures with `LAB_PICTURES=1`; `LAB_SET="jets=12"` tries values.

Then publish the three files of `build/playground/page` (`index.html`, `goolab.js`, `goolab_bg.wasm`) as
a new version of the artifact above, by its link. A branch's engine may be shown before its merge: the
page says which engine version it runs.

## How it's built

- `src/lib.rs`: the lab on any graphics device. `src/web.rs`: what the page calls.
- `src/looks.rs`: the looks and which settings each one uses.
- `src/goo.rs`: the liquid's shape, on `engine::host::Goo`. `src/gas.rs`: the record and its gas, on
  `engine::host::gas::Gases`. `src/jets.rs`: the lab's jets, worked out on the processor as what leaves
  the rim; `web/jets.wgsl` blows them into the gas, or Vinyl's own.
- `src/paint.rs`: draws them (`web/host.wgsl` with the engine's `goo.wgsl`; `web/gas.wgsl`, `web/label.wgsl`).
- `web/index.html`: the page.
