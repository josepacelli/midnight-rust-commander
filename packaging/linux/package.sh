#!/usr/bin/env bash
# O ícone é gerado pelo binário nativo, mesmo quando o pacote é de outra arquitetura.
set -euo pipefail
ARCH=$1
VERSION=$(awk -F'"' '/^version *= *"/ {print $2; exit}' Cargo.toml)
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT
case "$ARCH" in
  amd64) machine='Advanced Micro Devices X86-64' ;;
  arm64) machine=AArch64 ;;
  *) exit 2 ;;
esac
LC_ALL=C readelf -h "$2" | grep -F "$machine"
install -Dm755 "$2" "$PKG/usr/bin/midnight-rust-commander"
install -Dm644 "$3" "$PKG/usr/share/icons/hicolor/512x512/apps/midnight-rust-commander.png"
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
mkdir -p "$PKG/DEBIAN" "$4"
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
dpkg-deb --root-owner-group --build "$PKG" "$4/midnight-rust-commander_${VERSION}_${ARCH}.deb"
