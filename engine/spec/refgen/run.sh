#!/usr/bin/env bash
# Regenerates the reference traces (spec/<part>/*.csv) from swipely's own Kotlin.
#   ./run.sh <swipely checkout>
# Needs a JDK and kotlinc (https://github.com/JetBrains/kotlin/releases) on PATH.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
swipely="${1:?usage: run.sh <swipely checkout>}"
rm -rf "$here/build" && mkdir -p "$here/build"
python3 "$here/extract.py" "$swipely" "$here/build/swipely"
kotlinc "$here/build/swipely"/*.kt "$here/src"/*.kt -include-runtime -d "$here/build/refgen.jar" 2>&1 | grep -v '^warning' || true
java -cp "$here/build/refgen.jar" refgen.BodyKt "$here/../body"
java -cp "$here/build/refgen.jar" refgen.TrailKt "$here/../trail"
java -cp "$here/build/refgen.jar" refgen.TapsKt "$here/../taps"
java -cp "$here/build/refgen.jar" refgen.FeedbackKt "$here/../feedback"
java -cp "$here/build/refgen.jar" refgen.FluidKt "$here/../fluid"
java -cp "$here/build/refgen.jar" refgen.SurfaceKt "$here/../slosh"
java -cp "$here/build/refgen.jar" refgen.SoundKt "$here/../sound"
java -cp "$here/build/refgen.jar" refgen.FrameKt "$here/../frame"
java -cp "$here/build/refgen.jar" refgen.ClickKt "$here/../click"
cp "$here/build/swipely/SOURCE" "$here/../body/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../trail/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../taps/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../feedback/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../fluid/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../slosh/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../sound/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../frame/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../click/SOURCE"
