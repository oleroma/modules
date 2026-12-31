#!/usr/bin/env bash
# The engine as a signed download, for the phone and for Windows (engine/PHONE-UPDATES.md). Run by
# phone-engine.yml.
#   engine/phone.sh build <folder>                       builds the phone's libengine_jni.so (arm64) into it
#   engine/phone.sh build-windows <folder>               builds Windows' engine_dll.dll into it
#   engine/phone.sh built <phone|windows>                prints the run that already built this
#                                                        very engine, nothing without one. Its library is
#                                                        published, or sent to an app, instead of building one
#   engine/phone.sh next-build                           prints the next build number: one more than the
#                                                        highest published. Not the run's number: runs of
#                                                        phone-engine.yml and fallback.yml count apart, and an
#                                                        app only takes a higher number than it has
#   engine/phone.sh sign <folder> <build number> <ref>   names each library there after the build, and writes
#                                                        its text (engine.txt, engine-windows.txt): what
#                                                        it is, and the signature. The private key (PEM)
#                                                        is in ENGINE_SIGNING_KEY
#   engine/phone.sh publish <folder>                     puts them all on the engine-live release
set -Eeuo pipefail
trap 'echo "phone.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
SLUG=oleroma/modules
RELEASE=engine-live
ABI=arm64-v8a
WINDOWS_ABI=x86_64-windows
# The manifest's own layout: goes up when an app that reads the old one couldn't read the new.
FORMAT=1
# Libraries of each kind kept on the release, so an app that read the text just before a new one still gets its file.
KEPT=5
usage="usage: engine/phone.sh build <folder> | build-windows <folder> | built <phone|windows> | next-build | sign <folder> <build number> <ref> | publish <folder>"
dir="${2:-}"
[ -n "$dir" ] || [ "${1:-}" = next-build ] || { echo "$usage" >&2; exit 2; }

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

build_windows() {
  mkdir -p "$dir"
  (cd "$here/dll" && cargo build --release --locked)
  cp "${CARGO_TARGET_DIR:-$here/dll/target}/release/engine_dll.dll" "$dir/engine_dll.dll"
}

# built <phone|windows>: the engine of a commit this one holds counts while what the library is made of is
# the same in both. When GitHub can't say, it fails: "none" would build the engine again.
built() {
  local kind="$1" runs run commit workflow passed
  runs="$(gh api "repos/$SLUG/actions/artifacts?name=engine-$kind&per_page=100" --jq '.artifacts[]
    | select((.expired | not) and .workflow_run.head_repository_id == .workflow_run.repository_id)
    | "\(.workflow_run.id) \(.workflow_run.head_sha)"')" || { echo "GitHub can't say what is built: try again." >&2; return 1; }
  while read -r run commit; do
    [ -n "$run" ] || continue
    git -C "$repo" merge-base --is-ancestor "$commit" HEAD 2>/dev/null || continue
    same_library "$kind" "$commit" || continue
    # A file of the same name from another workflow doesn't count, nor one whose tests failed. One that was
    # only not published does, or whose last ping to Pipe failed or hasn't run yet.
    # (fallback.yml calls phone-engine.yml, whose jobs are then named "engine / <job>".)
    workflow="$(gh api "repos/$SLUG/actions/runs/$run" --jq .path)"
    case "$workflow" in .github/workflows/phone-engine.yml | .github/workflows/fallback.yml) ;; *) continue ;; esac
    passed="$(gh api "repos/$SLUG/actions/runs/$run/jobs" \
      --jq '[.jobs[] | select(.name | test("(^| / )(publish|ended)$") | not) | .conclusion] | all(. == "success" or . == "skipped")')"
    [ "$passed" = true ] || continue
    echo "$run"
    return
  done <<<"$runs"
}

# same_library <phone|windows> <commit>: is the library made of the same in that commit and this one?
same_library() {
  bash "$repo/tools/same-module.sh" engine "$2" HEAD || return 1
  # Windows' library is engine/dll, which same-module.sh leaves out.
  [ "$1" = phone ] || git -C "$repo" diff --quiet "$2" HEAD -- engine/dll ':!engine/dll/*.md'
}

next_build() {
  local names newest
  names="$(gh release view "$RELEASE" -R "$SLUG" --json assets --jq '.assets[].name')"
  newest="$(sed -n 's/^libengine_jni-\([0-9]*\)\.so$/\1/p; s/^engine-\([0-9]*\)\.dll$/\1/p' <<<"$names" | sort -n | tail -n 1)"
  [ -n "$newest" ] || { echo "No engine on the $RELEASE release to count on from." >&2; return 1; }
  echo "$((newest + 1))"
}

