#!/usr/bin/env bash
# Prints each module's newest release and which apps haven't merged it yet: an app is behind while
# the module's sync PR in it is open. Run after each merge and when Olex asks how the modules stand.
# Usage: tools/module-status.sh   (cloud session or PC; reads GitHub only)
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "module-status.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
cd "$(dirname "$0")/.."
git fetch -q --force --tags
for f in */VERSION; do
  [ -f "$f" ] || continue
  m="${f%/VERSION}"
  tag="$(git tag -l "$m-v*" --sort=-v:refname | head -n 1)"
  behind="$(gh api -X GET search/issues -f q="user:oleroma is:pr is:open head:$m-sync" \
    --jq '.items[] | "\(.repository_url | sub(".*/"; "")) [PR #\(.number)](\(.html_url)) \(.title)"' 2>/dev/null || true)"
  if [ -z "$tag" ]; then echo "status: 📦 $m: not released yet"; continue; fi
  if [ -z "$behind" ]; then
    echo "status: ✅ $m ${tag#"$m-"}: every app is up to date"
  else
    while read -r app rest; do echo "status: ⏳ $m ${tag#"$m-"}: $app is behind, $rest"; done <<<"$behind"
  fi
done
