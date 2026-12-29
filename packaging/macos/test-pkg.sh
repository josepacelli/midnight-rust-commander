#!/bin/bash
# Verifica o postinstall do pacote sem instalar no Mac de teste.
set -euo pipefail
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkgutil --expand-full "$1" "$stage/expanded"
script="$stage/expanded/component.pkg/Scripts/postinstall"
volume="$stage/Mac de teste"
link="$volume/usr/local/bin/midnight-rust-commander"
target="/Applications/Midnight Rust Commander.app/Contents/MacOS/midnight-rust-commander"

test -x "$stage/expanded/component.pkg/Payload${target#/Applications}"
app="$stage/expanded/component.pkg/Payload/Midnight Rust Commander.app"
test -s "$app/Contents/Resources/7zip-license.txt"
arch=${2:-$(uname -m)}
grep -q "hostArchitectures=\"$arch\"" "$stage/expanded/Distribution"
lipo "$app/Contents/MacOS/midnight-rust-commander" -verify_arch "$arch"
lipo "$app/Contents/MacOS/7zz" -verify_arch "$arch"
if [[ $arch == "$(uname -m)" ]]; then
    "$app/Contents/MacOS/7zz" i | grep -i 'Rar5' >/dev/null
fi
codesign --verify --deep --strict "$app"
for install in 1 2; do
    "$script" "$1" /Applications "$volume"
    test "$(readlink "$link")" = "$target"
done
rm "$link"
echo original > "$link"
"$script" "$1" /Applications "$volume"
test "$(cat "$link")" = original
