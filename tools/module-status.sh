#!/usr/bin/env bash
# Prints each module's release and which apps have an older one built in. That is no fault: a release
# opens no PR in the apps, they download it (engine/PHONE-UPDATES.md). An app has it built in once the copy on its
# main (ENGINE_VERSION in the folder the module's apps.json gives) comes from the release's commit
# or a later one, or is the same as the release (an engine tested before its merge). Run after each merge and when Olex asks how the modules stand.
# Usage: tools/module-status.sh   (cloud session or PC; reads GitHub only)
# Fails when an app can't be read, after printing the rest: gh needs read rights in every app.
set -euo pipefail
# A step that fails says which, rather than the script stopping without a word.
trap 'echo "module-status.sh: failed at line $LINENO: $BASH_COMMAND" >&2' ERR
cd "$(dirname "$0")/.."
git fetch -q --force --tags origin +refs/heads/main:refs/remotes/origin/main
unread=0
for f in */VERSION; do
  [ -f "$f" ] || continue
  m="${f%/VERSION}"
  v="v$(git show "origin/main:$f" | tr -d ' \r\n')"
  # GitHub's own list: a tag can also be left over in this clone.
  tag="$(git ls-remote origin "refs/tags/$m-$v")"
  if [ -z "$tag" ]; then echo "status: 📦 $m $v: not released yet"; continue; fi
  current=1
  while read -r repo _ dest; do
    app="${repo##*/}"
    if ! copy="$(gh api -H "Accept: application/vnd.github.raw" "repos/$repo/contents/$dest/ENGINE_VERSION?ref=main")" ||
      ! pr="$(gh api "repos/$repo/pulls?head=${repo%%/*}:$m-sync&state=open" --jq '.[] | "[PR #\(.number)](\(.html_url)) \(.title)"')"; then
      echo "status: ⚠️ $m $v: couldn't read $app on GitHub, so it may be behind"
      unread=1
      current=0
      continue
    fi
    commit="$(grep -oE '[0-9a-f]{40}' <<<"$copy" | head -n 1)"
    if git merge-base --is-ancestor "refs/tags/$m-$v" "$commit" 2>/dev/null ||
      bash tools/same-module.sh "$m" "${commit:-none}" "refs/tags/$m-$v"; then continue; fi
    echo "status: 📦 $m $v: $app has an older one built in${pr:+, $pr}"
    current=0
  done < <(bash tools/apps.sh "$m")
  if [ "$current" = 1 ]; then echo "status: ✅ $m $v: every app has it built in"; fi
done
exit "$unread"
