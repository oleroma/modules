#!/usr/bin/env bash
# Sends an engine to one app: tests it, builds what the app takes (the Rust source or engine.aar),
# puts it in the app on branch engine-sync, pushes, opens or updates that branch's PR, and starts the
# app's own CI build of it. The PC runs it for each app; sync-engine.yml does in CI, with --built.
# A release's PR is named "Engine <version>". With --test it is an engine that isn't merged here yet,
# for Olex to test in the app: "TEST Engine <version>: don't merge" (agent-merge refuses a TEST PR).
# The release then takes the TEST off, and leaves the PR's commits alone if the engine is the one
# tested, so the build Olex tested is the one he merges.
#   engine/send.sh [--test | --tag] [--built <folder>] <app> [<app checkout>]
#     <app>           oryx-win, swipely or Wall (its row in engine/apps.json gives the kind and folder)
#     <app checkout>  a clone of the app; default ../<app> next to this repo. It is only fetched:
#                     the work happens in a worktree in its build/engine-sync, so the checkout's
#                     own branch and changes are never touched.
#     --tag           release a new version: once it is tested and built for every app, tag it
#                     engine-v<VERSION>. Without it, a version with no tag isn't sent.
#     --test          send this branch's engine for a test, before its merge. Never tags
#     --built         send what engine/release.sh build made in <folder>, already tested
# This repo must be on the commit to send: for a release, one of main's own, and the one its version's
# tag is on (engine/release.sh checks both).
# One engine at a time in an app: a PR that holds a release, or another branch's test, isn't replaced.
# gh needs push, PR and Actions rights in the app: in CI the sync token (GH_TOKEN), on the PC Olex's login.
# Never force-pushes: an old engine-sync with no open PR is kept as history under the new one.
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "send.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

tag_it=0
test=""
built=""
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) tag_it=1 ;;
    --test) test=--test ;;
    --built) built="$(cd "${2:?--built needs a folder}" && pwd)"; shift ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
  shift
done
[ -z "$test" ] || [ "$tag_it" = 0 ] || { echo "--test never tags: leave --tag out." >&2; exit 2; }
app="${1:?usage: engine/send.sh [--test | --tag] [--built <folder>] <oryx-win|swipely|Wall> [<app checkout>]}"
checkout="$(cd "${2:-$repo/../$app}" && pwd)"

row="$(bash "$repo/tools/apps.sh" engine | grep "^[^ ]*/$app ")" || { echo "$app isn't in engine/apps.json" >&2; exit 1; }
read -r slug kind dest <<<"$row"

sha="$(git -C "$repo" rev-parse HEAD)"
version="$(tr -d ' \r\n' <"$here/VERSION")"
tag="engine-v$version"
state="$(bash "$here/release.sh" check $test)"
[ "$state" != new ] || [ "$tag_it" = 1 ] || { echo "$tag isn't released yet: --tag releases it." >&2; exit 1; }

if [ -z "$built" ]; then
  built="$(mktemp -d)"
  trap 'rm -rf "$built"' EXIT
  bash "$here/release.sh" build $test "$built" "$kind"
fi
new="$built/$kind"
[ -d "$new" ] || { echo "$built has no $kind for $app." >&2; exit 1; }
if [ "$state" = new ]; then bash "$here/release.sh" tag "$sha"; fi

if [ -n "$test" ]; then
  title="TEST Engine $version: don't merge"
  what="A test of $tag before its release, from oleroma/modules@$sha. Don't merge it: the release takes TEST off the title."
else
  title="Engine $version"
  what="The shared engine $tag from oleroma/modules@$sha."
fi
body="$what It is in \`$dest\`, sent by modules' engine/send.sh; don't edit it here. If the app needs changes for it, add them to this PR as commits: the next sync adds on top of them. Its CI build starts by itself; test and merge it as any feature."

# Starts the app's CI build of engine-sync, unless one of its newest commit has passed or is running.
start_build() {
  local ci="repos/$slug/actions/workflows/fallback.yml" runs
  if ! runs="$(gh api "$ci/runs?head_sha=$(git rev-parse HEAD)" --jq '[.workflow_runs[] | select(.status != "completed" or .conclusion == "success")] | length')" ||
    { [ "$runs" = 0 ] && ! gh api -X POST "$ci/dispatches" -f ref=engine-sync >/dev/null; }; then
    echo "The PR is open, but $app's CI build couldn't be started: the token needs Actions read and write there. Then run this again." >&2
    exit 1
  fi
  echo "status: 🔨☁️ $app builds Engine $version in its CI: [builds](https://github.com/$slug/actions/workflows/fallback.yml)"
}

# The app's side, in a worktree under its build/ folder.
work="$checkout/build/engine-sync"
# All of the app's history: a shallow clone, as CI makes, can't join an old engine-sync to main.
if [ "$(git -C "$checkout" rev-parse --is-shallow-repository)" = true ]; then
  git -C "$checkout" fetch -q --unshallow origin
fi
git -C "$checkout" fetch -q origin main
pr="$(gh api "repos/$slug/pulls?head=${slug%%/*}:engine-sync&state=open" --jq '.[0] // empty | "\(.number) \(.title)"')"
open="${pr%% *}"
if [ -n "$test" ] && [ -n "$open" ] && [[ "${pr#* }" != TEST* ]]; then
  echo "$app's PR #$open (${pr#* }) isn't merged yet: merge or close it, then send the test." >&2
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
if [ -n "$open" ] && [[ "${pr#* }" == TEST* ]] && ! git -C "$repo" merge-base --is-ancestor "${had:-none}" "$sha" 2>/dev/null; then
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
  rm -rf "$dest"
  mkdir -p "$dest"
  cp -rT "$new" "$dest"
  git add -A "$dest"
  git commit -q -m "Engine $version: ${test:+test, }sync from oleroma/modules ($sha)"
  git push -q origin HEAD:refs/heads/engine-sync
fi

if [ -n "$open" ]; then
  gh api -X PATCH "repos/$slug/pulls/$open" -f title="$title" -f body="$body" >/dev/null
  url="$(gh api "repos/$slug/pulls/$open" --jq .html_url)"
else
  url="$(gh api "repos/$slug/pulls" -f title="$title" -f head=engine-sync -f base=main -f body="$body" --jq .html_url)"
fi
echo "$app has $tag on engine-sync: $url"
start_build
echo "result: done"
