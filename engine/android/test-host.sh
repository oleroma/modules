#!/usr/bin/env bash
# Builds the bridge for this computer and runs every part's reference scenes through the Java classes apps use.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/target/host-test"
cargo build --quiet --manifest-path "$here/Cargo.toml"
rm -rf "$out" && mkdir -p "$out/classes"
javac --release 17 -d "$out/classes" $(find "$here/stubs" "$here/java" "$here/test" -name '*.java')
cp "$here/../rust/src/look/goo.agsl" "$out/classes/oleroma/engine/goo.agsl"
lib="$here/target/debug"
java -Djava.library.path="$lib" -cp "$out/classes" BodyReference "$here/../spec/body"
java -Djava.library.path="$lib" -cp "$out/classes" WorkReference
java -Djava.library.path="$lib" -cp "$out/classes" RestartReference
java -Djava.library.path="$lib" -cp "$out/classes" DotReference
java -Djava.library.path="$lib" -cp "$out/classes" MenuReference
java -Djava.library.path="$lib" -cp "$out/classes" RowsReference
java -cp "$out/classes" oleroma.engine.EngineUpdateReference "$here/phone-engine.pub"
# An app built before a class of the optional calls came still loads the engine.
mkdir -p "$out/older" && cp -r "$out/classes/." "$out/older" && rm "$out/older/oleroma/engine/Work"*.class "$out/older/oleroma/engine/Restart\$J.class"
java -Djava.library.path="$lib" -cp "$out/older" ProfileReference
java -Djava.library.path="$lib" -cp "$out/classes" TrailReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" FeedbackReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" FluidReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" SloshReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" SoundPlayReference
java -Djava.library.path="$lib" -cp "$out/classes" FrameReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" GovernorReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" ProfileReference
java -Djava.library.path="$lib" -cp "$out/classes" DomeReference
java -cp "$out/classes" LookReference "$here/../rust/src/look"
for c in taken old api downloaded broken; do
  java -cp "$out/classes" EngineFileReference "$(ls "$lib"/libengine_jni.so "$lib"/engine_jni.dll 2>/dev/null | head -1)" "$here/../rust/src/look" "$c"
done
