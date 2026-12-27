#!/usr/bin/env bash
# Releases the engine: tests and builds it, tags it, and has it published for the apps' "Update
# engine". It touches no app: engine/send.sh sends an engine into one, only when it is run for that.
# The PC runs "release"; sync-engine.yml runs its steps in CI.
#   engine/release.sh release                the whole release of this commit: check, build unless it is
#                                            ready, tag
#   engine/release.sh check                  is this commit fit to release? Prints "new", or
#                                            "released" when engine-v<VERSION> is already on it
#   engine/release.sh check --test           is it fit to test in the apps before the merge? Prints "test"
#   engine/release.sh tested                 did the full checks pass on this very engine? Prints "yes"
#                                            or "no"
#   engine/release.sh ready                  "yes" when the full checks passed on this very engine and
#                                            phone-engine.yml built it already (engine/build.sh, on the
#                                            branch): the release publishes those files. Else "no"
#   engine/release.sh build [--test] <folder> [<kind>]
#                                            tests the engine, unless the full checks did (or
#                                            ENGINE_TESTED=yes says so), then makes what the apps take:
#                                            <folder>/source (the Rust source) and <folder>/aar
#                                            (engine.aar). With <kind>, only that one
#   engine/release.sh tag <commit>           marks <commit> as its version's release on GitHub, and
#                                            starts phone-engine.yml on it (engine/PHONE-UPDATES.md),
#                                            which builds only what isn't built yet. Only when the
#                                            engine is ready, or after a build of every kind. Does
#                                            nothing when the commit is released already
# A release is one of main's own commits, with no uncommitted changes in engine/. A test (--test) can
# be any branch's commit, with a version that isn't released yet: it is never tagged.
set -Eeuo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "release.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
# How many of the newest commits may hold the full checks of this engine.
CHECKED_COMMITS=30
usage="usage: engine/release.sh release | check [--test] | tested | ready | build [--test] <folder> [source|aar] | tag <commit>"

fail() {
  echo "$1" >&2
  exit 1
}

tag_of() {
  echo "engine-v$(git -C "$repo" show "$1:engine/VERSION" | tr -d ' \r\n')"
}

# The commit a tag is on, empty without the tag. Asked of GitHub, since a tag can also be left over in
# this clone. An annotated tag has a second line, its commit.
tagged_commit() {
  git -C "$repo" ls-remote origin "refs/tags/$1" "refs/tags/$1^{}" | tail -n 1 | cut -f 1
}

# check [--test]
check() {
  local sha tag tagged
  sha="$(git -C "$repo" rev-parse HEAD)"
  tag="$(tag_of "$sha")"
  [ -z "$(git -C "$repo" status --porcelain -- engine)" ] || fail "engine/ has uncommitted changes: commit them first."
  tagged="$(tagged_commit "$tag")"
  if [ "${1:-}" = --test ]; then
    [ -z "$tagged" ] || fail "$tag is released already: bump engine/VERSION before testing the new engine."
    echo test
    return
  fi
  git -C "$repo" fetch -q origin +refs/heads/main:refs/remotes/origin/main
  # main's own commits only: a branch's commit isn't what main held, even once the branch is merged.
  git -C "$repo" rev-list --first-parent origin/main | grep -x "$sha" >/dev/null ||
    fail "$sha isn't one of main's commits: a release is sent from main, after the merge."
  case "$tagged" in
    "") echo new ;;
    "$sha") echo released ;;
    *) fail "$tag is on another commit, $tagged: check that one out to send it again, or bump engine/VERSION." ;;
  esac
}

# The full checks run every test a build does, and mark the commit they passed on: this one, or one shortly
# before it, such as the branch's last before main was merged into it. That counts while engine/ is the
# same in both, to the byte. When GitHub can't say, it is "no".
tested() {
  local commit engine
  engine="$(git -C "$repo" rev-parse HEAD:engine)"
  for commit in $(git -C "$repo" rev-list -n "$CHECKED_COMMITS" HEAD); do
    [ "$(git -C "$repo" rev-parse "$commit:engine")" = "$engine" ] || continue
    if [ "$(gh api "repos/oleroma/modules/commits/$commit/status" \
      --jq 'any(.statuses[]; .context == "full-check" and .state == "success")' 2>/dev/null)" = true ]; then
      echo yes
      return
    fi
  done
  echo no
}

