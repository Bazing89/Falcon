#!/bin/bash
# usage, from the Mac: ~/falcon-build/pc-sh <lane> 'bash tools/release/windows.sh'
set -euo pipefail
export CARGO_INCREMENTAL=0
export KELVIN_REF=D:/kelvin/ref KELVIN_OFFLINE=1
export RUSTFLAGS="--remap-path-prefix=$USERPROFILE=~"
out=C:/kelvin-build/release-0.2.0
scratch=$TMP/release
exe=Falcon-windows-x64.exe
sevenzip="/c/Program Files/7-Zip/7z.exe"
t() { local name=$1 s; shift; s=$(date +%s); "$@" || return; echo "== $name: $(($(date +%s) - s)) s"; }

git log --oneline -1
t build cargo build --release --locked --bin falcon-app --bin falcon --bin xtask
rm -rf "$out/Falcon" "$out/$exe" "$out"/win-*.png "$scratch"
mkdir -p "$out" "$scratch"
t package cargo run -q --release --locked --bin xtask -- package "$out/Falcon" --stock-from C:/kelvin-build/kicad-stock/share/kicad
printf '@echo off\r\nstart "" "%%~dp0bin\\falcon-app.exe"\r\n' > "$out/Falcon/Start Falcon.cmd"
t package-check cargo run -q --release --locked --bin xtask -- package-check "$out/Falcon"

cp -r "$KELVIN_REF/kicad/demos/pic_programmer" "$scratch/pic_programmer"
snap() { local name=$1; shift; timeout 180 "$out/Falcon/bin/falcon-app.exe" "$@" --size 1440x900 --scale 1 --snap "$out/win-$name.png" > "$scratch/$name.log" 2>&1 || { tail -20 "$scratch/$name.log"; return 1; }; }
t snap-wizard snap wizard --scene first-run-1 --at 1
t snap-intro snap intro --scene first-run-intro --at 6
t snap-board snap board --at 3 "$scratch/pic_programmer/pic_programmer.kicad_pro"

cd "$out"
echo "Windows package is unsigned"
t archive "$sevenzip" a -bso0 -bsp0 -t7z -mx=5 -mmt=8 -sfx7z.sfx "$exe" Falcon
t unpack "$sevenzip" x -bso0 -bsp0 -y "-o$scratch/unpacked" "$exe"
find "$scratch/unpacked/Falcon" -type f -printf '%s\n' | awk '{ total += $1 } END { if (!total) exit 1; printf "Windows unpacked bytes = %.0f\n", total }'
"$scratch/unpacked/Falcon/bin/falcon.exe" version
stat -c '%n archive bytes = %s' "$exe"
sha256sum "$exe"
rm -rf "$scratch"
