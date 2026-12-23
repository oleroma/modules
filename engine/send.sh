#!/usr/bin/env bash
# Sends an engine release to one app: tests it, builds what the app takes (the Rust source or
# engine.aar), puts it in the app on branch engine-sync, pushes, and opens or updates that branch's
# PR, named "Engine <version>". The PC runs it for each app; sync-engine.yml does in CI, with --built.
#   engine/send.sh [--tag] [--built <folder>] <app> [<app checkout>]
#     <app>           oryx-win, swipely or Wall (its row in engine/apps.json gives the kind and folder)
#     <app checkout>  a clone of the app; default ../<app> next to this repo. It is only fetched:
#                     the work happens in a worktree in its build/engine-sync, so the checkout's
#                     own branch and changes are never touched.
#     --tag           release a new version: once it is tested and built for every app, tag it
#                     engine-v<VERSION>. Without it, a version with no tag isn't sent.
#     --built         send what engine/release.sh build made in <folder>, already tested
# This repo must be on the commit to send: one of main's own, and the one its version's tag is on
# (engine/release.sh checks both).
# gh needs push and PR rights in the app: in CI the sync token (GH_TOKEN), on the PC Olex's login.
# Never force-pushes: an old engine-sync with no open PR is kept as history under the new one.
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "send.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

tag_it=0
built=""
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) tag_it=1 ;;
    --built) built="$(cd "${2:?--built needs a folder}" && pwd)"; shift ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
  shift
done
app="${1:?usage: engine/send.sh [--tag] [--built <folder>] <oryx-win|swipely|Wall> [<app checkout>]}"
checkout="$(cd "${2:-$repo/../$app}" && pwd)"

row="$(bash "$repo/tools/apps.sh" engine | grep "^[^ ]*/$app ")" || { echo "$app isn't in engine/apps.json" >&2; exit 1; }
read -r slug kind dest <<<"$row"

sha="$(git -C "$repo" rev-parse HEAD)"
version="$(tr -d ' \r\n' <"$here/VERSION")"
tag="engine-v$version"
state="$(bash "$here/release.sh" check)"
[ "$state" = released ] || [ "$tag_it" = 1 ] || { echo "$tag isn't released yet: --tag releases it." >&2; exit 1; }

if [ -z "$built" ]; then
  built="$(mktemp -d)"
  trap 'rm -rf "$built"' EXIT
  bash "$here/release.sh" build "$built" "$kind"
fi
new="$built/$kind"
[ -d "$new" ] || { echo "$built has no $kind for $app." >&2; exit 1; }
if [ "$state" = new ]; then bash "$here/release.sh" tag "$sha"; fi

# The app's side, in a worktree under its build/ folder.
work="$checkout/build/engine-sync"
# All of the app's history: a shallow clone, as CI makes, can't join an old engine-sync to main.
if [ "$(git -C "$checkout" rev-parse --is-shallow-repository)" = true ]; then
  git -C "$checkout" fetch -q --unshallow origin
fi
git -C "$checkout" fetch -q origin main
open="$(gh api "repos/$slug/pulls?head=${slug%%/*}:engine-sync&state=open" --jq '.[0].number // empty')"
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
rm -rf "$dest"
mkdir -p "$dest"
cp -rT "$new" "$dest"
git add -A "$dest"
if git diff --cached --quiet; then
  echo "result: done"
  if [ -n "$open" ]; then echo "$app already has $tag in PR #$open."; else echo "$app's main already has $tag."; fi
  exit 0
fi
git commit -q -m "Engine $version: sync from oleroma/modules@$tag ($sha)"
git push -q origin HEAD:refs/heads/engine-sync

body="The shared engine $tag from oleroma/modules@$sha, in \`$dest\`. Sent by modules' engine/send.sh; don't edit it here. If the app needs changes for it, add them to this PR as commits: the next sync adds on top of them. Build, test, and merge it as any feature."
if [ -n "$open" ]; then
  gh api -X PATCH "repos/$slug/pulls/$open" -f title="Engine $version" -f body="$body" >/dev/null
  url="$(gh api "repos/$slug/pulls/$open" --jq .html_url)"
else
  url="$(gh api "repos/$slug/pulls" -f title="Engine $version" -f head=engine-sync -f base=main -f body="$body" --jq .html_url)"
fi
echo "result: done"
echo "$app has $tag on engine-sync: $url"
