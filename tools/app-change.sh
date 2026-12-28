#!/usr/bin/env bash
# Prints the apps whose own code must change before anything of an engine shows there, one a line, and
# nothing when there is none. Such an engine goes only to those apps, as a PR: it isn't published for
# "Update engine", which couldn't show it.
# Its entry in engine/CHANGELOG.md says so, in a line of its own right under the version:
#   Needs an app change: swipely, Wall
# Usage: tools/app-change.sh <commit> [<older commit>]
#   Of <commit>'s own version. With <older commit>, of every version after that one's.
set -euo pipefail
cd "$(dirname "$0")/.."
commit="${1:?usage: tools/app-change.sh <commit> [<older commit>]}"
since=""
[ -z "${2:-}" ] || since="$(git show "$2:engine/VERSION" 2>/dev/null | tr -d ' \r\n')" || true
# (awk reads to the end: stopping early would fail the pipe.)
names="$(git show "$commit:engine/CHANGELOG.md" | tr -d '\r' | awk -v since="$since" '
  /^## / { entries++; if (since == "" ? entries > 1 : $2 == since) past = 1 }
  !past && sub(/^Needs an app change: */, "") { gsub(/[ ,]+/, "\n"); print }' | sed '/^$/d' | sort -u)"
while read -r app; do
  [ -n "$app" ] || continue
  bash tools/apps.sh engine | grep "^[^ ]*/$app " >/dev/null ||
    { echo "engine/CHANGELOG.md: \"$app\" isn't an app of engine/apps.json." >&2; exit 1; }
  echo "$app"
done <<<"$names"
