#!/usr/bin/env bash
# Builds only the engine from this checkout and hands it to an app that's running, with no app
# build: an engine-only build. Run on the PC (D:\dev\modules, any branch), after the change is
# committed or not.
#   engine/dev.sh oryx-win [<engine.dll>]
#                            builds engine.dll (engine/dll), or takes the one given (CI's: the
#                            Engine workflow's "engine-dll"), and puts it next to the installed Oryx
#                            (%LOCALAPPDATA%\Programs\Oryx (Rune)\engine.dll). Oryx swaps to it
#                            within a second, window open; the liquid starts again from calm.
#   engine/dev.sh swipely    builds the phone's engine library (engine/android, arm64) and pushes it
#                            over adb to Android/data/app.swipely/files/engine/, then has swipely end
#                            its process and starts it again: back in a second or two, running it.
#   engine/dev.sh Wall       builds Wall's core (from ../Wall, as checked out) with this engine in a
#                            copy under build/, pushes libwallcore.so over adb to
#                            Android/data/app.wall/files/engine/, and has Wall end its process:
#                            Android starts the wallpaper again, running it (core/NativeLib.kt).
# Each app takes the file only while it is newer than the app's own build and speaks the same API
# (engine::pack::API for oryx-win, engine/android/API for swipely, Wall's core/android/API for
# Wall); otherwise it keeps its own
# engine and says why in its debug box. A new app install always wins over an older pushed file.
# Takes the PC's build lock (D:\dev\.build-lock) while it builds, as every PC build does.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
app="${1:?usage: engine/dev.sh <oryx-win|swipely|Wall> [<engine.dll>]}"
ready="${2:-}"
export CARGO_TARGET_DIR="$repo/build/target"
mkdir -p "$repo/build"

status() { echo "status: $*"; }
finish() { # finish <result> <summary> [<next>]
  echo "result: $1"
  echo "$2"
  echo "next: ${3:-tell Olex what to look at}"
  exit 0
}

# One PC build at a time: the lock in the folder holding the repos ("<PID> <repo> <what>").
lock="$(dirname "$repo")/.build-lock"
took=0
release() { if [ "$took" = 1 ]; then rm -f "$lock"; fi; }
trap release EXIT
shown=""
until (set -C; echo "$$ modules engine-dev-$app" >"$lock") 2>/dev/null; do
  owner="$(cat "$lock" 2>/dev/null || true)"
  pid="${owner%% *}"
  if [ -n "$pid" ] && ! kill -0 "$pid" 2>/dev/null && [ "$(cat "$lock" 2>/dev/null || true)" = "$owner" ]; then
    mv "$lock" "$lock.stale.$$" 2>/dev/null && rm -f "$lock.stale.$$"
    continue
  fi
  if [ -n "$owner" ] && [ "$owner" != "$shown" ]; then
    status "⏳ Waiting: ${owner#* } is building."
    shown="$owner"
  fi
  sleep 5
done
took=1

start=$SECONDS
commit="$(git -C "$repo" rev-parse --short HEAD)"
[ -z "$(git -C "$repo" status --porcelain -- engine)" ] || commit="$commit+changes"

