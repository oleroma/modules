#!/usr/bin/env bash
# Tests .agents/hooks/install with stand-ins for the Windows commands: an install restarts a
# running Goo lab and leaves a closed one closed.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$repo/build"
work="$(mktemp -d "$repo/build/install-test.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin"
cat >"$work/bin/powershell.exe" <<'STUB'
#!/usr/bin/env bash
case "$*" in
  *CloseMainWindow*) if [ -e "$WORK/open" ]; then rm "$WORK/open"; printf 'running\r\n'; fi ;;
  *'exit 0'*) [ -e "$WORK/open" ] ;;
esac
STUB
# The real explorer.exe exits 1 when it worked.
printf '#!/usr/bin/env bash\ntouch "$WORK/started"\nexit 1\n' >"$work/bin/explorer.exe"
printf '#!/usr/bin/env bash\necho "$2"\n' >"$work/bin/cygpath"
chmod +x "$work/bin/"*
echo new >"$work/goo-lab.exe"

# install_with <open|closed>: runs the hook with Goo lab in that state before the install.
install_with() {
  rm -rf "$work/open" "$work/started" "$work/local"
  mkdir -p "$work/local/Programs/Goo lab"
  echo old >"$work/local/Programs/Goo lab/goo-lab.exe"
  if [ "$1" = open ]; then touch "$work/open"; fi
  WORK="$work" PATH="$work/bin:$PATH" OS=Windows_NT LOCALAPPDATA="$work/local" APPDATA="$work/roaming" \
    bash "$repo/.agents/hooks/install" 0.1.0-1-abc "$work/goo-lab.exe"
  [ "$(cat "$work/local/Programs/Goo lab/goo-lab.exe")" = new ] || { echo "install: not installed ($1)"; exit 1; }
}
install_with closed
[ ! -e "$work/started" ] || { echo "install: opened a closed Goo lab"; exit 1; }
install_with open
[ -e "$work/started" ] || { echo "install: didn't restart a running Goo lab"; exit 1; }
echo "install: ok"