ready() {
  if [ "${ENGINE_TESTED:-$(tested)}" = yes ] && [ -n "$(bash "$here/phone.sh" built phone)" ] &&
    [ -n "$(bash "$here/phone.sh" built windows)" ]; then
    echo yes
  else
    echo no
  fi
}

build_source() {
  bash "$here/sync.sh" "$1"
}

build_aar() {
  local out="$1" sha part name
  sha="$(git -C "$repo" rev-parse HEAD)"
  mkdir -p "$out"
  bash "$here/android/build-aar.sh" "$out/engine.aar"
  echo "$(tag_of "$sha") ($sha)" >"$out/ENGINE_VERSION"
  # The reference scenes and swipely's traces, for the app's on-device checks (not packaged).
  for part in "$here"/spec/*/; do
    name="$(basename "$part")"
    [ "$name" = refgen ] && continue
    mkdir -p "$out/spec/$name"
    cp "$part"*.txt "$part"*.csv "$part"SOURCE "$out/spec/$name/" 2>/dev/null || true
  done
  printf '%s\n' "# engine (built)" "" \
    "engine.aar is the shared engine from oleroma/modules (version and commit in ENGINE_VERSION), built there:" \
    "the engine and its JNI bridge for arm64-v8a, and the Java classes (oleroma.engine.*)." \
    "spec/ holds the reference scenes and swipely's own traces for them, for on-device checks (not packaged)." \
    "Don't change it here: change the engine in modules; it comes here in a PR named \"Engine <version>\", when one is asked for." \
    >"$out/README.md"
}

# build <test: --test or empty> <folder> [<kind>]
build() {
  local out="$2" kind="${3:-}"
  check "$1" >/dev/null
  if [ "${ENGINE_TESTED:-$(tested)}" = yes ]; then
    echo "The full checks passed on this engine: not testing it again."
  else
    (cd "$here/rust" && cargo test --quiet)
    bash "$here/android/test-host.sh"
  fi
  case "$kind" in
    source) build_source "$out/source" ;;
    aar) build_aar "$out/aar" ;;
    "")
      build_source "$out/source"
      build_aar "$out/aar"
      ;;
    *) fail "No engine kind $kind: source or aar." ;;
  esac
}

# tag <commit>
tag() {
  local tag tagged
  tag="$(tag_of "$1")"
  tagged="$(tagged_commit "$tag")"
  if [ "$tagged" = "$(git -C "$repo" rev-parse "$1")" ]; then
    echo "$tag is released already."
    return
  fi
  # Straight to GitHub, so a failed push leaves no tag here. It refuses to move an existing one.
  git -C "$repo" push -q origin "$1:refs/tags/$tag"
  echo "Released $tag"
  # The apps' "Update engine" gets it too. The release stands without it.
  gh api -X POST repos/oleroma/modules/actions/workflows/phone-engine.yml/dispatches -f ref="$tag" >/dev/null ||
    echo "The apps' download didn't start building: start phone-engine.yml on $tag by hand." >&2
}

release() {
  local state
  state="$(check)"
  if [ "$state" = new ] && [ "$(ready)" = yes ]; then
    echo "This engine is tested and built already: releasing that build."
  elif [ "$state" = new ]; then
    out="$(mktemp -d)"
    trap 'rm -rf "$out"' EXIT
    build "" "$out"
  fi
  tag "$(git -C "$repo" rev-parse HEAD)"
  echo "result: done"
}

case "${1:-}" in
  release) release ;;
  check) check "${2:-}" ;;
  tested) tested ;;
  ready) ready ;;
  build)
    shift
    test=""
    if [ "${1:-}" = --test ]; then test=--test; shift; fi
    build "$test" "${1:?$usage}" "${2:-}"
    ;;
  tag)
    tag "${2:?$usage}"
    ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
