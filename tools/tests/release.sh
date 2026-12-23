#!/usr/bin/env bash
# Tests how releases reach the apps (engine/release.sh, engine/send.sh, tools/module-status.sh) on
# throwaway repos, with stand-ins for cargo, the Android builds and gh. Nothing leaves this computer.
# Run by .agents/hooks/full-check.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export GIT_CONFIG_GLOBAL="$root/gitconfig" GIT_CONFIG_NOSYSTEM=1
git config --global user.name test
git config --global user.email test@example.com
git config --global init.defaultBranch main
git config --global core.autocrlf false

mkdir "$root/bin"
export PATH="$root/bin:$PATH" ROOT="$root"
# cargo test fails while $ROOT/tests-fail exists.
cat >"$root/bin/cargo" <<'SH'
#!/usr/bin/env bash
[ ! -e "$ROOT/tests-fail" ]
SH
# gh reads an app's files from its throwaway repo, has no open PRs, and fails while $ROOT/gh-fails exists.
cat >"$root/bin/gh" <<'SH'
#!/usr/bin/env bash
[ ! -e "$ROOT/gh-fails" ] || { echo "gh: HTTP 403" >&2; exit 1; }
call="$*"
case "$call" in
  */contents/*)
    path="${call##*/contents/}"
    git -C "$ROOT/app.git" show "main:${path%%\?*}"
    ;;
  *"-f title="*) echo "https://example.com/pr" ;;
esac
SH
chmod +x "$root/bin/cargo" "$root/bin/gh"

failed=0
name=""
bad() {
  echo "FAILED: $name: $1"
  sed 's/^/  | /' "$root/out"
  failed=1
}
passes() { "$@" >"$root/out" 2>&1 || bad "should pass: ${*##*/}"; }
refuses() { if "$@" >"$root/out" 2>&1; then bad "should fail: ${*##*/}"; fi; }
says() { grep -qF -- "$1" "$root/out" || bad "should say: $1"; }
released() { git -C "$root/modules.git" rev-parse -q --verify "refs/tags/engine-v$1^{commit}" || true; }
expect() { [ "$1" = "$2" ] || bad "expected '$2', got '$1'"; }

commit_all() {
  git -C "$1" add -A
  git -C "$1" commit -qm "$2"
}

# A fresh modules at engine 1.0.0, merged but not released, and one app with
# an older engine, in $root/modules and $root/app.
fresh() {
  name="$1"
  rm -rf "$root/modules" "$root/app" "$root/modules.git" "$root/app.git" "$root/tests-fail" "$root/gh-fails"
  git init -q --bare "$root/modules.git"
  git init -q --bare "$root/app.git"
  git clone -q "$root/modules.git" "$root/modules" 2>/dev/null
  mkdir -p "$root/modules/engine/rust/src" "$root/modules/engine/android" "$root/modules/engine/spec/look" "$root/modules/tools"
  cp "$repo"/engine/{release,send,sync}.sh "$root/modules/engine/"
  cp "$repo"/tools/*.sh "$root/modules/tools/"
  echo '[ { "repo": "me/app", "kind": "source", "dest": "engine" } ]' >"$root/modules/engine/apps.json"
  echo 1.0.0 >"$root/modules/engine/VERSION"
  echo "one" >"$root/modules/engine/rust/src/lib.rs"
  echo "[package]" >"$root/modules/engine/rust/Cargo.toml"
  echo "scene" >"$root/modules/engine/spec/look/scenes.txt"
  echo 'exit 0' >"$root/modules/engine/android/test-host.sh"
  echo '[ ! -e "$ROOT/aar-fails" ] && echo aar >"$1"' >"$root/modules/engine/android/build-aar.sh"
  commit_all "$root/modules" "Engine 1.0.0"
  git -C "$root/modules" push -q origin main
  git clone -q "$root/app.git" "$root/app" 2>/dev/null
  echo "app" >"$root/app/README.md"
  echo "build/" >"$root/app/.gitignore"
  mkdir "$root/app/engine"
  echo 0123456789012345678901234567890123456789 >"$root/app/engine/ENGINE_VERSION"
  commit_all "$root/app" "App"
  git -C "$root/app" push -q origin main
}
send() { bash "$root/modules/engine/send.sh" "$@"; }
status() { bash "$root/modules/tools/module-status.sh"; }
merge_pr() { git -C "$root/app.git" update-ref refs/heads/main refs/heads/engine-sync; }

fresh "a release from main reaches the app"
passes send --tag app
expect "$(released 1.0.0)" "$(git -C "$root/modules" rev-parse HEAD)"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "unmerged code isn't released"
git -C "$root/modules" checkout -q -b feature
echo two >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Unmerged"
refuses send --tag app
says "isn't one of main's commits"
expect "$(released 1.0.0)" ""

fresh "a merged branch's own commit isn't released, the merge is"
git -C "$root/modules" checkout -q -b feature
echo two >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Feature"
git -C "$root/modules" checkout -q main
git -C "$root/modules" merge -q --no-ff -m "Merge" feature
git -C "$root/modules" push -q origin main
git -C "$root/modules" checkout -q feature
refuses send --tag app
git -C "$root/modules" checkout -q main
passes send --tag app

fresh "failed tests leave the version free"
touch "$root/tests-fail"
refuses send --tag app
expect "$(released 1.0.0)" ""

fresh "a failed .aar leaves the version free, whichever app is first"
touch "$root/aar-fails"
refuses send --tag app
expect "$(released 1.0.0)" ""
rm "$root/aar-fails"

fresh "without --tag, a new version isn't sent"
refuses send app
says "isn't released yet"

fresh "a released version isn't sent from another commit"
passes send --tag app
echo two >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "No version bump"
git -C "$root/modules" push -q origin main
refuses send --tag app
says "is on another commit"

fresh "CI's steps: build, tag, send what was built"
passes bash "$root/modules/engine/release.sh" build "$root/modules/build"
expect "$(released 1.0.0)" ""
passes bash "$root/modules/engine/release.sh" tag "$(git -C "$root/modules" rev-parse HEAD)"
passes send --built "$root/modules/build" app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "a shallow clone of an app with an old engine-sync takes the release"
git -C "$root/app" checkout -q -b engine-sync
echo old >"$root/app/old"
commit_all "$root/app" "Old engine"
git -C "$root/app" push -q origin engine-sync
git -C "$root/app" checkout -q main
echo more >>"$root/app/README.md"
commit_all "$root/app" "More"
git -C "$root/app" push -q origin main
rm -rf "$root/app"
git clone -q --depth 1 --no-single-branch "file://$root/app.git" "$root/app"
passes send --tag app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "the status follows a release into the app"
passes status
says "engine v1.0.0: not released yet"
passes send --tag app
passes status
says "app is behind, and no PR brings it"
merge_pr
passes status
says "every app is up to date"

fresh "an app that can't be read isn't called up to date"
passes send --tag app
merge_pr
touch "$root/gh-fails"
refuses status
says "couldn't read app"
if grep -q "up to date" "$root/out"; then bad "said up to date"; fi

[ "$failed" = 0 ] || exit 1
echo "Release tests passed."
