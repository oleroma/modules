# engine/dll

The engine as a file of its own (`engine.dll`) that Oryx (oryx-win's Rune app) loads at start and
swaps while it runs, so an engine change needs only this small build, not a new app build.

- It exports one function, `engine_api`, giving `engine::link`'s table. Everything crosses it as
  values by name (`engine::pack`), so the app and the file may be built from different engine
  versions: only `engine::pack::API` must match.
- All the app has of the engine goes through that table, whichever engine runs: the settings list
  (a new setting shows up with the file that brings it), the liquid, the look's shader, the tab's
  trail, the frame-rate governor and the sound.
- The liquid runs on the graphics chip on a device of the engine's own. Direct3D 12 gives a process
  one device a graphics card, so the engine's `wgpu` and the app's stand on the same one, and the
  app draws the engine's maps where they are (`engine::gpu::handoff`, `engine::link::maps`).
- The app keeps its own built-in engine and uses it whenever the file is missing, older than the
  app, of another `API`, or fails a call. Its debug box says which runs and why.
- `engine/dev.sh oryx-win` builds it and puts it next to the installed Oryx; the Engine workflow
  builds it in CI (`engine-dll`), and `engine/dev.sh oryx-win <file>` puts that one there.
- Oryx's "Update engine" downloads it, signed, with no PC build and no Claude: `phone-engine.yml` publishes
  it with the phone's (`engine/PHONE-UPDATES.md`).
- What still needs an app build: a new kind of thing the app itself must do (another object or call
  of the table), and a change of `engine::pack::API`.
