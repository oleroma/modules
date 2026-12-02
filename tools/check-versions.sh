#!/usr/bin/env bash
# Each module's VERSION, the newest entry in its CHANGELOG.md and its row in MODULES.md must agree
# (AGENTS.md "Versions and releases"). Run by .agents/hooks/full-check.
set -euo pipefail
cd "$(dirname "$0")/.."
bad=0
for f in */VERSION; do
  [ -f "$f" ] || continue
  m="${f%/VERSION}"
  v="$(tr -d '[:space:]' < "$f")"
  top="$(grep -m1 '^## ' "$m/CHANGELOG.md" 2>/dev/null | sed 's/^## *//; s/[[:space:]].*//')" || true
  [ "$top" = "$v" ] || { echo "$m: VERSION is $v but CHANGELOG.md's newest entry is '${top:-none}'."; bad=1; }
  row="$(grep -m1 "^| $m |" MODULES.md || true)"
  case "$row" in
    *"| $v |"*) ;;
    *) echo "$m: VERSION is $v but its MODULES.md row doesn't say $v."; bad=1 ;;
  esac
done
exit "$bad"
