# modules

Reusable code shared by Olex's apps. One folder per module, each with its own
README (purpose and API), tests and version.

Targets: **Android** and **Windows** now, **Linux** later. No macOS.

## Rules

What goes in a module, and how its languages stay the same, is in [AGENTS.md](AGENTS.md)
(below the shared rules). In short: extract only what two apps already share; models, maths and
formats here, rendering and input in each app; one spec and one set of test cases per module, passed
by its Kotlin and Rust implementations.

## Layout

```
<module>/
  README.md        what it is, its API, which apps use it
  CHANGELOG.md     one entry per version
  spec/            the behaviour in words, plus test vectors (JSON) both languages run
  kotlin/          Android library (Gradle), when an Android app uses it
  rust/            crate, when the Windows (later Linux) app uses it
```

## Versions

Each module is versioned on its own with tags named `<module>-v<semver>`, such as
`engine-v0.12.0`. Apps never fetch this repo: they download each release, signed,
with "Update engine". The engine built into an app changes only by an "Engine <version>" PR (the
engine's Rust source for oryx-win and Wall, `engine.aar` for swipely), opened when Olex asks for it. See [engine/README.md](engine/README.md).

## Tracking

- [MODULES.md](MODULES.md): every module, its version and which repos use it.
- [PARITY.md](PARITY.md): which features each app has, mainly oryx (Android)
  against oryx-win (Windows).

## Pipeline

The agent pipeline (the shared part of `AGENTS.md`, `.agents/`, workflows) is set up
by the Rulesetter, not here. The default build is the engine
alone (`engine/build.sh`). modules has one app of its own, Goo lab (`engine/lab`, its hooks in
`.agents/hooks/`), built only when Olex asks; it and the apps build on the Windows PC in Git Bash, as [How builds run on Windows](.agents/docs/building.md) explains.
