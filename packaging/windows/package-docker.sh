#!/usr/bin/env bash
# Mesmo empacotamento para os executáveis locais e os produzidos no Windows pelo CI.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(awk -F'"' '/^version *= *"/ {print $2; exit}' "$root/Cargo.toml")
mkdir -p "$root/packaging/output"
docker build -q -t mrc-wixl:trixie "$root/packaging/windows"
for arch in "$@"; do
  docker run --rm -v "$root/packaging:/pkg:ro" -v "$root/packaging/output:/out" \
    mrc-wixl:trixie bash /pkg/windows/package.sh "$arch" "$version" \
    "/out/bin-$arch/midnight-rust-commander.exe" /out wixl
done
