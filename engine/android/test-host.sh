#!/usr/bin/env bash
# Builds the bridge for this computer and runs every part's reference scenes through the Java classes apps use.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/target/host-test"
cargo build --quiet --manifest-path "$here/Cargo.toml"
rm -rf "$out" && mkdir -p "$out/classes"
javac --release 17 -d "$out/classes" $(find "$here/stubs" "$here/java" "$here/test" -name '*.java')
lib="$here/target/debug"
java -Djava.library.path="$lib" -cp "$out/classes" BodyReference "$here/../spec/body"
java -Djava.library.path="$lib" -cp "$out/classes" TrailReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" FeedbackReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" FluidReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" SloshReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" SoundReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" BankReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" FrameReference "$here/../spec"
java -Djava.library.path="$lib" -cp "$out/classes" GovernorReference "$here/../spec"
