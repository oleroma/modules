#!/usr/bin/env bash
# Tests how releases reach the apps (engine/plan.sh, engine/release.sh, engine/send.sh, tools/module-status.sh) on
# throwaway repos, with stand-ins for cargo, the .aar's packing, curl and gh. Nothing leaves this computer.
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
# Sending or releasing an engine never builds or tests it: cargo leaves a mark, and fails.
cat >"$root/bin/cargo" <<'SH'
#!/usr/bin/env bash
touch "$ROOT/cargo-ran"
exit 1
SH
# gh reads an app's files from its throwaway repo, and fails while $ROOT/gh-fails exists. The app's
# open PR is its title in $ROOT/pr. $ROOT/checked has a line for each commit the full checks passed on.
# $ROOT/engines has a line for each engine phone-engine.yml built: its kind, run and commit, and how its
# tests and build ended. $ROOT/published is the newest one published, as "<branch> <commit>". Starting
# phone-engine.yml leaves "<ref> <publish>" in $ROOT/phone, and builds what isn't built.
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
  *phone-engine.yml/dispatches*)
    ref="${call##*-f ref=}"
    ref="${ref%% *}"
    case "$call" in *"inputs[publish]=false"*) publish=false ;; *) publish=true ;; esac
    echo "$ref $publish" >>"$ROOT/phone"
    sha="$(git -C "$ROOT/modules.git" rev-parse "$ref^{commit}")"
    grep -q " $sha " "$ROOT/engines" 2>/dev/null ||
      printf '%s 6 %s success\n' phone "$sha" windows "$sha" >>"$ROOT/engines"
    ;;
  *phone-engine.yml/runs*created_at*) echo 6 ;;
  *phone-engine.yml/runs*) ;;
  */actions/runs/*/jobs*)
    run="${call#*/actions/runs/}"
    awk -v run="${run%%/*}" '$2 == run { print ($4 == "success" ? "true" : "false"); exit }' "$ROOT/engines"
    ;;
  */actions/runs/*--jq\ .path) echo .github/workflows/phone-engine.yml ;;
  */actions/runs/*) echo "completed success" ;;
  "run download "*) mkdir -p "${call##*-D }"; echo library >"${call##*-D }/libengine_jni.so" ;;
  */pulls\ *:main\ *length) echo 0 ;;
  */pulls\ *length) echo 1 ;;
  */compare/*) echo diverged ;;
  */pulls\?*number*title*) [ ! -e "$ROOT/pr" ] || echo "7 $(cat "$ROOT/pr")" ;;
esac
SH
# The newest engine published, as plan.sh reads it.
cat >"$root/bin/curl" <<'SH'
#!/usr/bin/env bash
read -r ref commit <"$ROOT/published"
echo "{\"ref\":\"$ref\",\"commit\":\"$commit\"}"
SH
chmod +x "$root/bin/cargo" "$root/bin/gh" "$root/bin/curl"
export ENGINE_BUILD_POLL=0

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

