#!/usr/bin/env bash
# Sends an engine to one app: puts what the app takes (the Rust source or engine.aar) in it: on its
# main with --tested, or, when the app has to change for it, on branch engine-sync with a PR, which the
# app's own project builds. It never builds or tests: the library comes from the engine's one build
# (phone-engine.yml), the same "Update engine" gets. Nothing runs it by itself, a release neither: the
# engine-release skill says when. The PC runs it; sync-engine.yml does in CI.
# A released engine's PR is named "Engine <version>". With --test it is an engine that isn't merged here yet,
# for Olex to test in the app: "TEST Engine <version>: don't merge" (agent-merge refuses a TEST PR).
# Sending the release then takes the TEST off, and leaves the PR's commits alone if the engine is the one
# tested, so the build Olex tested is the one he merges.
#   engine/send.sh [--tested | --test] <app> [<app checkout>]
#     <app>           oryx-win, swipely or Wall (its row in engine/apps.json gives the kind and folder)
#     <app checkout>  a clone of the app; default ../<app> next to this repo. It is only fetched:
#                     the work happens in a worktree in its build/engine-sync, so the checkout's
#                     own branch and changes are never touched.
#     --tested        Olex tested this released engine with "Update engine": it goes straight to the app's
#                     main. When the app has to change for it (the API number changed since the app's
#                     engine, or tools/app-change.sh names the app), he couldn't have tested it that way,
#                     so it gets the PR all the same
#     --test          send this branch's engine for a test, before its merge, once agent-build ci built
#                     it. Without it, only a released version is sent (engine/release.sh release)
# This repo must be on the commit to send: for a release, one of main's own, and the one its version's
# tag is on (engine/release.sh checks both).
# One engine at a time in an app: a test goes on top of a release that waits in the PR, when the branch
# has that release in it. Another branch's test isn't replaced.
# gh needs push and PR rights in the app: in CI the sync token (GH_TOKEN), on the PC Olex's login.
# Never force-pushes: an old engine-sync with no open PR is kept as history under the new one.
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "send.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

test=""
tested=""
while [ $# -gt 0 ]; do
  case "$1" in
    --test) test=--test ;;
    --tested) tested=1 ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
  shift
done
[ -z "$test" ] || [ -z "$tested" ] || { echo "--test is for an engine before its release, --tested for a released one." >&2; exit 2; }
app="${1:?usage: engine/send.sh [--tested | --test] <oryx-win|swipely|Wall> [<app checkout>]}"
checkout="$(cd "${2:-$repo/../$app}" && pwd)"

row="$(bash "$repo/tools/apps.sh" engine | grep "^[^ ]*/$app ")" || { echo "$app isn't in engine/apps.json" >&2; exit 1; }
read -r slug kind dest <<<"$row"

sha="$(git -C "$repo" rev-parse HEAD)"
version="$(tr -d ' \r\n' <"$here/VERSION")"
tag="engine-v$version"
state="$(bash "$here/release.sh" check $test)"
[ "$state" != new ] || { echo "$tag isn't released yet: engine/release.sh release does that." >&2; exit 1; }

if [ -n "$test" ]; then
  title="TEST Engine $version: don't merge"
  what="A test of $tag before its release, from oleroma/modules@$sha. Don't merge it: sending the release takes TEST off the title."
else
  title="Engine $version"
  what="The shared engine $tag from oleroma/modules@$sha."
fi
body="$what It is in \`$dest\`, sent by modules' engine/send.sh; don't edit it here. If the app needs changes for it, add them to this PR as commits: the next sync adds on top of them. Build, test and merge it here, as any feature."

# The app's side, in a worktree under its build/ folder.
work="$checkout/build/engine-sync"
# All of the app's history: a shallow clone, as CI makes, can't join an old engine-sync to main.
if [ "$(git -C "$checkout" rev-parse --is-shallow-repository)" = true ]; then
  git -C "$checkout" fetch -q --unshallow origin
