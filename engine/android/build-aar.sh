#!/usr/bin/env bash
# Packs engine.aar, what an Android app takes: a phone library that is built already
# (phone-engine.yml's libengine_jni.so), and the Java classes apps call. It builds no Rust.
#   engine/android/build-aar.sh <libengine_jni.so> <output .aar>
# Needs a JDK. No Android Gradle plugin: an .aar is a zip of classes.jar, the manifest and the
# native library.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
usage="usage: engine/android/build-aar.sh <libengine_jni.so> <output .aar>"
library="$(realpath "${1:?$usage}")"
out="$(realpath -m "${2:?$usage}")"
work="$here/target/aar"

commit="$(git -C "$here" rev-parse HEAD)"
dirty="$(git -C "$here/.." status --porcelain -- rust android | head -1)"
version="$commit${dirty:+ (with uncommitted changes)}"

rm -rf "$work" && mkdir -p "$work/stubs" "$work/classes" "$work/aar/jni/arm64-v8a" "$work/gen/oleroma/engine"

cp "$library" "$work/aar/jni/arm64-v8a/libengine_jni.so"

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
