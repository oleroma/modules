#!/usr/bin/env bash
# Builds Goo lab, the engine in a web page: index.html, goolab.js and goolab_bg.wasm in
# <repo>/build/playground/page, to publish as they are (README.md says where).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
out="$repo/build/playground"
page="$out/page"
mkdir -p "$page"
rustup target list --installed | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
# The tool that writes goolab.js must be the version of the crate built in.
bindgen="$(sed -n 's/^wasm-bindgen = "=\(.*\)"/\1/p' "$here/Cargo.toml")"
if [ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $bindgen" ]; then
  cargo install wasm-bindgen-cli --version "$bindgen" --locked
fi
CARGO_TARGET_DIR="$out/target" cargo build --release --locked --target wasm32-unknown-unknown --manifest-path "$here/Cargo.toml"
wasm-bindgen --target web --no-typescript --out-name goolab --out-dir "$page" \
  "$out/target/wasm32-unknown-unknown/release/playground.wasm"
python3 - "$here/web/index.html" "$here/web/tests.json" "$page/index.html" <<'PY'
import json, sys
page, tests, dest = sys.argv[1:]
listed = json.dumps(json.load(open(tests, encoding="utf-8")), ensure_ascii=False).replace("<", "\\u003c")
html = open(page, encoding="utf-8").read().replace("__TESTS__", listed)
open(dest, "w", encoding="utf-8").write(html)
PY
ls -l "$page"
