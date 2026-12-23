#!/usr/bin/env bash
# Succeeds if a module ships the same thing to its apps in two commits, so a copy from one is a copy
# of the other. Left out: what never reaches an app (its docs, Goo lab, the playground, engine.dll,
# tests, and the scripts that only send it).
# Usage: tools/same-module.sh <module> <commit> <commit>
# A commit this clone doesn't have counts as different.
set -euo pipefail
cd "$(dirname "$0")/.."
m="${1:?usage: tools/same-module.sh <module> <commit> <commit>}"
git diff --quiet "$2" "$3" -- "$m" ":!$m/*.md" ":!$m/apps.json" ":!$m/lab" ":!$m/playground" ":!$m/dll" \
  ":!$m/rust/tests" ":!$m/dev.sh" ":!$m/release.sh" ":!$m/send.sh" 2>/dev/null
