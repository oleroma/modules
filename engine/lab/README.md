# Goo lab

The engine's liquid in a native desktop window, with sliders. It is the desktop twin of the web
playground (`../playground`): same `Goo` state, same look shader (`../playground/web/host.wgsl`
plus the generated look), drawn on the graphics card inside a [Rune](https://github.com/anomalyco/rune)
UI. It runs at native engine speed, unlike the web page.

- Left drag moves the shape with Oryx's window-drag slosh; release springs it back. A quick tap
  pours a colour.
- Right drag pours a stream of ink that follows the mouse, a new colour each press.
- The text box puts its text in the shape: the water over the letters is held shallow (Shallows).
- Every setting is a slider, in folding groups, and so are the engine's liquid and look knobs
  (tune.json). Copy tune.json, Copy settings, Defaults; Pause, Reset liquid, Tab switch (thrown sideways, a colour poured on that side), Burst (swirls all through, as Oryx opening); typing pushes at the caret; fps, steps a
  second and engine ms a step.
- Settings, knobs and text are kept between runs in `%APPDATA%\Goo lab\settings.json`
  (`~/.config/goo-lab/` elsewhere).
- Zoom blows up the picture's pixels without changing the sim.
- **Scene: Gas** shows the engine's fluid on the graphics card (`engine::gpu`, #17 Fluid) as Wall's
  Vinyl runs it: Vinyl's jets (`src/gas_jets.wgsl`, copied from Wall) burst from the record's rim
  into the still air (the record a body moving through it), lit as Vinyl's corona with "Corona gas:
  Simulation". Vinyl's sliders, with its defaults. **Phone** (the default) is Vinyl as on the
  phone: its screen, the record where Vinyl puts it on the home screen's two pages, a left drag
  left or right (or Swipe) swipes between them, and Play/Pause music runs the jets or lets the gas
  fade and rest; the engine steps every frame, as Wall's does. **Free**: the disc on the stage,
  left drag moves it anywhere. Effects (#19 Gas effects): Swirl energy, Squeeze (the gas piles up
  where the flow crowds it, glows brighter there, and pushes back), Grip, Rise, Spread and Disc
  spin (its rim drags the gas round by Grip), with Vinyl's defaults. The scene and the gas's settings are kept with the rest.

Headless frames on a software GPU (SwiftShader) are very slow in wall time: `--at 1.2` takes a few
minutes, and the readout shows 0 fps there.

Run (Rust 1.99.1 is picked by `rust-toolchain.toml`):

    cargo run --release

Install on Windows (to `%LOCALAPPDATA%\Programs\Goo lab`, with a Start menu entry "Goo lab"),
after a release build into `build/lab-target`:

    bash install.sh

Headless picture (no window), for checking without a screen:

    cargo run --release -- --snap lab.png --at 1.2

Put build output in the repo's `build/` folder, e.g. `CARGO_TARGET_DIR=../../build/lab-target`.
On Linux without a GPU, set `VK_ICD_FILENAMES` to a SwiftShader Vulkan driver.