# A fresh modules at engine 1.0.0, merged, checked and built but not released, and one app with
# an older engine, in $root/modules and $root/app.
fresh() {
  name="$1"
  rm -rf "$root/modules" "$root/app" "$root/modules.git" "$root/app.git" "$root/gh-fails" "$root/pr" "$root/checked" "$root/phone" "$root/engines"
  git init -q --bare "$root/modules.git"
  git init -q --bare "$root/app.git"
  git clone -q "$root/modules.git" "$root/modules" 2>/dev/null
  mkdir -p "$root/modules/engine/rust/src" "$root/modules/engine/android" "$root/modules/engine/spec/look" "$root/modules/tools"
  cp "$repo"/engine/{plan,release,send,sync,phone}.sh "$root/modules/engine/"
  cp "$repo"/tools/*.sh "$root/modules/tools/"
  echo '[ { "repo": "me/app", "kind": "source", "dest": "engine" } ]' >"$root/modules/engine/apps.json"
  echo 1.0.0 >"$root/modules/engine/VERSION"
  echo "one" >"$root/modules/engine/rust/src/lib.rs"
  echo "pub const API: u32 = 1;" >"$root/modules/engine/rust/src/pack.rs"
  echo "[package]" >"$root/modules/engine/rust/Cargo.toml"
  echo "scene" >"$root/modules/engine/spec/look/scenes.txt"
  echo 'cat "$1" >"$2"' >"$root/modules/engine/android/build-aar.sh"
  printf '# engine changelog\n\n## 1.0.0\n\n- First.\n' >"$root/modules/engine/CHANGELOG.md"
  commit_all "$root/modules" "Engine 1.0.0"
  git -C "$root/modules" push -q origin main
  echo "main $(git -C "$root/modules" rev-parse HEAD)" >"$root/published"
  checked_and_built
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
# branch <name> <version> <text> [<app>]: a branch of modules with that engine, whose code says <text>,
# checked and built; with <app>, one it needs a change in.
branch() {
  git -C "$root/modules" checkout -q -b "$1" main
  echo "$2" >"$root/modules/engine/VERSION"
  echo "$3" >"$root/modules/engine/rust/src/lib.rs"
  printf '# engine changelog\n\n## %s\n%s\n- Next.\n\n## 1.0.0\n\n- First.\n' "$2" "${4:+Needs an app change: $4}" >"$root/modules/engine/CHANGELOG.md"
  # As long as a real one: more than a pipe holds.
  printf "An older entry's line %s.\n" {1..20000} >>"$root/modules/engine/CHANGELOG.md"
  commit_all "$root/modules" "Engine $2"
  checked_and_built
}
# fix <text> [<message>]: another commit on the engine, neither checked nor built.
fix() {
  echo "$1" >"$root/modules/engine/rust/src/lib.rs"
  commit_all "$root/modules" "${2:-Fix}"
}
# plan <branch> [<word>...]: what a build of that branch does, in $root/plan.
plan() {
  local branch="$1"
  shift
  : >"$root/plan"
  GITHUB_OUTPUT="$root/plan" GITHUB_REF_TYPE=branch GITHUB_REF_NAME="$branch" bash "$root/modules/engine/plan.sh" true "$@"
}
planned() { sed -n "s/^$1=//p" "$root/plan"; }
an_aar_app() {
  sed -i 's/"source"/"aar"/' "$root/modules/engine/apps.json"
  commit_all "$root/modules" "An app that takes the .aar"
  git -C "$root/modules" push -q origin main
}
# The full checks passed on modules' commit, and phone-engine.yml built its engine in run 5, for both.
# Nothing else is checked or built.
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
expect "$(cat "$root/phone")" "engine-v1.0.0 true"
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
checked_and_built
git -C "$root/modules" checkout -q main
git -C "$root/modules" merge -q --no-ff -m "Merge" feature
git -C "$root/modules" push -q origin main
git -C "$root/modules" checkout -q feature
refuses release
git -C "$root/modules" checkout -q main
passes release

fresh "an engine the full checks didn't pass on isn't released"
rm "$root/checked"
refuses release
says "The full checks haven't passed"
expect "$(released 1.0.0)" ""

fresh "a merged engine that isn't built is built once, then released"
branch feature 1.1.0 two
rm "$root/engines"
merge_branch feature
passes release
expect "$(released 1.1.0)" "$(git -C "$root/modules" rev-parse HEAD)"
expect "$(cat "$root/phone")" "main false
engine-v1.1.0 true"

fresh "an engine changed since its full checks isn't released"
branch feature 1.1.0 two
fix three
merge_branch feature
refuses release
says "The full checks haven't passed"
expect "$(released 1.1.0)" ""

fresh "docs, scripts and a merge of main after the checks change nothing"
branch feature 1.1.0 two
git -C "$root/modules" checkout -q main
echo docs >"$root/modules/README.md"
commit_all "$root/modules" "Docs"
git -C "$root/modules" checkout -q feature
git -C "$root/modules" merge -q --no-edit main
echo docs >"$root/modules/engine/README.md"
echo "# changed" >>"$root/modules/engine/plan.sh"
commit_all "$root/modules" "Docs and a script"
merge_branch feature
passes release
says "releasing that build"

fresh "an engine checked and built on its branch is released as it is"
branch feature 1.1.0 two
merge_branch feature
echo docs >"$root/modules/engine/README.md"
commit_all "$root/modules" "Docs"
git -C "$root/modules" push -q origin main
expect "$(built phone) $(built windows)" "5 5"
git -C "$root/modules" checkout -q --detach HEAD^
passes release
says "releasing that build"
expect "$(cat "$root/phone")" "engine-v1.1.0 true"

fresh "an engine changed since its build has none"
branch feature 1.1.0 two
fix three
expect "$(built phone)$(built windows)" ""

fresh "a change to engine.dll alone builds only Windows' again"
mkdir "$root/modules/engine/dll"
echo dll >"$root/modules/engine/dll/lib.rs"
commit_all "$root/modules" "Dll"
expect "$(built phone) $(built windows)" "5 "

fresh "only a passed build of this history counts"
branch other 1.1.0 two
git -C "$root/modules" checkout -q main
expect "$(built phone)" ""
checked_and_built
sed -i 's/success/failure/' "$root/engines"
expect "$(built phone)" ""
checked_and_built
touch "$root/gh-fails"
refuses built phone
says "GitHub can't say"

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

fresh "an app that takes the .aar gets the library that was built, and nothing is built for it"
an_aar_app
passes release
passes send app
expect "$(git -C "$root/app.git" show engine-sync:engine/engine.aar)" library
expect "$(git -C "$root/app.git" show engine-sync:engine/ENGINE_VERSION)" "engine-v1.0.0 ($(git -C "$root/modules" rev-parse HEAD))"

fresh "an engine that isn't built isn't sent"
an_aar_app
branch feature 1.1.0 two
fix three
refuses send --test app
says "isn't built yet"
expect "$(git -C "$root/app.git" branch --list engine-sync)" ""

fresh "a branch's engine is built and published for \"Update engine\""
branch feature 1.1.0 two
rm "$root/engines"
passes plan feature
expect "$(planned publish) $(planned phone) $(planned windows)" "true build build"

fresh "an engine built already is published as it is"
branch feature 1.1.0 two
passes plan feature
expect "$(planned publish) $(planned phone) $(planned windows)" "true 5 5"

fresh "a build for one kind of app leaves the other out"
branch feature 1.1.0 two
passes plan feature --only windows
expect "$(planned phone) $(planned windows)" " 5"
passes plan feature --only both
expect "$(planned phone) $(planned windows)" "5 5"

fresh "wrong words stop the build"
refuses plan feature --only linux
says "--only takes both, phone or windows"
refuses plan feature --only
says "--only takes both, phone or windows"
refuses plan feature --fast
says 'not "--fast"'
expect "$(cat "$root/plan")" ""

fresh "a branch's engine doesn't replace another open branch's"
branch feature 1.1.0 two
echo "other 0123456789012345678901234567890123456789" >"$root/published"
refuses plan feature
says "the newest engine is from other"
expect "$(cat "$root/plan")" ""
passes plan feature --replace-engine
expect "$(planned publish)" true

fresh "a branch's engine replaces another's it holds"
branch other 1.1.0 two
echo "other $(git -C "$root/modules" rev-parse HEAD)" >"$root/published"
git -C "$root/modules" checkout -q -b feature
fix three
passes plan feature
expect "$(planned publish)" true

fresh "main's engine is published by its release alone"
refuses plan main
says "published by its release"

fresh "a build GitHub can't answer for stops"
branch feature 1.1.0 two
echo "other 0123456789012345678901234567890123456789" >"$root/published"
touch "$root/gh-fails"
refuses plan feature
says "GitHub can't say"

fresh "an engine that needs an app change is built and sent there, never published"
branch feature 1.1.0 two app
echo "other 0123456789012345678901234567890123456789" >"$root/published"
passes plan feature
says "needs a change in app"
expect "$(planned publish) $(planned phone)" "false 5"
passes send --test app
merge_branch feature
passes release
says "it needs a change in app"
expect "$(cat "$root/phone" 2>/dev/null)" ""
expect "$(released 1.1.0)" "$(git -C "$root/modules" rev-parse HEAD)"

fresh "a changelog that names an unknown app stops the build"
branch feature 1.1.0 two nobody
refuses plan feature
says "names an app that isn't in engine/apps.json"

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
echo "the app's own change" >"$root/app/change"
git -C "$root/app" fetch -q origin engine-sync
git -C "$root/app" checkout -q FETCH_HEAD
commit_all "$root/app" "The app's change"
git -C "$root/app" push -q origin HEAD:engine-sync
fix three
checked_and_built
passes send --test app
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" three
expect "$(git -C "$root/app.git" show engine-sync:change)" "the app's own change"
fix four
checked_and_built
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

fresh "a test goes on top of a release that waits, and the release it becomes takes TEST off"
passes release
passes send app
branch feature 1.1.0 two
passes send --test app
expect "$(cat "$root/pr")" "TEST Engine 1.1.0: don't merge"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" two
merge_branch feature
passes release
passes send app
expect "$(cat "$root/pr")" "Engine 1.1.0"

fresh "a test without the release that waits doesn't replace it"
branch old 1.2.0 three
git -C "$root/modules" checkout -q main
fix two
git -C "$root/modules" push -q origin main
checked_and_built
passes release
passes send app
git -C "$root/modules" checkout -q old
refuses send --test app
says "take main into the branch"
expect "$(git -C "$root/app.git" show engine-sync:engine/src/lib.rs)" two

fresh "a test doesn't replace another branch's, nor does a release"
branch first 1.1.0 two
passes send --test app
branch second 1.1.0 three
refuses send --test app
says "tests another branch's engine"
git -C "$root/modules" checkout -q main
checked_and_built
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
checked_and_built
merge_branch feature
passes release
passes send --tested app
expect "$(app_main engine/src/lib.rs)" one
expect "$(cat "$root/pr")" "Engine 1.1.0"

one_behind "a tested engine that needs a change in the app goes in a PR, also from a version before"
branch second 1.1.0 two app
sed -i 's/^## 1.1.0/## 1.2.0\n\n- Later.\n\n&/' "$root/modules/engine/CHANGELOG.md"
echo 1.2.0 >"$root/modules/engine/VERSION"
fix three
checked_and_built
merge_branch second
passes release
expect "$(tail -n 1 "$root/phone")" "engine-v1.2.0 true"
passes send --tested app
expect "$(app_main engine/src/lib.rs)" one
expect "$(cat "$root/pr")" "Engine 1.2.0"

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

name="nothing was built or tested on the way"
[ ! -e "$root/cargo-ran" ] || bad "cargo ran"

[ "$failed" = 0 ] || exit 1
echo "Release tests passed."
