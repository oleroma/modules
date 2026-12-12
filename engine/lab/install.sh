#!/usr/bin/env bash
# Installs a built goo-lab.exe for the user at %LOCALAPPDATA%\Programs\Goo lab and adds
# "Goo lab" to the Start menu, as oryx-win's install does. Never starts or stops Goo lab.
# Usage: bash install.sh [path to goo-lab.exe]   (default: the repo's build/lab-target release exe)
set -euo pipefail
[ "${OS:-}" = Windows_NT ] && [ -n "${LOCALAPPDATA:-}" ] ||
  { echo "result: skipped (not on Windows)"; exit 0; }
here="$(cd "$(dirname "$0")" && pwd)"
exe="${1:-$here/../../build/lab-target/release/goo-lab.exe}"
[ -f "$exe" ] || { echo "result: failed (no exe at $exe; build it first)"; exit 1; }
dest="$(cygpath -u "$LOCALAPPDATA")/Programs/Goo lab"
app_exe="$dest/goo-lab.exe"
export APP_EXE_W
APP_EXE_W="$(cygpath -w "$app_exe")"
mkdir -p "$dest"

running() {
  powershell.exe -NoProfile -NonInteractive -Command '$p = @(Get-Process -Name goo-lab -ErrorAction SilentlyContinue | Where-Object { -not $_.Path -or $_.Path -eq $env:APP_EXE_W }); if ($p.Count -gt 0) { exit 0 } else { exit 1 }' </dev/null
}
if [ -f "$app_exe" ] && running; then
  echo "result: busy (Goo lab is open; close it and run this again)"; exit 1
fi
# Copied under another name first, so a half-copied exe never sits in place.
cp -f "$exe" "$app_exe.tmp"
mv -f "$app_exe.tmp" "$app_exe"
# Microsoft's newer shader compiler (DXC) from the Windows SDK, beside the exe, as oryx-win's
# install does: Rune uses it when it's there, the old FXC otherwise. FXC's compute code ran the gas
# three times slower (Goo lab's Gas at Cell size 2: 4 fps).
dxc_dir="$(ls -d "/c/Program Files (x86)/Windows Kits/10/bin/"10.*/x64 2>/dev/null | sort -V | tail -1 || true)"
if [ -n "$dxc_dir" ] && [ -f "$dxc_dir/dxcompiler.dll" ] && [ -f "$dxc_dir/dxil.dll" ]; then
  cp -f "$dxc_dir/dxcompiler.dll" "$dxc_dir/dxil.dll" "$dest/"
else
  echo "note: No DXC in the Windows SDK; Goo lab compiles its shaders with FXC (slow gas)."
fi

lnk="$(cygpath -w "$APPDATA")\\Microsoft\\Windows\\Start Menu\\Programs\\Goo lab.lnk"
powershell.exe -NoProfile -NonInteractive -Command "\$s = (New-Object -ComObject WScript.Shell).CreateShortcut('$lnk'); \$s.TargetPath = \$env:APP_EXE_W; \$s.WorkingDirectory = '$(cygpath -w "$dest")'; \$s.Description = 'Goo lab: the engine liquid with sliders'; \$s.Save()" </dev/null \
  || echo "note: Couldn't create the Start menu shortcut."
echo "result: installed at $LOCALAPPDATA\\Programs\\Goo lab, Start menu entry \"Goo lab\""
