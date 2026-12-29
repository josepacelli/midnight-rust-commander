#!/usr/bin/env bash
# Gera um .deb do Midnight Rust Commander usando Docker (funciona a partir do macOS/Linux).
# Uso: ./packaging/linux/build-deb.sh [amd64|arm64]   (padrão: arquitetura do host)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
case "${1:-$(uname -m)}" in
  amd64|x86_64) ARCH=amd64; PLATFORM=linux/amd64 ;;
  arm64|aarch64) ARCH=arm64; PLATFORM=linux/arm64 ;;
  *) echo "Arquitetura inválida: ${1:-}" >&2; exit 1 ;;
esac
VERSION="$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)"
OUT="$ROOT/packaging/output"
mkdir -p "$OUT"

docker run --rm --platform "$PLATFORM" \
  -v "$ROOT":/src:ro -v "$OUT":/out \
  -v mrc-cargo-registry:/usr/local/cargo/registry \
  -v "mrc-target-$ARCH":/build/target \
  -e ARCH="$ARCH" \
  rust:1-bookworm bash -euxc '
    apt-get update
    apt-get install -y --no-install-recommends pkg-config libxkbcommon-dev libwayland-dev libx11-dev libgl1-mesa-dev dpkg-dev
    mkdir -p /build/src_copy && cd /build
    cp -r /src/Cargo.toml /src/Cargo.lock /src/src /build/src_copy/ 2>/dev/null || true
    cd /build/src_copy
    CARGO_TARGET_DIR=/build/target cargo build --release --locked
    BIN=/build/target/release/midnight-rust-commander
    "$BIN" --export-icon /tmp/icon.png
    bash /src/packaging/linux/package.sh "$ARCH" "$BIN" /tmp/icon.png /out
  '
echo "Gerado: $OUT/midnight-rust-commander_${VERSION}_${ARCH}.deb"
