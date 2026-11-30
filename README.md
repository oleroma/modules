# modules

Reusable code shared by Olex's apps. One folder per module, each with its own
README (purpose and API), tests and version.

Targets: **Android** and **Windows** now, **Linux** later. No macOS.

## Rules of thumb

- **Extract only what two apps already share.** A module starts from code that
  already exists in two repos (often as a copy or a port), never from a guess at
  future reuse.
- **Keep platform rendering and input in each app.** Modules hold the models,
  the maths and the formats: physics, colour, parsing, ranking, file formats.
  Shaders, windows, views, hooks and touch or key handling stay in the app.
- **One spec, one set of test vectors, one implementation per language.** The
  Android apps are Kotlin and the Windows app is Rust, so a module can have a
  `kotlin/` and a `rust/` implementation. Both are tested against the same
  language-neutral cases in `spec/`, which is how they stay the same.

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

Each module is versioned on its own with tags named `<module>-v<semver>`, such
as `goo-v1.2.0`. Apps pin a tag:

- Rust: `goo = { git = "https://github.com/oleroma/modules", tag = "goo-v1.2.0" }`
- Kotlin: the repo as a Git submodule (or a source checkout) pinned to the tag,
  pulled in as a Gradle included build.

## Tracking

- [MODULES.md](MODULES.md): every module, its version and which repos use it.
- [PARITY.md](PARITY.md): which features each app has, mainly oryx (Android)
  against oryx-win (Windows).

## Pipeline

The agent pipeline (`AGENTS.md`, `.agents/`, workflows) for this repo is set up
by the Rulesetter, not here.
