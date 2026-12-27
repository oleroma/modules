#!/usr/bin/env bash
# The default build in this repo: the engine alone, from a feature branch, for "Update engine" in the
# apps. No Goo lab, no app build. It starts phone-engine.yml in CI on what's pushed, and waits for it.
#   engine/build.sh <branch> [--replace]
# The apps take the newest engine published, whichever branch it came from. So it stops with
# "other-engine" when that one is another open branch's, which Olex may still be trying, unless this
# branch holds it too. --replace, when Olex says so, publishes anyway.
set -Eeuo pipefail
trap 'echo "build.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
usage="usage: engine/build.sh <branch> [--replace]"
branch="${1:?$usage}"
replace="${2:-}"
[ -z "$replace" ] || [ "$replace" = --replace ] || { echo "$usage" >&2; exit 2; }
SLUG=oleroma/modules
WORKFLOW="repos/$SLUG/actions/workflows/phone-engine.yml"
ENGINE_TXT="https://github.com/$SLUG/releases/download/engine-live/engine.txt"
POLL="${ENGINE_BUILD_POLL:-15}"

finish() { # finish <result> <summary> <next>
  printf 'result: %s\n%s\nnext: %s\n' "$1" "$2" "$3"
  [ "$1" = done ] || exit 1
  exit 0
}

[ "$branch" != main ] ||
  finish failed "main's engine is published by its release." "use the engine-release skill"
sha="$(gh api "repos/$SLUG/commits/$branch" --jq .sha)"

# other_branch <ref> <commit>: is it another branch, with an open PR, whose engine this one doesn't hold?
other_branch() {
  local open held
  [ "$1" != "$branch" ] || return 1
  open="$(gh api -X GET "repos/$SLUG/pulls" -f state=open -f head="${SLUG%/*}:$1" --jq length)"
  [ "$open" != 0 ] || return 1
  held="$(gh api "repos/$SLUG/compare/$2...$sha" --jq .status)"
  [ "$held" != ahead ] && [ "$held" != identical ]
}

if [ -z "$replace" ]; then
  # The one published, and those being built, which would be published before this one.
  published="$(curl -sSfL --retry 3 "$ENGINE_TXT" | sed -n 1p | jq -r '"\(.ref) \(.commit)"')"
  running="$(gh api "$WORKFLOW/runs?per_page=20" \
    --jq '.workflow_runs[] | select(.status != "completed") | "\(.head_branch) \(.head_sha)"')"
  while read -r ref commit; do
    [ -n "$ref" ] || continue
    if other_branch "$ref" "$commit"; then
      finish other-engine "The newest engine is from $ref, which is still open: this one would replace it in the apps. Not built." \
        "ask Olex; if he says go on, run it again with --replace"
    fi
  done <<<"$published"$'\n'"$running"
fi

since="$(date -u -d '1 minute ago' +%Y-%m-%dT%H:%M:%SZ)"
gh api -X POST "$WORKFLOW/dispatches" -f ref="$branch" >/dev/null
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
version="$(gh api "repos/$SLUG/contents/engine/VERSION?ref=$sha" -H 'Accept: application/vnd.github.raw' | tr -d ' \r\n')"
echo "status: 📦 Engine $version published: tap \"Update engine\" in the app."
finish "done" "Engine $version of ${sha:0:7} published: $url" "wait for Olex"