sign() {
  local build="$1" ref="$2" version api link kind signed=0
  [ -n "${ENGINE_SIGNING_KEY:-}" ] || { echo "No signing key: the secret ENGINE_SIGNING_KEY isn't set." >&2; exit 1; }
  version="$(tr -d ' \r\n' <"$here/VERSION")"
  api="$(grep -v '^#' "$here/android/API" | awk 'NF {print $1; exit}')"
  link="$(sed -n 's/^pub const API: u32 = \([0-9]*\);$/\1/p' "$here/rust/src/pack.rs")"
  if [ "$ref" = "engine-v$version" ]; then kind=release; else kind=test; fi
  if [ -f "$dir/libengine_jni.so" ]; then
    sign_one libengine_jni.so "libengine_jni-$build.so" engine.txt "$ABI" "$api"
    signed=1
  fi
  # Oryx calls the library's table alone, so its api is the table's too.
  if [ -f "$dir/engine_dll.dll" ]; then
    sign_one engine_dll.dll "engine-$build.dll" engine-windows.txt "$WINDOWS_ABI" "$link"
    signed=1
  fi
  [ "$signed" = 1 ] || { echo "No library to sign in $dir." >&2; exit 1; }
}

# sign_one <library> <its published name> <its text> <abi> <api>, with sign's own values.
sign_one() {
  local file="$2" text="$3" abi="$4" api="$5" manifest signature
  mv "$dir/$1" "$dir/$file"
  manifest="$(jq -cn --argjson format "$FORMAT" --argjson build "$build" --argjson api "$api" --argjson link "$link" \
    --arg version "$version" --arg kind "$kind" --arg ref "$ref" --arg abi "$abi" --arg file "$file" \
    --arg commit "$(git -C "$here" rev-parse HEAD)" --arg built "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --argjson size "$(wc -c <"$dir/$file")" --arg sha256 "$(sha256sum "$dir/$file" | cut -d ' ' -f 1)" \
    '{format: $format, build: $build, version: $version, kind: $kind, ref: $ref, commit: $commit,
      built: $built, api: $api, link: $link, abi: $abi, file: $file, size: $size, sha256: $sha256}')"
  # The key is read from a pipe, never written to disk.
  signature="$(printf '%s' "$manifest" | openssl dgst -sha256 -sign <(printf '%s\n' "$ENGINE_SIGNING_KEY") | base64 -w 0)"
  # An app holds the public key: a signature by any other key would only be refused there.
  printf '%s' "$manifest" | openssl dgst -sha256 -verify "$here/android/phone-engine.pub" \
    -signature <(printf '%s' "$signature" | base64 -d) >/dev/null ||
    { echo "ENGINE_SIGNING_KEY isn't the key of engine/android/phone-engine.pub." >&2; exit 1; }
  printf '%s\n%s\n' "$manifest" "$signature" >"$dir/$text"
  cat "$dir/$text"
}

publish() {
  local text file texts=()
  for text in engine.txt engine-windows.txt; do
    if [ -f "$dir/$text" ]; then texts+=("$dir/$text"); fi
  done
  [ "${#texts[@]}" -gt 0 ] || { echo "Nothing signed in $dir." >&2; exit 1; }
  # The libraries first: a text never names a file that isn't there yet.
  for text in "${texts[@]}"; do
    file="$(sed -n 1p "$text" | jq -r .file)"
    gh release upload "$RELEASE" "$dir/$file" -R "$SLUG"
  done
  gh release upload "$RELEASE" "${texts[@]}" -R "$SLUG" --clobber
  prune '^libengine_jni-[0-9]*\.so$'
  prune '^engine-[0-9]*\.dll$'
}

# prune <names>: deletes the oldest libraries of that name (a pattern) past the KEPT newest.
prune() {
  gh release view "$RELEASE" -R "$SLUG" --json assets --jq '.assets[].name' |
    { grep "$1" || true; } | sort -t - -k 2 -n -r | tail -n "+$((KEPT + 1))" |
    while read -r old; do gh release delete-asset "$RELEASE" "$old" -R "$SLUG" --yes; done
}

case "$1" in
  build) build ;;
  build-windows) build_windows ;;
  built)
    case "$2" in
      phone | windows) built "$2" ;;
      *) echo "$usage" >&2; exit 2 ;;
    esac
    ;;
  next-build) next_build ;;
  sign) sign "${3:?$usage}" "${4:?$usage}" ;;
  publish) publish ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
