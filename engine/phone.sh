#!/usr/bin/env bash
# The phone's engine as a signed download (engine/PHONE-UPDATES.md). Run by phone-engine.yml.
#   engine/phone.sh build <folder>                       builds libengine_jni.so (arm64) into it
#   engine/phone.sh sign <folder> <build number> <ref>   names the library after the build, and writes
#                                                        engine.txt: what it is, and the signature.
#                                                        The private key (PEM) is in ENGINE_SIGNING_KEY
#   engine/phone.sh publish <folder>                     puts both on the engine-live release
set -Eeuo pipefail
trap 'echo "phone.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
SLUG=oleroma/modules
RELEASE=engine-live
ABI=arm64-v8a
# The manifest's own layout: goes up when an app that reads the old one couldn't read the new.
FORMAT=1
# Libraries kept on the release, so a phone that read engine.txt just before a new one still gets its file.
KEPT=5
usage="usage: engine/phone.sh build <folder> | sign <folder> <build number> <ref> | publish <folder>"
dir="${2:?$usage}"

build() {
  export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}"
  [ -n "$ANDROID_NDK_HOME" ] || { echo "Set ANDROID_NDK_HOME to an Android NDK." >&2; exit 1; }
  local out
  mkdir -p "$dir"
  dir="$(cd "$dir" && pwd)"
  out="$(mktemp -d)"
  (cd "$here/android" && cargo ndk -t "$ABI" -P 33 -o "$out" build --release --locked)
  cp "$out/$ABI/libengine_jni.so" "$dir/libengine_jni.so"
}

sign() {
  local build="$1" ref="$2" version api link kind file manifest signature
  [ -n "${ENGINE_SIGNING_KEY:-}" ] || { echo "No signing key: the secret ENGINE_SIGNING_KEY isn't set." >&2; exit 1; }
  version="$(tr -d ' \r\n' <"$here/VERSION")"
  api="$(grep -v '^#' "$here/android/API" | awk 'NF {print $1; exit}')"
  link="$(sed -n 's/^pub const API: u32 = \([0-9]*\);$/\1/p' "$here/rust/src/pack.rs")"
  if [ "$ref" = "engine-v$version" ]; then kind=release; else kind=test; fi
  file="libengine_jni-$build.so"
  mv "$dir/libengine_jni.so" "$dir/$file"
  manifest="$(jq -cn --argjson format "$FORMAT" --argjson build "$build" --argjson api "$api" --argjson link "$link" \
    --arg version "$version" --arg kind "$kind" --arg ref "$ref" --arg abi "$ABI" --arg file "$file" \
    --arg commit "$(git -C "$here" rev-parse HEAD)" --arg built "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --argjson size "$(wc -c <"$dir/$file")" --arg sha256 "$(sha256sum "$dir/$file" | cut -d ' ' -f 1)" \
    '{format: $format, build: $build, version: $version, kind: $kind, ref: $ref, commit: $commit,
      built: $built, api: $api, link: $link, abi: $abi, file: $file, size: $size, sha256: $sha256}')"
  # The key is read from a pipe, never written to disk.
  signature="$(printf '%s' "$manifest" | openssl dgst -sha256 -sign <(printf '%s\n' "$ENGINE_SIGNING_KEY") | base64 -w 0)"
  # An app holds the public key: a signature by any other key would only be refused on the phone.
  printf '%s' "$manifest" | openssl dgst -sha256 -verify "$here/android/phone-engine.pub" \
    -signature <(printf '%s' "$signature" | base64 -d) >/dev/null ||
    { echo "ENGINE_SIGNING_KEY isn't the key of engine/android/phone-engine.pub." >&2; exit 1; }
  printf '%s\n%s\n' "$manifest" "$signature" >"$dir/engine.txt"
  cat "$dir/engine.txt"
}

publish() {
  local file
  file="$(sed -n 1p "$dir/engine.txt" | jq -r .file)"
  gh release view "$RELEASE" -R "$SLUG" >/dev/null 2>&1 ||
    gh release create "$RELEASE" -R "$SLUG" --prerelease --title "Engine for the phone" \
      --notes "The newest engine library for Swipely's and Wall's \"Update engine\", signed. The apps download it themselves: see engine/PHONE-UPDATES.md."
  # The library first: engine.txt never names a file that isn't there yet.
  gh release upload "$RELEASE" "$dir/$file" -R "$SLUG"
  gh release upload "$RELEASE" "$dir/engine.txt" -R "$SLUG" --clobber
  gh release view "$RELEASE" -R "$SLUG" --json assets --jq '.assets[].name' |
    grep '^libengine_jni-[0-9]*\.so$' | sort -t - -k 2 -n -r | tail -n "+$((KEPT + 1))" |
    while read -r old; do gh release delete-asset "$RELEASE" "$old" -R "$SLUG" --yes; done
}

case "$1" in
  build) build ;;
  sign) sign "${3:?$usage}" "${4:?$usage}" ;;
  publish) publish ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
