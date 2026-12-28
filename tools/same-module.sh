#!/usr/bin/env bash
# Succeeds if a module ships the same thing to its apps in two commits, so a copy from one is a copy
# of the other. Left out: what never reaches an app (its docs, the playground, engine.dll,
# tests, and the scripts that only build and send it: a change to how it is built, which the apps
# should get, comes with a new VERSION, which counts).
# Usage: tools/same-module.sh <module> <commit> <commit>
# A commit this clone doesn't have counts as different.
set -euo pipefail
cd "$(dirname "$0")/.."
m="${1:?usage: tools/same-module.sh <module> <commit> <commit>}"
git diff --quiet "$2" "$3" -- "$m" ":!$m/*.md" ":!$m/apps.json" ":!$m/playground" ":!$m/dll" \
  ":!$m/rust/tests" ":!$m/*.sh" 2>/dev/null
