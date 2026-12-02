#!/usr/bin/env bash
# Builds the playground: the engine to WebAssembly, then one HTML page holding it, the dot's shader
# and the page's script, at <repo>/build/playground/index.html (a page with nothing to install: open
# it in Chrome or Edge, or publish it). The look's WGSL comes from the engine at run time.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
out="$repo/build/playground"
mkdir -p "$out"
rustup target list --installed | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
CARGO_TARGET_DIR="$repo/build/playground/target" cargo build --release --locked --target wasm32-unknown-unknown --manifest-path "$here/Cargo.toml"
wasm="$out/target/wasm32-unknown-unknown/release/playground.wasm"
python3 - "$here/web/index.html" "$here/web/host.wgsl" "$wasm" "$out/index.html" <<'PY'
import base64, sys
page, host, wasm, dest = sys.argv[1:]
html = open(page, encoding="utf-8").read()
wgsl = open(host, encoding="utf-8").read()
assert "</script" not in wgsl
html = html.replace("__HOST_WGSL__", wgsl).replace("__WASM_B64__", base64.b64encode(open(wasm, "rb").read()).decode())
open(dest, "w", encoding="utf-8").write(html)
print(f"wrote {dest} ({len(html) // 1024} KB)")
PY
