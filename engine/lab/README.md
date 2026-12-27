# Goo lab

The engine's liquid in a native desktop window, with sliders. It is the desktop twin of the web
playground (`../playground`): same `Goo` state, same look shader (`../playground/web/host.wgsl`
plus the generated look), drawn on the graphics card inside a [Rune](https://github.com/anomalyco/rune)
UI. It runs at native engine speed, unlike the web page.

- Left drag moves the shape with Oryx's window-drag slosh; release springs it back. It never
  pours.
- Right drag pours a stream that follows the mouse, from the bucket picked, while it's held: let
  go and the pour stops.
- The text box puts its text in the shape: the water over the letters is held shallow (Shallows).
- The left panel holds the liquids: the base liquid and each bucket, with Add bucket and Remove
  (up to eight; one taken away turns its liquid in the water back into base liquid). A panel
  over the liquid's top left picks the bucket a tap or the stream pours from.
- The other settings are on the right, a category at a time: their tabs are a row across the
  top that scrolls sideways (searching shows every match).
- Every setting is a slider, and so are the engine's liquid and look knobs
  (tune.json). Copy tune.json, Copy settings, Defaults; Pause, Reset liquid, Tab switch (thrown sideways, a colour poured on that side), Burst (swirls all through, as Oryx opening); typing pushes at the caret; fps, steps a
  second and engine ms a step.
- **Restart engine** does what the button of that name does in the apps (`engine::link::restart`): the
  liquid, the gas, the governor and everything on the graphics card are made anew. Settings, text and
  the disc's place stay.
- Settings, knobs and text are kept between runs in `%APPDATA%\Goo lab\settings.json`
  (`~/.config/goo-lab/` elsewhere).
- Zoom blows up the picture's pixels without changing the sim.
- **Scene: Gas** shows the engine's fluid on the graphics card (`engine::gpu`, #17 Fluid) as Wall's
  Vinyl runs it: Vinyl's jets (`src/gas_jets.wgsl`, copied from Wall) burst from a disc's rim into a
  stage's still air (the disc a body moving through it), lit as Vinyl's corona with "Corona gas: Simulation". Vinyl's sliders, with its
  defaults, in Vinyl's sections: Jets (with Jet thickness), Grid (Cell size, Most cells, Swirl
  size), Flow (Steps a second, Viscosity, Eddies, Swirl energy, Slip, Squeeze, Spread), Gas (Drag,
  Rise, Gas lifetime), Disc (size, spin) and Look. The names the gas shares with the liquid mean
  the same in both. Left drag moves the disc, the scroll wheel scales it; moving the disc shoves
  the gas aside. Viscosity, Squeeze and Rise start off. The scene and the gas's settings are kept with the rest.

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
