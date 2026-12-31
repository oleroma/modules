#!/usr/bin/env bash
# What a run of phone-engine.yml builds and publishes, decided before anything is built. Its first job runs this.
#   engine/plan.sh <publish: true|false> [<word>...]
# The words are the repo's own, after "--" in agent-build, or from Pipe (.agents/build-form.json):
#   --only both|phone|windows   build and publish for one kind of app only
#   --replace-engine            publish, though the newest engine is another open branch's
# It stops with one plain sentence when the words are wrong, or when what it would publish may not be:
# - main's engine, which its release publishes (engine/release.sh)
# - one that would replace another open branch's engine. The apps take the newest engine published,
#   whichever branch it came from, and Olex may still be trying that one. Not when this one holds it too
# An engine that shows nothing until an app's own code changes (tools/app-change.sh) is built, but not published.
# It adds to $GITHUB_OUTPUT: publish (true or false), tested (yes or no: did the full checks pass on this
# engine?), and phone and windows: the run that built it already, "build" when none did, empty when left out.
set -Eeuo pipefail
trap 'echo "plan.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
SLUG=oleroma/modules
DOWNLOADS="https://github.com/$SLUG/releases/download/engine-live"
publish="${1:?usage: engine/plan.sh <publish: true|false> [<word>...]}"
shift

# (agent-build and Pipe show a failed run's first error line.)
stop() {
  echo "::error::$1"
  exit 1
}

kinds=(phone windows)
replace=false
while [ "$#" -gt 0 ]; do
  case "$1" in
    --only)
      case "${2:-}" in
        both) ;;
        phone | windows) kinds=("$2") ;;
        *) stop "Not built: --only takes both, phone or windows." ;;
      esac
      shift 2
      ;;
    --replace-engine)
      replace=true
      shift
      ;;
    *) stop "Not built: the engine's build takes --only both|phone|windows and --replace-engine, not \"$1\"." ;;
  esac
done

# still_tried <branch> <commit>: is it another branch, with an open PR, whose engine this one doesn't hold?
still_tried() {
  local open
  [ "$1" != "$GITHUB_REF_NAME" ] || return 1
  open="$(gh api -X GET "repos/$SLUG/pulls" -f state=open -f head="${SLUG%/*}:$1" --jq length)" ||
    stop "Not built: GitHub can't say whether $1, which the newest engine is from, is still open. Try again."
  [ "$open" != 0 ] || return 1
  ! git -C "$repo" merge-base --is-ancestor "$2" HEAD 2>/dev/null
}

# The newest engine published for each kind this run would replace. Runs go one at a time (phone-engine.yml),
# so none is on its way.
stop_if_still_tried() {
  local kind text published ref commit
  for kind in "${kinds[@]}"; do
    case "$kind" in
      phone) text=engine.txt ;;
      windows) text=engine-windows.txt ;;
    esac
    published="$(curl -sSfL --retry 3 "$DOWNLOADS/$text" | sed -n 1p | jq -r '"\(.ref) \(.commit)"')" ||
      stop "Not built: couldn't read which engine is the newest one published. Try again."
    read -r ref commit <<<"$published"
    if still_tried "$ref" "$commit"; then
      stop "Not built: the newest engine is from $ref, which is still open, and this one would replace it in the apps. If Olex wants that, build with --replace-engine (in Pipe: \"Replace another branch's engine\")."
    fi
  done
}

apps="$(bash "$repo/tools/app-change.sh" HEAD)" || stop "Not built: engine/CHANGELOG.md names an app that isn't in engine/apps.json."
if [ "$publish" = true ] && [ "$GITHUB_REF_TYPE" = branch ]; then
  [ "$GITHUB_REF_NAME" != main ] || stop "Not built: main's engine is published by its release (engine/release.sh release)."
  if [ -z "$apps" ] && [ "$replace" = false ]; then stop_if_still_tried; fi
fi
if [ -n "$apps" ]; then
  echo "::notice::Not published for \"Update engine\": this engine needs a change in ${apps//$'\n'/, } first."
  publish=false
fi

echo "publish=$publish" >>"$GITHUB_OUTPUT"
tested="$(bash "$here/release.sh" tested)"
echo "tested=$tested" >>"$GITHUB_OUTPUT"
for kind in "${kinds[@]}"; do
  run="$(bash "$here/phone.sh" built "$kind")"
  echo "$kind: ${run:-not built yet}"
  echo "$kind=${run:-build}" >>"$GITHUB_OUTPUT"
done