fi
git -C "$checkout" fetch -q origin main
pr="$(gh api "repos/$slug/pulls?head=${slug%%/*}:engine-sync&state=open" --jq '.[0] // empty | "\(.number) \(.title)"')"
open="${pr%% *}"
if [ -n "$tested" ] && [ -n "$open" ]; then
  echo "$app's PR #$open (${pr#* }) isn't merged yet: merge or close it, then send this one." >&2
  exit 1
fi
has_branch=0
git -C "$checkout" fetch -q origin engine-sync 2>/dev/null && has_branch=1
if [ ! -d "$work/.git" ] && [ ! -f "$work/.git" ]; then
  mkdir -p "$checkout/build"
  git -C "$checkout" worktree add -q --detach "$work" origin/main
fi
cd "$work"
git reset -q --hard
git clean -fdq
# The number the app and its engine agree on, at a modules commit; empty when this clone lacks it.
api_at() {
  if [ "$kind" = aar ]; then
    git -C "$repo" show "$1:engine/android/API" 2>/dev/null | sed -nE 's/^([0-9]+) .*/\1/p'
  else
    git -C "$repo" show "$1:engine/rust/src/pack.rs" 2>/dev/null | sed -nE 's/^pub const API: u32 = ([0-9]+);.*/\1/p'
  fi
}
if [ -n "$open" ]; then
  # A sync PR is open: the app's thread may have added its own commits to it. Build on it.
  git checkout -q --detach origin/engine-sync
else
  # None open: start from the app's main, keeping any old engine-sync as an ancestor so the push
  # needs no force.
  git checkout -q --detach origin/main
  if [ "$has_branch" = 1 ] && ! git merge-base --is-ancestor origin/engine-sync HEAD; then
    git merge -q -s ours --no-edit -m "Start engine-sync again from main" origin/engine-sync
  fi
fi
# The engine in the app now, by the commit in its ENGINE_VERSION.
had="$(grep -oE '[0-9a-f]{40}' "$dest/ENGINE_VERSION" 2>/dev/null | head -n 1 || true)"
if [ -n "$open" ] && { [ -n "$test" ] || [[ "${pr#* }" == TEST* ]]; } &&
  ! git -C "$repo" merge-base --is-ancestor "${had:-none}" "$sha" 2>/dev/null; then
  if [[ "${pr#* }" != TEST* ]]; then
    echo "$app's PR #$open (${pr#* }) holds an engine this branch doesn't have: take main into the branch, then send the test." >&2
    exit 1
  fi
  echo "$app's PR #$open tests another branch's engine (${had:-unknown}): close that PR, then send this one." >&2
  exit 1
fi
if [ -n "$had" ] && bash "$repo/tools/same-module.sh" engine "$had" "$sha"; then
  if [ -z "$open" ]; then
    echo "result: done"
    echo "$app's main already has $tag."
    exit 0
  fi
else
  # Made here only, so an app that has this engine needs nothing made.
  new="$(mktemp -d)"
  trap 'rm -rf "$new"' EXIT
  bash "$here/release.sh" pack "$new/engine" "$kind"
  rm -rf "$dest"
  mkdir -p "$dest"
  cp -rT "$new/engine" "$dest"
  git add -A "$dest"
  git commit -q -m "Engine $version: ${test:+test, }sync from oleroma/modules ($sha)"
  if [ -n "$tested" ]; then
    api="$(api_at "$sha" || true)"
    changes="$(bash "$repo/tools/app-change.sh" "$sha" "${had:-none}")"
    if [ -n "$api" ] && [ "$(api_at "${had:-none}" || true)" = "$api" ] && ! grep -qx "$app" <<<"$changes"; then
      # From the app's own main, without the old engine-sync's history. Refused when main moved
      # meanwhile: then run this again.
      git push -q origin "$(git commit-tree "HEAD^{tree}" -p origin/main -m "Engine $version, tested by Olex: sync from oleroma/modules ($sha)"):refs/heads/main"
      echo "status: 📦 Engine $version is on $app's main"
      echo "result: done"
      exit 0
    fi
    echo "$app has to change for this engine, so \"Update engine\" couldn't test it there: it goes in a PR."
  fi
  git push -q origin HEAD:refs/heads/engine-sync
fi

if [ -n "$open" ]; then
  gh api -X PATCH "repos/$slug/pulls/$open" -f title="$title" -f body="$body" >/dev/null
  url="$(gh api "repos/$slug/pulls/$open" --jq .html_url)"
else
  url="$(gh api "repos/$slug/pulls" -f title="$title" -f head=engine-sync -f base=main -f body="$body" --jq .html_url)"
fi
echo "$app has $tag on engine-sync: $url"
echo "status: 📦 Engine $version waits in $app: [PR]($url)"
echo "result: done"
