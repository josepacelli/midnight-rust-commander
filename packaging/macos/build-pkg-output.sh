#!/usr/bin/env bash
# Gera o instalador .pkg em packaging/output/ (usa build-pkg.sh).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)/output"

VERSION="$(awk -F'"' '/^version *= *"/ { print $2; exit }' "$SCRIPT_DIR/../../Cargo.toml")"
# Sem argumento, gera o pacote para a arquitetura do Mac que compila.
ARCH=${1:-$(uname -m)}
case "$ARCH" in
  arm64) SUFFIX=arm64 ;;
  x86_64) SUFFIX=intel ;;
  *) echo "Arquitetura não suportada: $ARCH" >&2; exit 1 ;;
esac
mkdir -p "$OUT_DIR"
"$SCRIPT_DIR/build-pkg.sh" "$OUT_DIR/Midnight-Rust-Commander-$VERSION-$SUFFIX.pkg" "$ARCH"
