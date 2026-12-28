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
# gh reads an app's files from its throwaway repo, and fails while $ROOT/gh-fails exists. The app's
# open PR is its title in $ROOT/pr. $ROOT/checked has a line for each commit the full checks passed on. $ROOT/engines has a line for
# each engine phone-engine.yml built: its kind, run and commit, and the run's end.
cat >"$root/bin/gh" <<'SH'
#!/usr/bin/env bash
[ ! -e "$ROOT/gh-fails" ] || { echo "gh: HTTP 403" >&2; exit 1; }
call="$*"
case "$call" in
  */contents/*)
    path="${call##*/contents/}"
    git -C "$ROOT/app.git" show "main:${path%%\?*}"
    ;;
  *"-f title="*)
    for arg; do case "$arg" in title=*) echo "${arg#title=}" >"$ROOT/pr" ;; esac; done
    echo "https://example.com/pr"
    ;;
  */commits/*/status*)
    sha="${call#*/commits/}"
    if grep -qx "${sha%%/*}" "$ROOT/checked" 2>/dev/null; then echo true; else echo false; fi
    ;;
  */actions/artifacts\?name=engine-*)
    kind="${call#*name=engine-}"
    awk -v kind="${kind%%&*}" '$1 == kind { print $2, $3 }' "$ROOT/engines" 2>/dev/null || true
    ;;
  */actions/runs/*)
    run="${call#*/actions/runs/}"
    awk -v run="${run%% *}" '$2 == run { print ".github/workflows/phone-engine.yml", $4; exit }' "$ROOT/engines"
    ;;
  */pulls\?*number*title*) [ ! -e "$ROOT/pr" ] || echo "7 $(cat "$ROOT/pr")" ;;
  *phone-engine.yml/dispatches*) echo "${call##*ref=}" >>"$ROOT/phone" ;;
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
  rm -rf "$root/modules" "$root/app" "$root/modules.git" "$root/app.git" "$root/tests-fail" "$root/gh-fails" "$root/pr" "$root/checked" "$root/phone" "$root/engines"
  git init -q --bare "$root/modules.git"
  git init -q --bare "$root/app.git"
  git clone -q "$root/modules.git" "$root/modules" 2>/dev/null
  mkdir -p "$root/modules/engine/rust/src" "$root/modules/engine/android" "$root/modules/engine/spec/look" "$root/modules/tools"
  cp "$repo"/engine/{release,send,sync,phone}.sh "$root/modules/engine/"
  cp "$repo"/tools/*.sh "$root/modules/tools/"
  echo '[ { "repo": "me/app", "kind": "source", "dest": "engine" } ]' >"$root/modules/engine/apps.json"
  echo 1.0.0 >"$root/modules/engine/VERSION"
  echo "one" >"$root/modules/engine/rust/src/lib.rs"
  echo "pub const API: u32 = 1;" >"$root/modules/engine/rust/src/pack.rs"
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
release() { bash "$root/modules/engine/release.sh" release; }
status() { bash "$root/modules/tools/module-status.sh"; }
merge_pr() { git -C "$root/app.git" update-ref refs/heads/main refs/heads/engine-sync; rm -f "$root/pr"; }
sync_head() { git -C "$root/app.git" rev-parse engine-sync; }
# A branch of modules with engine <version>, whose code says <text>.
branch() {
  git -C "$root/modules" checkout -q -b "$1" main
  echo "$2" >"$root/modules/engine/VERSION"
  echo "$3" >"$root/modules/engine/rust/src/lib.rs"
  commit_all "$root/modules" "Engine $2"
}
# The full checks passed on modules' commit, and phone-engine.yml built its engine in run 5, for both.
checked_and_built() {
  local sha
  sha="$(git -C "$root/modules" rev-parse HEAD)"
  echo "$sha" >"$root/checked"
  printf '%s 5 %s success\n' phone "$sha" windows "$sha" >"$root/engines"
}
built() { bash "$root/modules/engine/phone.sh" built "$1"; }
merge_branch() {
  git -C "$root/modules" checkout -q main
  git -C "$root/modules" merge -q --no-ff -m "Merge" "$1"
  git -C "$root/modules" push -q origin main
}

fresh "a release publishes the engine and leaves the apps alone"
passes release
expect "$(cat "$root/phone")" engine-v1.0.0
expect "$(git -C "$root/app.git" branch --list engine-sync)" ""
expect "$(cat "$root/pr" 2>/dev/null)" ""

fresh "a released engine is sent into an app when asked"
passes release
passes send app
expect "$(cat "$root/pr")" "Engine 1.0.0"
expect "$(released 1.0.0)" "$(git -C "$root/modules" rev-parse HEAD)"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "a second release of the same commit publishes nothing again"
passes release
passes release
says "is released already"
expect "$(wc -l <"$root/phone" | tr -d ' ')" 1

fresh "unmerged code isn't released"
git -C "$root/modules" checkout -q -b feature
echo two >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Unmerged"
refuses release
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
refuses release
git -C "$root/modules" checkout -q main
passes release

fresh "failed tests leave the version free"
touch "$root/tests-fail"
refuses release
expect "$(released 1.0.0)" ""

fresh "an engine the full checks passed on isn't tested again, once merged"
branch feature 1.1.0 two
git -C "$root/modules" rev-parse HEAD >"$root/checked"
merge_branch feature
touch "$root/tests-fail"
passes release
expect "$(released 1.1.0)" "$(git -C "$root/modules" rev-parse HEAD)"

fresh "the full checks count when main was merged into the branch after them"
branch feature 1.1.0 two
checked_and_built
git -C "$root/modules" checkout -q main
echo docs >"$root/modules/README.md"
commit_all "$root/modules" "Docs"
git -C "$root/modules" checkout -q feature
git -C "$root/modules" merge -q --no-edit main
merge_branch feature
touch "$root/tests-fail" "$root/aar-fails"
passes release
says "releasing that build"
rm "$root/aar-fails"

fresh "an engine changed since its full checks is tested"
branch feature 1.1.0 two
git -C "$root/modules" rev-parse HEAD >"$root/checked"
echo three >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Fix"
merge_branch feature
touch "$root/tests-fail"
refuses release
expect "$(released 1.1.0)" ""

fresh "an engine checked and built on its branch is released as it is"
branch feature 1.1.0 two
checked_and_built
merge_branch feature
echo docs >"$root/modules/engine/README.md"
commit_all "$root/modules" "Docs"
git -C "$root/modules" push -q origin main
expect "$(built phone) $(built windows)" "5 5"
git -C "$root/modules" checkout -q --detach HEAD^
touch "$root/tests-fail" "$root/aar-fails"
passes release
says "releasing that build"
expect "$(cat "$root/phone")" engine-v1.1.0
rm "$root/aar-fails"

fresh "an engine changed since its build is built again"
branch feature 1.1.0 two
checked_and_built
echo three >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Fix"
git -C "$root/modules" rev-parse HEAD >"$root/checked"
merge_branch feature
expect "$(built phone)$(built windows)" ""
touch "$root/aar-fails"
refuses release
expect "$(released 1.1.0)" ""
rm "$root/aar-fails"

fresh "a change to engine.dll alone builds only Windows' again"
checked_and_built
mkdir "$root/modules/engine/dll"
echo dll >"$root/modules/engine/dll/lib.rs"
commit_all "$root/modules" "Dll"
expect "$(built phone) $(built windows)" "5 "

fresh "only a passed build of this history counts"
branch other 1.1.0 two
checked_and_built
git -C "$root/modules" checkout -q main
expect "$(built phone)" ""
checked_and_built
sed -i 's/success/failure/' "$root/engines"
expect "$(built phone)" ""
checked_and_built
touch "$root/gh-fails"
expect "$(built phone)" ""

fresh "a failed .aar leaves the version free"
touch "$root/aar-fails"
refuses release
expect "$(released 1.0.0)" ""
rm "$root/aar-fails"

fresh "a version that isn't released isn't sent"
refuses send app
says "isn't released yet"

fresh "a version isn't released again from another commit"
passes release
echo two >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "No version bump"
git -C "$root/modules" push -q origin main
refuses release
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
passes release
passes send app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "the status follows a release into the app"
passes status
says "engine v1.0.0: not released yet"
passes release
passes send app
passes status
says "app has an older one built in"
merge_pr
passes status
says "every app has it built in"

fresh "an app that can't be read isn't called up to date"
passes release
passes send app
merge_pr
touch "$root/gh-fails"
refuses status
says "couldn't read app"
if grep -q "has it built in" "$root/out"; then bad "said built in"; fi

fresh "the engine tested before the merge is the one released, and isn't built again"
branch feature 1.1.0 two
passes send --test app
expect "$(cat "$root/pr")" "TEST Engine 1.1.0: don't merge"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" two
expect "$(released 1.1.0)" ""
tested="$(sync_head)"
merge_branch feature
echo docs >"$root/modules/engine/README.md"
commit_all "$root/modules" "Docs"
git -C "$root/modules" push -q origin main
passes release
expect "$(cat "$root/pr")" "TEST Engine 1.1.0: don't merge"
passes send app
expect "$(sync_head)" "$tested"
expect "$(cat "$root/pr")" "Engine 1.1.0"
merge_pr
passes status
says "every app has it built in"

fresh "an engine changed after its test is sent and built again"
branch feature 1.1.0 two
passes send --test app
echo three >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Fix"
passes send --test app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" three
echo four >"$root/modules/engine/rust/src/lib.rs"
commit_all "$root/modules" "Another fix"
merge_branch feature
passes release
passes send app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" four

fresh "a test needs a version of its own"
passes release
passes send app
merge_pr
branch feature 1.0.0 two
refuses send --test app
says "bump engine/VERSION"

fresh "a test doesn't replace a release that waits"
passes release
passes send app
branch feature 1.1.0 two
refuses send --test app
says "isn't merged yet"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" one

fresh "a test doesn't replace another branch's, nor does a release"
branch first 1.1.0 two
passes send --test app
branch second 1.1.0 three
refuses send --test app
says "tests another branch's engine"
git -C "$root/modules" checkout -q main
passes release
refuses send app
says "tests another branch's engine"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" two

# An app whose main holds engine 1.0.0, and 1.1.0 released.
one_behind() {
  fresh "$1"
  passes release
  passes send app
  merge_pr
  branch feature 1.1.0 two
}
app_main() { git -C "$root/app.git" show "main:$1"; }

one_behind "an engine Olex tested goes straight to the app's main"
merge_branch feature
passes release
before="$(git -C "$root/app.git" rev-parse main)"
sync="$(sync_head)"
passes send --tested app
expect "$(app_main engine/src/lib.rs)" two
expect "$(app_main README.md)" app
expect "$(git -C "$root/app.git" rev-parse main^)" "$before"
expect "$(sync_head)" "$sync"
expect "$(cat "$root/pr" 2>/dev/null)" ""
passes status
says "every app has it built in"
passes send --tested app
says "already has"

one_behind "a tested engine with a new API number goes in a PR"
echo "pub const API: u32 = 2;" >"$root/modules/engine/rust/src/pack.rs"
commit_all "$root/modules" "New API"
merge_branch feature
passes release
passes send --tested app
expect "$(app_main engine/src/lib.rs)" one
expect "$(cat "$root/pr")" "Engine 1.1.0"

fresh "a tested engine for an app whose own engine is unknown goes in a PR"
passes release
passes send --tested app
expect "$(cat "$root/pr")" "Engine 1.0.0"

one_behind "a tested engine doesn't pass a PR that waits"
merge_branch feature
passes release
passes send app
refuses send --tested app
says "isn't merged yet"
expect "$(app_main engine/src/lib.rs)" one

fresh "an engine that isn't released can't be sent as tested"
refuses send --tested app
says "isn't released yet"

[ "$failed" = 0 ] || exit 1
echo "Release tests passed."
