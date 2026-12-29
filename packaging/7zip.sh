#!/usr/bin/env bash
# Baixa somente durante a construção; o instalador funciona offline.
set -euo pipefail
case "$1" in
  mac-arm64) file=7z2606-mac.tar.xz; hash=b6f17920b4240940461dac8ef4009891881ac44d2a5ead625ede2ec8472185dd ;;
  mac-x86_64) file=7z2606-mac-x64.tar.xz; hash=3af68b124052da7fc2a246c96b0bea6a68bfee389baa788f4cead1a133445586 ;;
  x64) file=7z2606-x64.exe; hash=9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec ;;
  arm64) file=7z2606-arm64.exe; hash=036a00d478ef81f4b4b85fb37b0f934d558341f3f51aa7d36d2a26454740e625 ;;
  *) exit 2 ;;
esac
mkdir -p "$2"
cd "$2"
curl -fsSL --retry 3 "https://github.com/ip7z/7zip/releases/download/26.06/$file" -o "$file"
if [[ $1 == mac-* ]]; then
  echo "$hash  $file" | shasum -a 256 -c -
  tar -xf "$file" 7zz License.txt
  lipo 7zz -verify_arch "${1#mac-}"
else
  echo "$hash  $file" | sha256sum -c -
  7z e -y "$file" 7z.exe 7z.dll License.txt
  test -s 7z.exe && test -s 7z.dll || exit 1
fi
rm "$file"
test -s License.txt
mv License.txt 7zip-license.txt
echo '7-Zip 26.06: https://www.7-zip.org/ — Código-fonte: https://github.com/ip7z/7zip/releases/tag/26.06' >> 7zip-license.txt
