#!/usr/bin/env bash
# This repo's build: the engine alone, once, from a feature branch. It starts phone-engine.yml in CI on
# what's pushed, and waits for it; an engine built before is taken as it is. The apps' "Update engine"
# gets it, and engine/send.sh and the release take the same build.
#   engine/build.sh <branch> [--replace]
# An engine that shows nothing until an app's own code changes (tools/app-change.sh) is built, not
# published: it only goes to that app, as a PR.
# The apps take the newest engine published, whichever branch it came from. So it stops with
# "other-engine" when that one is another open branch's, which Olex may still be trying, unless this
# branch holds it too. --replace, when Olex says so, publishes anyway.
#   engine/build.sh main --only-build        engine/release.sh's: main's engine, not published yet
set -Eeuo pipefail
trap 'echo "build.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"
usage="usage: engine/build.sh <branch> [--replace | --only-build]"
branch="${1:?$usage}"
option="${2:-}"
case "$option" in "" | --replace | --only-build) ;; *) echo "$usage" >&2; exit 2 ;; esac
SLUG=oleroma/modules
WORKFLOW="repos/$SLUG/actions/workflows/phone-engine.yml"
ENGINE_TXT="https://github.com/$SLUG/releases/download/engine-live/engine.txt"
POLL="${ENGINE_BUILD_POLL:-15}"

finish() { # finish <result> <summary> <next>
  printf 'result: %s\n%s\nnext: %s\n' "$1" "$2" "$3"
  [ "$1" = done ] || exit 1
  exit 0
}

[ "$branch" != main ] || [ "$option" = --only-build ] ||
  finish failed "main's engine is published by its release." "use the engine-release skill"
git -C "$repo" fetch -q origin "$branch"
sha="$(git -C "$repo" rev-parse FETCH_HEAD)"
version="$(git -C "$repo" show "$sha:engine/VERSION" | tr -d ' \r\n')"
apps="$(bash "$repo/tools/app-change.sh" "$sha")"
publish=true
if [ -n "$apps" ] || [ "$option" = --only-build ]; then publish=false; fi

# other_branch <ref> <commit>: is it another branch, with an open PR, whose engine this one doesn't hold?
other_branch() {
  local open held
  [ "$1" != "$branch" ] || return 1
  open="$(gh api -X GET "repos/$SLUG/pulls" -f state=open -f head="${SLUG%/*}:$1" --jq length)"
  [ "$open" != 0 ] || return 1
  held="$(gh api "repos/$SLUG/compare/$2...$sha" --jq .status)"
  [ "$held" != ahead ] && [ "$held" != identical ]
}

if [ "$publish" = true ] && [ "$option" != --replace ]; then
  # The one published, and those being built, which would be published before this one.
  published="$(curl -sSfL --retry 3 "$ENGINE_TXT" | sed -n 1p | jq -r '"\(.ref) \(.commit)"')"
  running="$(gh api "$WORKFLOW/runs?per_page=20" \
    --jq '.workflow_runs[] | select(.status != "completed" and .display_title != "Phone engine, not published") | "\(.head_branch) \(.head_sha)"')"
  while read -r ref commit; do
    [ -n "$ref" ] || continue
    if other_branch "$ref" "$commit"; then
      finish other-engine "The newest engine is from $ref, which is still open: this one would replace it in the apps. Not built." \
        "ask Olex; if he says go on, run it again with --replace"
    fi
  done <<<"$published"$'\n'"$running"
fi

since="$(date -u -d '1 minute ago' +%Y-%m-%dT%H:%M:%SZ)"
gh api -X POST "$WORKFLOW/dispatches" -f ref="$branch" -F "inputs[publish]=$publish" >/dev/null
run=""
for _ in $(seq 20); do
  run="$(gh api "$WORKFLOW/runs?per_page=20" \
    --jq "[.workflow_runs[] | select(.head_sha == \"$sha\" and .created_at >= \"$since\")][0].id // empty")"
  [ -z "$run" ] || break
  sleep "$POLL"
done
[ -n "$run" ] || finish failed "Started the engine build, but couldn't find its run." "look for it in the repo's Actions"
url="https://github.com/$SLUG/actions/runs/$run"
echo "status: 🔨☁️ Building the engine: [CI run]($url)"

while :; do
  state="$(gh api "repos/$SLUG/actions/runs/$run" --jq '"\(.status) \(.conclusion)"' || true)"
  case "$state" in completed*) break ;; esac
  sleep "$POLL"
done
if [ "$state" != "completed success" ]; then
  echo "status: ❌ Engine build failed: [CI run]($url)"
  finish checks-failed "The engine build failed: $url" "fix it, commit (agent-commit), and run this again"
fi
if [ "$publish" = false ]; then
  echo "status: 📦 Engine $version built${apps:+, only for ${apps//$'\n'/, }: not in \"Update engine\"}"
  finish "done" "Engine $version of ${sha:0:7} built, not published: $url" \
    "send it to ${apps:-the app} as a TEST PR (engine/README.md, \"Testing an engine in the apps before its merge\")"
fi
echo "status: 📦 Engine $version published: tap \"Update engine\" in the app."
finish "done" "Engine $version of ${sha:0:7} published: $url" "wait for Olex"
