#!/usr/bin/env bash
# Regenerates spec/body/*.csv and spec/trail/*.csv from swipely's own Kotlin.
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
cp "$here/build/swipely/SOURCE" "$here/../body/SOURCE"
cp "$here/build/swipely/SOURCE" "$here/../trail/SOURCE"
