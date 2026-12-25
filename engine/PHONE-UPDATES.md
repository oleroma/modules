# Engine updates on the phone

How an Android app takes a new engine by itself: CI publishes the library (`libengine_jni.so`),
signed, and the app downloads it, checks it and runs it. The one library serves both kinds of app:

- **Swipely** ships `engine.aar` and calls the library through its Java classes. Those and the app's
  own shader stay the app's, so a change to them needs an app build, and raises `Engine.API`. It
  starts again to take a new engine.
- **Wall** draws in Rust with an engine built in, and calls the library's table (`engine_api`,
  `engine::link`), which works across engine versions: only `engine::pack::API` must match. The gas
  runs on Wall's own Vulkan device (`engine::link::gas`), and is swapped while Wall runs.

## What is published

`phone-engine.yml` runs `engine/phone.sh`, for each release (on its tag) and for any branch it's started
on by hand. The `engine-live` release always holds the newest one, whichever ref it came from. No
sign-in is needed:

- `https://github.com/oleroma/modules/releases/download/engine-live/engine.txt`
- `https://github.com/oleroma/modules/releases/download/engine-live/<file>`, the library `engine.txt` names

`engine.txt` is UTF-8 with two lines, each ended by `\n`:

1. The manifest, one line of JSON.
2. The signature of line 1's exact bytes, without its `\n`: ECDSA on P-256 with SHA-256
   (`SHA256withECDSA`, DER), in base64.

| Manifest | |
|---|---|
| `format` | 1. An app that knows another number says it needs an app build |
| `build` | goes up with every build, whatever its ref: the newest is the highest |
| `version` | `engine/VERSION`, such as `0.55.0` |
| `kind` | `release`, or `test` for a branch |
| `ref`, `commit`, `built` | the tag or branch, its commit, and when (UTC, ISO 8601) |
| `api` | Swipely: must equal the app's `Engine.API`: another number needs an app build |
| `link` | Wall: must equal the app's `engine::pack::API`, likewise. Missing before 0.57.0, whose libraries have no table |
| `abi` | `arm64-v8a` |
| `file`, `size`, `sha256` | the library, its bytes and its hash (lowercase hex) |

New fields may appear without a new `format`: ignore the ones you don't know.

## What an app checks

The public key is `engine/android/phone-engine.pub`; the app has a copy built in. In this order:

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
later is the app's to notice: go back to its own after a crash soon after the start.

If `engine.txt` or the library answers 404 for a moment, a new one is being put in place: try again.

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
