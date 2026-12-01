#!/usr/bin/env bash
# Copies the engine crate into an app, as the copy the app builds from (a path dependency).
#   engine/sync.sh <destination folder>     e.g. ../swipely/native/engine, ../oryx-win/engine
# Run by .github/workflows/sync-engine.yml on every merge to main, and by hand during work on a
# branch. The copy is replaced whole; ENGINE_VERSION names the modules commit it came from.
# Never edit the copy in an app: change the engine here and sync again.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dest="${1:?usage: engine/sync.sh <destination folder>}"
src="$here/rust"
commit="$(git -C "$here" rev-parse HEAD)"
dirty="$(git -C "$here" status --porcelain -- rust | head -1)"

rm -rf "$dest"
mkdir -p "$dest"
cp "$src/Cargo.toml" "$dest/"
cp -r "$src/src" "$dest/src"
# The look's golden scenes, for the app's own check of its shader (engine::look::golden).
mkdir -p "$dest/spec/look"
cp "$here/spec/look/scenes.txt" "$dest/spec/look/"
{
  echo "$commit${dirty:+ (with uncommitted changes)}"
} > "$dest/ENGINE_VERSION"
cat > "$dest/README.md" <<TXT
# engine (copy)

A copy of the shared engine from \`oleroma/modules\` (\`engine/rust\`), commit in \`ENGINE_VERSION\`.
Don't edit it here: change the engine in modules, where its reference tests live, and sync it again
(\`engine/sync.sh\`; on every merge to modules \`main\` a PR named "Engine <commit>" does it).
TXT
echo "engine $commit -> $dest"
