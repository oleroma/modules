#!/usr/bin/env bash
# Sends an engine release to one app: tests it, builds what the app takes (the Rust source or
# engine.aar), puts it in the app on branch engine-sync, pushes, and opens or updates that branch's
# PR, named "Engine <version>". sync-engine.yml runs it in CI; with CI off, the PC runs the same.
#   engine/send.sh [--tag] [--no-test] <app> [<app checkout>]
#     <app>           oryx-win, swipely or Wall (its row in engine/apps.json gives the kind and folder)
#     <app checkout>  a clone of the app; default ../<app> next to this repo. It is only fetched:
#                     the work happens in a worktree in its build/engine-sync, so the checkout's
#                     own branch and changes are never touched.
#     --tag           first make the release tag engine-v<VERSION> on this commit and push it,
#                     when it doesn't exist yet (module-tags.yml's job while CI is off)
#     --no-test       skip the tests (they already passed on this commit)
# This repo must be on the commit to send, normally main at its engine-v<VERSION> tag.
# gh needs push and PR rights in the app: in CI the sync token (GH_TOKEN), on the PC Olex's login.
# Never force-pushes: an old engine-sync with no open PR is kept as history under the new one.
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "send.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

tag_it=0
test_it=1
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) tag_it=1 ;;
    --no-test) test_it=0 ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
  shift
done
app="${1:?usage: engine/send.sh [--tag] [--no-test] <oryx-win|swipely|Wall> [<app checkout>]}"
checkout="$(cd "${2:-$repo/../$app}" && pwd)"

row="$(grep -o "\"repo\": *\"[^\"]*/$app\"[^}]*" "$here/apps.json" |
  sed -E 's/.*"repo": *"([^"]*)".*"kind": *"([^"]*)".*"dest": *"([^"]*)".*/\1 \2 \3/')"
[ -n "$row" ] || { echo "$app isn't in engine/apps.json" >&2; exit 1; }
read -r slug kind dest <<<"$row"

version="$(tr -d ' \r\n' <"$here/VERSION")"
tag="engine-v$version"
sha="$(git -C "$repo" rev-parse HEAD)"
[ -z "$(git -C "$repo" status --porcelain -- engine)" ] || { echo "engine/ has uncommitted changes: commit them first." >&2; exit 1; }

if [ "$tag_it" = 1 ]; then
  git -C "$repo" fetch -q --force origin --tags
  if git -C "$repo" rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
    [ "$(git -C "$repo" rev-parse "$tag^{commit}")" = "$sha" ] ||
      { echo "$tag already exists on another commit: bump engine/VERSION." >&2; exit 1; }
  else
    git -C "$repo" tag "$tag" "$sha"
    git -C "$repo" push -q origin "refs/tags/$tag"
    echo "Released $tag"
  fi
fi

if [ "$test_it" = 1 ]; then
  (cd "$here/rust" && cargo test --quiet)
  bash "$here/android/test-host.sh"
fi

# What goes in the app, made aside first.
new="$(mktemp -d)"
trap 'rm -rf "$new"' EXIT
if [ "$kind" = source ]; then
  bash "$here/sync.sh" "$new"
else
  bash "$here/android/build-aar.sh" "$new/engine.aar"
  echo "$tag ($sha)" >"$new/ENGINE_VERSION"
  # The reference scenes and swipely's traces, for the app's on-device checks (not packaged).
  for part in "$here"/spec/*/; do
    name="$(basename "$part")"
    [ "$name" = refgen ] && continue
    mkdir -p "$new/spec/$name"
    cp "$part"*.txt "$part"*.csv "$part"SOURCE "$new/spec/$name/" 2>/dev/null || true
  done
  printf '%s\n' "# engine (built)" "" \
    "engine.aar is the shared engine from oleroma/modules (version and commit in ENGINE_VERSION), built there:" \
    "the engine and its JNI bridge for arm64-v8a, and the Java classes (oleroma.engine.*)." \
    "spec/ holds the reference scenes and swipely's own traces for them, for on-device checks (not packaged)." \
    "Don't change it here: change the engine in modules; each engine release opens or updates a PR here named \"Engine <version>\"." \
    >"$new/README.md"
fi

# The app's side, in a worktree under its build/ folder.
work="$checkout/build/engine-sync"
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
