#!/usr/bin/env bash
# Builds engine.aar: the engine and its JNI bridge for arm64-v8a, and the Java classes apps call.
#   engine/android/build-aar.sh [<output .aar>]      (default: engine/android/target/engine.aar)
# Needs: cargo with the aarch64-linux-android target, cargo-ndk, an Android NDK (ANDROID_NDK_HOME
# or ANDROID_NDK_LATEST_HOME, as GitHub's runners have it), and a JDK. No Android Gradle plugin:
# an .aar is a zip of classes.jar, the manifest and the native library.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "${1:-$here/target/engine.aar}")"
work="$here/target/aar"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}"
# Else the newest NDK in the Android SDK (ANDROID_HOME, or where Android Studio puts it on Windows).
if [ -z "$ANDROID_NDK_HOME" ]; then
  sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-${LOCALAPPDATA:+$LOCALAPPDATA/Android/Sdk}}}"
  if [ -n "$sdk" ]; then
    if command -v cygpath >/dev/null; then sdk="$(cygpath -u "$sdk")"; fi
    ndk="$(ls -d "$sdk"/ndk/*/ 2>/dev/null | sort -V | tail -1)"
    if [ -n "$ndk" ]; then
      if command -v cygpath >/dev/null; then ndk="$(cygpath -w "$ndk")"; fi
      export ANDROID_NDK_HOME="${ndk%[/\\]}"
    fi
  fi
fi
[ -n "$ANDROID_NDK_HOME" ] || { echo "Set ANDROID_NDK_HOME to an Android NDK." >&2; exit 1; }
command -v cargo-ndk >/dev/null || { echo "Install cargo-ndk: cargo install cargo-ndk" >&2; exit 1; }

commit="$(git -C "$here" rev-parse HEAD)"
dirty="$(git -C "$here/.." status --porcelain -- rust android | head -1)"
version="$commit${dirty:+ (with uncommitted changes)}"

rm -rf "$work" && mkdir -p "$work/stubs" "$work/classes" "$work/aar/jni" "$work/gen/oleroma/engine"

# The native library, release, arm64 only. Linked against API 33 (every NDK has it; it runs on
# anything newer, swipely is minSdk 36).
(cd "$here" && cargo ndk -t arm64-v8a -P 33 -o "$work/aar/jni" build --release)

# The Java side, with the engine's version compiled in.
cat > "$work/gen/oleroma/engine/Version.java" <<JAVA
package oleroma.engine;

/** The modules commit this engine was built from. */
public final class Version {
    private Version() {}
    // Not a compile-time constant, so apps read it from the library at run time, not a copy baked in when they compiled.
    public static final String COMMIT = String.valueOf("$version");
}
JAVA
# The @CriticalNative / @FastNative marks are Android's own classes: compile against stand-ins
# (stubs/), and leave them out of the jar so the platform's are used.
javac --release 17 -d "$work/stubs" $(find "$here/stubs" -name '*.java')
javac --release 17 -cp "$work/stubs" -d "$work/classes" $(find "$here/java" "$work/gen" -name '*.java')
# The goo's look as AGSL, for GooLook (a resource in the jar).
cp "$here/../rust/src/look/goo.agsl" "$work/classes/oleroma/engine/goo.agsl"
jar --create --file "$work/aar/classes.jar" -C "$work/classes" .

cp "$here/AndroidManifest.xml" "$work/aar/"
cp "$here/proguard.txt" "$work/aar/proguard.txt"
: > "$work/aar/R.txt"
echo "$version" > "$work/aar/ENGINE_VERSION"
mkdir -p "$(dirname "$out")"
rm -f "$out"
(cd "$work/aar" && jar --create --file "$out" --no-manifest .)
echo "engine.aar $version -> $out ($(du -h "$out" | cut -f1))"
unzip -l "$out"
