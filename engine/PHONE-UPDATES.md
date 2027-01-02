# Engine updates by download

How an app takes a new engine by itself: CI publishes the library, signed, and the app downloads it,
checks it and runs it. Windows has its own library (see "Windows" below); the phone's
(`libengine_jni.so`) serves both kinds of Android app:

- **Swipely** ships `engine.aar` and calls the library through its Java classes. Those and the app's
  own shader stay the app's, so a change to them needs an app build, and raises `Engine.API`. It
  starts again to take a new engine.
- **Wall** draws in Rust with an engine built in, and calls the library's table (`engine_api`,
  `engine::link`), which works across engine versions: only `engine::pack::API` must match. The gas
  runs on Wall's own Vulkan device (`engine::link::gas`), and is swapped while Wall runs.

## What is published

`phone-engine.yml` runs `engine/phone.sh`, for each release (on its tag) and for any branch it's started
on with `agent-build ci <branch>` or from Pipe (`--only phone` or `--only windows` leaves the other kind as it is). An engine that needs an app
change, or one started without `publish`, is built and not published ([README.md](README.md), "How apps get the engine"). A library it already built
from the same engine, on that commit or one before it, is signed and published again under the new build
number, not built again: so a release holds the very library that was tested on the branch. The `engine-live` release always holds the newest one, whichever ref it came from. No
sign-in is needed:

- `https://github.com/oleroma/modules/releases/download/engine-live/engine.txt`
- `https://github.com/oleroma/modules/releases/download/engine-live/<file>`, the library `engine.txt` names

Windows' text is `engine-windows.txt`, beside them.

`engine.txt` is UTF-8 with two lines, each ended by `\n`:

1. The manifest, one line of JSON.
2. The signature of line 1's exact bytes, without its `\n`: ECDSA on P-256 with SHA-256
   (`SHA256withECDSA`, DER), in base64.

| Manifest | |
|---|---|
| `format` | 1. An app that knows another number says it needs an app build |
| `build` | goes up with every engine published, whatever its ref: one more than the highest on the release (`engine/phone.sh next-build`) |
| `version` | `engine/VERSION`, such as `0.55.0` |
| `kind` | `release`, or `test` for a branch |
| `ref`, `commit`, `built` | the tag or branch, its commit, and when it was signed (UTC, ISO 8601) |
| `api` | Swipely: must equal the app's `Engine.API`: another number needs an app build |
| `link` | Wall: must equal the app's `engine::pack::API`, likewise. Missing before 0.57.0, whose libraries have no table |
| `abi` | `arm64-v8a` |
| `file`, `size`, `sha256` | the library, its bytes and its hash (lowercase hex) |

New fields may appear without a new `format`: ignore the ones you don't know.

## What an app checks

The engine does this for the app since 0.83.0: `oleroma.engine.EngineUpdate` on Android, `engine::update` (feature `update`)
for an app on `engine::link`. The public key is `engine/android/phone-engine.pub`; both have a copy built in, which their tests compare. In this order:

1. The signature over line 1, before reading it as JSON.
2. `format`, `abi` and `api` (Wall: `link`); and `build` is higher than the last one it took.
3. The downloaded library's `size` and `sha256`.

Then it keeps the library, with its `engine.txt`, in its private storage and restarts. At each start it
checks them again and calls `Engine.useEngine(lib, label)` before anything of the engine is used
(Wall: `engine::link::Link::load`, then `install`, at any time).
An app installed after the download runs its own engine. An engine file pushed from the PC
(`Engine.useEngineFile`) is the newer of the two when it was pushed after the download.

`Engine` falls back to the app's own engine only when the library doesn't load; the table also when a
call fails. An engine that crashes
later is noticed by `EngineUpdate` at the next start (a crash, a hang, or five starts that didn't last 20 s) and by
`engine::update` (ended twice within 20 s of taking it): the app goes back to its own.

If `engine.txt` or the library answers 404 for a moment, a new one is being put in place: try again.

## Windows

Oryx (Rune) reads `engine-windows.txt`: the same two lines, signed by the same key, with these differences:

- `abi` is `x86_64-windows` and `file` is `engine-<build>.dll` (`engine/dll`). An app refuses another
  `abi` than its own, so one key can sign for all.
- `api` and `link` are both `engine::pack::API`: Oryx calls the library's table, as Wall does.

Its "Update engine" (`engine::update`) puts the library beside
Oryx as `engine.dll`, with the text as `engine.txt`. Oryx swaps to it while it runs, as to one
`engine/dev.sh oryx-win` puts there. An engine Oryx ends with twice, right after taking it, is left alone.

## What a change to the engine must keep

- `Engine.API` goes up when the bridge's calls or the look's `@host` lines change (a test says so), and
  also when a shared buffer's layout or a constant the Java classes hold does (no test can say so).
- Swipely reads some settings by name, with a fixed number when one is gone. Removing or renaming a
  setting an app reads by name raises `Engine.API` too. Adding one doesn't.
- A setting's name is never used again for another unit or range: saved values come back as they are.

## The key

The private key is only in this repo's Actions secret `ENGINE_SIGNING_KEY` (PEM), which only
`phone-engine.yml`'s publish job gets. It was made on Olex's PC and is kept nowhere else. If it's lost or
leaks, make a new pair with `engine/phone-key.sh` on the PC and commit the new `phone-engine.pub`: every
app then needs one build with it.
