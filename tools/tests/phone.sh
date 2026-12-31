#!/usr/bin/env bash
# Tests the engine download (engine/phone.sh sign) with a throwaway key: what it writes checks
# out as engine/PHONE-UPDATES.md says, a changed one doesn't, and another key is refused.
# Nothing leaves this computer. Run by .agents/hooks/full-check.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
fail() { echo "FAILED: $1"; exit 1; }

git init -q "$root/modules"
mkdir -p "$root/modules/engine/android" "$root/modules/engine/rust/src"
cp "$repo/engine/phone.sh" "$root/modules/engine/"
cp "$repo/engine/android/API" "$root/modules/engine/android/"
cp "$repo/engine/rust/src/pack.rs" "$root/modules/engine/rust/src/"
echo 1.2.3 >"$root/modules/engine/VERSION"
git -C "$root/modules" add -A
git -C "$root/modules" -c user.name=test -c user.email=test@example.com commit -qm engine
key="$(openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256)"
pub="$root/modules/engine/android/phone-engine.pub"
printf '%s\n' "$key" | openssl pkey -pubout >"$pub"

# sign <folder> <build> <ref>
sign() {
  mkdir -p "$root/$1"
  echo library >"$root/$1/libengine_jni.so"
  echo dll >"$root/$1/engine_dll.dll"
  ENGINE_SIGNING_KEY="$key" bash "$root/modules/engine/phone.sh" sign "$root/$1" "$2" "$3" >"$root/out" 2>&1
}
field() { sed -n 1p "$root/$1/engine.txt" | jq -r ".$2"; }
# checks <engine.txt>: its signature is by the public key
checks() {
  sed -n 2p "$1" | base64 -d >"$root/sig"
  sed -n 1p "$1" | tr -d '\n' | openssl dgst -sha256 -verify "$pub" -signature "$root/sig" >/dev/null 2>&1
}

sign release 7 engine-v1.2.3 || fail "a release isn't signed: $(cat "$root/out")"
checks "$root/release/engine.txt" || fail "the signature doesn't check out"
[ "$(wc -l <"$root/release/engine.txt" | tr -d ' ')" = 2 ] || fail "engine.txt isn't two lines"
[ "$(field release kind) $(field release version) $(field release build)" = "release 1.2.3 7" ] || fail "a release's manifest"
[ "$(field release link)" = "$(grep -o "API: u32 = [0-9]*" "$repo/engine/rust/src/pack.rs" | grep -o "[0-9]*$")" ] || fail "the table's version"
lib="$root/release/$(field release file)"
[ "$(field release sha256)" = "$(sha256sum "$lib" | cut -d ' ' -f 1)" ] || fail "the library's hash"
[ "$(field release size)" = "$(wc -c <"$lib" | tr -d ' ')" ] || fail "the library's size"
sed 's/"build":7/"build":8/' "$root/release/engine.txt" >"$root/changed"
if checks "$root/changed"; then fail "a changed manifest checks out"; fi

# Windows' own text, signed by the same key: neither app can take the other's.
windows="$root/release/engine-windows.txt"
checks "$windows" || fail "the Windows signature doesn't check out"
[ "$(sed -n 1p "$windows" | jq -r '"\(.abi) \(.build) \(.file)"')" = "x86_64-windows 7 engine-7.dll" ] || fail "the Windows manifest"
[ "$(sed -n 1p "$windows" | jq '.api == .link')" = true ] || fail "Oryx's api isn't the table's"
[ "$(sed -n 1p "$windows" | jq -r .sha256)" = "$(sha256sum "$root/release/engine-7.dll" | cut -d ' ' -f 1)" ] || fail "the dll's hash"
[ "$(field release abi)" = arm64-v8a ] || fail "the phone's manifest"

# Only one kind built: only that one is signed.
mkdir "$root/one"
echo dll >"$root/one/engine_dll.dll"
ENGINE_SIGNING_KEY="$key" bash "$root/modules/engine/phone.sh" sign "$root/one" 7 main >"$root/out" 2>&1 || fail "the dll alone isn't signed: $(cat "$root/out")"
[ ! -e "$root/one/engine.txt" ] || fail "a phone's engine that wasn't built is signed"

sign branch 8 some/branch || fail "a branch isn't signed: $(cat "$root/out")"
[ "$(field branch kind) $(field branch ref)" = "test some/branch" ] || fail "a branch's manifest"

key="$(openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256)"
if sign other 9 main; then fail "another key signs"; fi
grep -q "isn't the key" "$root/out" || fail "another key isn't named: $(cat "$root/out")"
key=""
if sign none 9 main; then fail "signs without a key"; fi

# The next build number is one more than the highest published, of either kind.
mkdir "$root/bin"
printf '#!/usr/bin/env bash\ncat "%s"\n' "$root/assets" >"$root/bin/gh"
chmod +x "$root/bin/gh"
next_build() { PATH="$root/bin:$PATH" bash "$root/modules/engine/phone.sh" next-build 2>/dev/null; }
printf '%s\n' engine.txt engine-windows.txt libengine_jni-9.so libengine_jni-21.so engine-22.dll engine-8.dll >"$root/assets"
[ "$(next_build)" = 23 ] || fail "the next build number"
echo engine.txt >"$root/assets"
if next_build; then fail "counts on from nothing"; fi
echo "engine download: ok"
