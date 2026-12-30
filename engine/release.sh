#!/usr/bin/env bash
# Releases the engine: tags it, and has the build that was tested published for the apps' "Update
# engine". It builds nothing itself: phone-engine.yml is the only place an engine is built, once. It
# touches no app: engine/send.sh sends an engine into one, only when it is run for that.
# The PC runs it; sync-engine.yml does in CI.
#   engine/release.sh release                the whole release of this commit: check, have it built if it
#                                            isn't, tag. Refused until the full checks passed on it
#   engine/release.sh check                  is this commit fit to release? Prints "new", or
#                                            "released" when engine-v<VERSION> is already on it
#   engine/release.sh check --test           is it fit to test in the apps before the merge? Prints "test"
#   engine/release.sh tested                 did the full checks pass on this very engine? Prints "yes"
#                                            or "no"
#   engine/release.sh pack <folder> <kind>   makes what an app takes of this engine: its Rust source
#                                            (source), or engine.aar around the library phone-engine.yml
#                                            built (aar)
#   engine/release.sh tag <commit>           marks <commit> as its version's release on GitHub, and
#                                            starts phone-engine.yml on it (engine/PHONE-UPDATES.md),
#                                            which publishes the build. An engine that needs an app change
#                                            (tools/app-change.sh) isn't published. Does nothing when the
#                                            commit is released already
# A release is one of main's own commits, with no uncommitted changes in engine/. A test (--test) can
# be any branch's commit, with a version that isn't released yet: it is never tagged.
set -Eeuo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "release.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
# How many of the newest commits may hold the full checks of this engine.
CHECKED_COMMITS=30
# Seconds between two looks at a running build.
POLL="${ENGINE_BUILD_POLL:-15}"
usage="usage: engine/release.sh release | check [--test] | tested | pack <folder> <source|aar> | tag <commit>"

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

# same_engine <commit>: is the engine, for every app, the same there and here?
same_engine() {
  bash "$repo/tools/same-module.sh" engine "$1" HEAD &&
    git -C "$repo" diff --quiet "$1" HEAD -- engine/dll ':!engine/dll/*.md'
}

# The full checks mark the commit they passed on: this one, or one shortly before it, such as the
# branch's last before main was merged into it. That counts while the engine is the same in both. When
# GitHub can't say, it is "no".
tested() {
  local commit
  for commit in $(git -C "$repo" rev-list -n "$CHECKED_COMMITS" HEAD); do
    same_engine "$commit" || continue
    if [ "$(gh api "repos/oleroma/modules/commits/$commit/status" \
      --jq 'any(.statuses[]; .context == "full-check" and .state == "success")' 2>/dev/null)" = true ]; then
      echo yes
      return
    fi
  done
  echo no
}

# Is it built, for the phone and for Windows?
is_built() {
  local phone windows
  # (Stops here when GitHub can't say.)
  phone="$(bash "$here/phone.sh" built phone)" || exit 1
  windows="$(bash "$here/phone.sh" built windows)" || exit 1
  [ -n "$phone" ] && [ -n "$windows" ]
}

# Has phone-engine.yml build main's newest engine, without publishing it, and waits for it.
build_main() {
  local workflow="repos/oleroma/modules/actions/workflows/phone-engine.yml" sha since run="" url state
  sha="$(git -C "$repo" rev-parse origin/main)"
  since="$(date -u -d '1 minute ago' +%Y-%m-%dT%H:%M:%SZ)"
  gh api -X POST "$workflow/dispatches" -f ref=main -F "inputs[publish]=false" >/dev/null
  for _ in $(seq 20); do
    run="$(gh api "$workflow/runs?per_page=20" \
      --jq "[.workflow_runs[] | select(.head_sha == \"$sha\" and .created_at >= \"$since\")][0].id // empty")"
    [ -z "$run" ] || break
    sleep "$POLL"
  done
  [ -n "$run" ] || fail "Started the engine's build, but couldn't find its run: look for it in the repo's Actions."
  url="https://github.com/oleroma/modules/actions/runs/$run"
  echo "status: 🔨☁️ Building the engine: [CI run]($url)"
  while :; do
    state="$(gh api "repos/oleroma/modules/actions/runs/$run" --jq '"\(.status) \(.conclusion)"' || true)"
    case "$state" in completed*) break ;; esac
    sleep "$POLL"
  done
  [ "$state" = "completed success" ] || fail "status: ❌ Engine build failed: [CI run]($url)"
}

not_built="This engine isn't built yet, or its build isn't done: run agent-build ci on its branch, then this again."

# Nothing to build, but its tests must have passed: in the full checks, or with its build.
pack_source() {
  [ "$(tested)" = yes ] || [ -n "$(bash "$here/phone.sh" built phone)" ] || fail "$not_built"
  bash "$here/sync.sh" "$1"
}

pack_aar() {
  local out="$1" sha part name run library
  run="$(bash "$here/phone.sh" built phone)"
  [ -n "$run" ] || fail "$not_built"
  library="$(mktemp -d)"
  gh run download "$run" -R oleroma/modules -n engine-phone -D "$library"
  sha="$(git -C "$repo" rev-parse HEAD)"
  mkdir -p "$out"
  bash "$here/android/build-aar.sh" "$library/libengine_jni.so" "$out/engine.aar"
  rm -rf "$library"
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
    "Don't change it here: change the engine in modules; modules sends it here." \
    >"$out/README.md"
}

# pack <folder> <kind>. MODULES_TOKEN is for reading this repo's builds, where GH_TOKEN is the apps' (in
# sync-engine.yml).
pack() {
  [ -z "${MODULES_TOKEN:-}" ] || export GH_TOKEN="$MODULES_TOKEN"
  case "$2" in
    source) pack_source "$1" ;;
    aar) pack_aar "$1" ;;
    *) fail "No engine kind $2: source or aar." ;;
  esac
}

# tag <commit>
tag() {
  local tag tagged apps
  tag="$(tag_of "$1")"
  tagged="$(tagged_commit "$tag")"
  if [ "$tagged" = "$(git -C "$repo" rev-parse "$1")" ]; then
    echo "$tag is released already."
    return
  fi
  apps="$(bash "$repo/tools/app-change.sh" "$1")"
  # Straight to GitHub, so a failed push leaves no tag here. It refuses to move an existing one.
  git -C "$repo" push -q origin "$1:refs/tags/$tag"
  echo "Released $tag"
  if [ -n "$apps" ]; then
    echo "Not published for \"Update engine\": it needs a change in ${apps//$'\n'/, }."
    return
  fi
  # The apps' "Update engine" gets it too. The release stands without it.
  gh api -X POST repos/oleroma/modules/actions/workflows/phone-engine.yml/dispatches -f ref="$tag" >/dev/null ||
    echo "The apps' download wasn't started: start phone-engine.yml on $tag by hand." >&2
}

release() {
  local state
  state="$(check)"
  if [ "$state" = new ]; then
    [ "$(tested)" = yes ] ||
      fail "The full checks haven't passed on this engine: run them (agent-check), then this again."
    if is_built; then
      echo "This engine is built already: releasing that build."
    else
      build_main
      is_built || fail "main has moved on, so another engine was built: check out its newest commit, then run this again."
    fi
  fi
  tag "$(git -C "$repo" rev-parse HEAD)"
  echo "result: done"
}

case "${1:-}" in
  release) release ;;
  check) check "${2:-}" ;;
  tested) tested ;;
  pack) pack "${2:?$usage}" "${3:?$usage}" ;;
  tag)
    tag "${2:?$usage}"
    ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
