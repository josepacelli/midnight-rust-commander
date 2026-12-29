#!/usr/bin/env bash
# Empacota o binário nativo do CI ou o compilado pelo cargo-xwin.
set -euo pipefail
arch=$1
version=$2
exe=$(realpath "$3")
out=$(realpath "$4")
dir=$(cd "$(dirname "$0")" && pwd)
base="midnight-rust-commander_windows-$arch-$version"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cd "$stage"
cp "$exe" midnight-rust-commander.exe
cp "$dir/installer.wxs" .
if [[ $5 == wix ]]; then
  pwsh -NoProfile -Command "Compress-Archive -Path midnight-rust-commander.exe -DestinationPath '$base.zip' -ErrorAction Stop"
  candle.exe -nologo -arch "$arch" -dVersion="$version" installer.wxs
  light.exe -nologo -out "$base.msi" installer.wixobj
  mv "$base.zip" "$base.msi" "$out/"
  exit 0
fi
[[ $5 == wixl ]] || exit 2
zip -q "$base.zip" midnight-rust-commander.exe
wixl -a x64 -D Version="$version" -o "$base.msi" installer.wxs
# wixl 0.106 só conhece x64 para componentes de 64 bits. O MSI não usa ações nativas.
if [[ $arch == arm64 ]]; then
  msibuild "$base.msi" -s 'Midnight Rust Commander' 'Jose Pacelli' 'Arm64;1033'
fi
msiinfo suminfo "$base.msi" | grep -i "Template: $arch;1033"
msiinfo export "$base.msi" Shortcut | grep '^StartMenu'
msiinfo export "$base.msi" Upgrade | grep 'WIX_UPGRADE_DETECTED'
msiextract -C check "$base.msi"
cmp midnight-rust-commander.exe "$(find check -name midnight-rust-commander.exe -type f)"
mv "$base.zip" "$base.msi" "$out/"
