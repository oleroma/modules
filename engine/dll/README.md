# engine/dll

The engine as a file of its own (`engine.dll`) that oryx-win loads at start and swaps while it
runs, so an engine change needs only this small build, not a new app build.

- It exports one function, `engine_api`, giving `engine::link`'s table. Everything crosses it as
  values by name (`engine::pack`), so the app and the file may be built from different engine
  versions: only `engine::pack::API` must match.
- The app keeps its own built-in engine and uses it whenever the file is missing, older than the
  app, of another `API`, or fails a call.
- `engine/dev.sh oryx-win` builds it and puts it next to the installed Oryx.