case "$app" in
  oryx-win)
    [ "${OS:-}" = Windows_NT ] && [ -n "${LOCALAPPDATA:-}" ] ||
      finish failed "engine.dll builds only on the Windows PC." "run it in a PC session in D:\\dev\\modules"
    if [ -n "$ready" ]; then
      dll="$ready"
      commit="${dll##*/}"
    else
      status "🔧 Building engine.dll ($commit)…"
      cargo build --release --locked --manifest-path "$here/dll/Cargo.toml"
      dll="$CARGO_TARGET_DIR/release/engine_dll.dll"
    fi
    [ -f "$dll" ] || finish failed "No engine.dll at $dll."
    dest="$(cygpath -u "$LOCALAPPDATA")/Programs/Oryx (Rune)"
    [ -d "$dest" ] || finish failed "No Oryx installed at $dest." "install an Oryx build first"
    # Written under another name first, so Oryx never sees half a file.
    cp -f "$dll" "$dest/engine.dll.part"
    touch "$dest/engine.dll.part"
    mv -f "$dest/engine.dll.part" "$dest/engine.dll"
    finish done "🪟 Engine $commit sent to Oryx in $((SECONDS - start)) s: it swaps within a second (the liquid restarts from calm)."
    ;;
  swipely)
    if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -n "${LOCALAPPDATA:-}" ]; then
      ndk="$(ls -d "$(cygpath -u "$LOCALAPPDATA")"/Android/Sdk/ndk/*/ 2>/dev/null | sort -V | tail -1)"
      [ -n "$ndk" ] && export ANDROID_NDK_HOME="$(cygpath -w "$ndk")"
    fi
    [ -n "${ANDROID_NDK_HOME:-}" ] || finish failed "Set ANDROID_NDK_HOME to an Android NDK."
    command -v adb >/dev/null || finish failed "adb not found."
    phones="$(adb devices | awk -F'\t' 'NR > 1 && $2 == "device"' | wc -l | tr -d ' ')"
    [ "$phones" = 1 ] || finish failed "Not sent: $phones phones connected (needs exactly one)." "ask Olex to connect the phone"
    status "🔧 Building the phone's engine ($commit)…"
    out="$repo/build/engine-dev/jni"
    (cd "$here/android" && cargo ndk -t arm64-v8a -P 33 -o "$out" build --release --locked)
    so="$out/arm64-v8a/libengine_jni.so"
    [ -f "$so" ] || finish failed "No $so after the build."
    api="$(grep -v '^#' "$here/android/API" | awk 'NF {print $1; exit}')"
    stage="$repo/build/engine-dev/push"
    mkdir -p "$stage"
    # adb.exe reads Windows paths; MSYS_NO_PATHCONV (kept for the phone's paths) stops Git Bash
    # from turning /d/... into one, so the local files are named the Windows way here.
    local_stage="$(cygpath -w "$stage" 2>/dev/null || echo "$stage")"
    echo "$api" >"$stage/ENGINE_API"
    cp -f "$so" "$stage/libengine_jni.so"
    # Its time is the push, so the app sees it as newer than its own install.
    touch "$stage/libengine_jni.so"
    dir=/sdcard/Android/data/app.swipely/files/engine
    MSYS_NO_PATHCONV=1 adb shell mkdir -p "$dir"
    MSYS_NO_PATHCONV=1 adb push -q "$local_stage/ENGINE_API" "$dir/ENGINE_API" >/dev/null
    MSYS_NO_PATHCONV=1 adb push -q "$local_stage/libengine_jni.so" "$dir/libengine_jni.so.part" >/dev/null
    MSYS_NO_PATHCONV=1 adb shell mv -f "$dir/libengine_jni.so.part" "$dir/libengine_jni.so"
    MSYS_NO_PATHCONV=1 adb shell touch "$dir/libengine_jni.so"
    # Swipely ends its process for the swap, then the second call starts it again with the new engine.
    MSYS_NO_PATHCONV=1 adb shell am broadcast -n app.swipely/.EngineSwap >/dev/null ||
      finish failed "Pushed, but swipely didn't take the restart call: it runs the new engine at its next start."
    sleep 1
    MSYS_NO_PATHCONV=1 adb shell am broadcast -n app.swipely/.EngineSwap --ez wake true >/dev/null || true
    finish done "🤖 Engine $commit sent to swipely in $((SECONDS - start)) s: it restarted with it."
    ;;
  Wall)
    if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -n "${LOCALAPPDATA:-}" ]; then
      ndk="$(ls -d "$(cygpath -u "$LOCALAPPDATA")"/Android/Sdk/ndk/*/ 2>/dev/null | sort -V | tail -1)"
      [ -n "$ndk" ] && export ANDROID_NDK_HOME="$(cygpath -w "$ndk")"
    fi
    [ -n "${ANDROID_NDK_HOME:-}" ] || finish failed "Set ANDROID_NDK_HOME to an Android NDK."
    command -v adb >/dev/null || finish failed "adb not found."
    wall="$(cd "$repo/.." && pwd)/Wall"
    [ -f "$wall/core/Cargo.toml" ] || finish failed "No Wall checkout at $wall."
    phones="$(adb devices | awk -F'\t' 'NR > 1 && $2 == "device"' | wc -l | tr -d ' ')"
    [ "$phones" = 1 ] || finish failed "Not sent: $phones phones connected (needs exactly one)." "ask Olex to connect the phone"
    status "🔧 Building Wall's core with engine $commit…"
    # Wall's core as checked out, with this engine in place of its copy: a copy under build/, so
    # neither checkout changes. Its own toolchain and cargo settings come along.
    core="$repo/build/engine-dev/wall-core"
    rm -rf "$core"
    mkdir -p "$core"
    cp "$wall/core/Cargo.toml" "$wall/core/Cargo.lock" "$wall/core/rust-toolchain.toml" "$core/"
    [ -d "$wall/core/.cargo" ] && cp -r "$wall/core/.cargo" "$core/"
    cp -r "$wall/core/wall" "$wall/core/android" "$core/"
    bash "$here/sync.sh" "$core/engine" >/dev/null
    out="$repo/build/engine-dev/wall-jni"
    (cd "$core" && CARGO_TARGET_DIR="$repo/build/target-wall" cargo ndk -t arm64-v8a --platform 35 -o "$out" build --release --locked -p wall-android)
    so="$out/arm64-v8a/libwallcore.so"
    [ -f "$so" ] || finish failed "No $so after the build."
    api="$(grep -v '^#' "$wall/core/android/API" | awk 'NF {print $1; exit}')"
    stage="$repo/build/engine-dev/wall-push"
    mkdir -p "$stage"
    local_stage="$(cygpath -w "$stage" 2>/dev/null || echo "$stage")"
    echo "$api" >"$stage/WALL_API"
    cp -f "$so" "$stage/libwallcore.so"
    touch "$stage/libwallcore.so"
    dir=/sdcard/Android/data/app.wall/files/engine
    MSYS_NO_PATHCONV=1 adb shell mkdir -p "$dir"
    MSYS_NO_PATHCONV=1 adb push -q "$local_stage/WALL_API" "$dir/WALL_API" >/dev/null
    MSYS_NO_PATHCONV=1 adb push -q "$local_stage/libwallcore.so" "$dir/libwallcore.so.part" >/dev/null
    MSYS_NO_PATHCONV=1 adb shell mv -f "$dir/libwallcore.so.part" "$dir/libwallcore.so"
    MSYS_NO_PATHCONV=1 adb shell touch "$dir/libwallcore.so"
    # Wall ends its process for the swap (never twice within 12 s); Android starts the wallpaper again.
    MSYS_NO_PATHCONV=1 adb shell am broadcast -n app.wall/.core.EngineSwap >/dev/null ||
      finish failed "Pushed, but Wall didn't take the restart call: it runs the new engine at its next start."
    finish done "🤖 Engine $commit sent to Wall in $((SECONDS - start)) s: the wallpaper restarts with it."
    ;;
  *) echo "Unknown app $app: oryx-win, swipely or Wall." >&2; exit 2 ;;
esac
