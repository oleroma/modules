# Goo lab

The engine's liquid in a native desktop window, with sliders. It is the desktop twin of the web
playground (`../playground`): same `Goo` state, same look shader (`../playground/web/host.wgsl`
plus the generated look), drawn on the graphics card inside a [Rune](https://github.com/anomalyco/rune)
UI. It runs at native engine speed, unlike the web page.

- Left drag moves the shape with Oryx's window-drag slosh; release springs it back.
- Zoom blows up the picture's pixels without changing the sim.

Run (Rust 1.99.1 is picked by `rust-toolchain.toml`):

    cargo run --release

Install on Windows (to `%LOCALAPPDATA%\Programs\Goo lab`, with a Start menu entry "Goo lab"),
after a release build into `build/lab-target`:

    bash install.sh

Headless picture (no window), for checking without a screen:

    cargo run --release -- --snap lab.png --at 1.2

Put build output in the repo's `build/` folder, e.g. `CARGO_TARGET_DIR=../../build/lab-target`.
On Linux without a GPU, set `VK_ICD_FILENAMES` to a SwiftShader Vulkan driver.
