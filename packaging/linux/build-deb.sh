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
  -e ARCH="$ARCH" -e VERSION="$VERSION" \
  rust:1-bookworm bash -euxc '
    apt-get update
    apt-get install -y --no-install-recommends pkg-config libxkbcommon-dev libwayland-dev libx11-dev libgl1-mesa-dev dpkg-dev
    mkdir -p /build/src_copy && cd /build
    cp -r /src/Cargo.toml /src/Cargo.lock /src/src /build/src_copy/ 2>/dev/null || true
    cd /build/src_copy
    CARGO_TARGET_DIR=/build/target cargo build --release
    BIN=/build/target/release/midnight-rust-commander
    PKG=/build/pkg
    rm -rf "$PKG"
    install -Dm755 "$BIN" "$PKG/usr/bin/midnight-rust-commander"
    "$BIN" --export-icon /tmp/icon.png
    install -Dm644 /tmp/icon.png "$PKG/usr/share/icons/hicolor/512x512/apps/midnight-rust-commander.png"
    install -Dm644 /dev/stdin "$PKG/usr/share/applications/midnight-rust-commander.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Midnight Rust Commander
Comment=Gerenciador de arquivos de dois painéis
Exec=midnight-rust-commander
Icon=midnight-rust-commander
Terminal=false
Categories=Utility;FileManager;
DESKTOP
    mkdir -p "$PKG/DEBIAN"
    SIZE=$(du -sk "$PKG/usr" | cut -f1)
    cat > "$PKG/DEBIAN/control" <<CTRL
Package: midnight-rust-commander
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Installed-Size: $SIZE
Depends: libc6, libxkbcommon0, libgl1, openssh-client
Recommends: libwayland-client0, libxkbcommon-x11-0, unrar | 7zip-rar | p7zip-rar
Maintainer: Jose Pacelli <josepacelli@gmail.com>
Description: Midnight Rust Commander
 Gerenciador de arquivos gráfico de dois painéis (estilo Midnight Commander),
 escrito em Rust com egui.
CTRL
    dpkg-deb --root-owner-group --build "$PKG" "/out/midnight-rust-commander_${VERSION}_${ARCH}.deb"
  '
echo "Gerado: $OUT/midnight-rust-commander_${VERSION}_${ARCH}.deb"
