#!/usr/bin/env bash
# Cross-compila o .exe do Windows (x64 e/ou arm64) via Docker + cargo-xwin.
# Uso: ./packaging/windows/build-windows.sh [x64|arm64|all]   (padrão: all)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/packaging/output"
mkdir -p "$OUT"
WHICH="${1:-all}"
VERSION="$(grep -m1 "^version" "$ROOT/Cargo.toml" | cut -d\" -f2)"

docker run --rm \
  -v "$ROOT":/src:ro -v "$OUT":/out \
  -v mrc-cargo-registry:/usr/local/cargo/registry \
  -v mrc-xwin-cache:/root/.cache/cargo-xwin \
  -v mrc-target-win:/build/target \
  -e WHICH="$WHICH" -e VERSION="$VERSION" \
  rust:1-bookworm bash -euxc '
    apt-get update
    apt-get install -y --no-install-recommends clang lld llvm zip
    command -v cargo-xwin >/dev/null || cargo install --locked cargo-xwin
    mkdir -p /build/src_copy && cp -r /src/Cargo.toml /src/Cargo.lock /src/src /build/src_copy/
    cd /build/src_copy
    build() { # $1=alvo rust  $2=rótulo
      rustup target add "$1"
      CARGO_TARGET_DIR=/build/target cargo xwin build --release --target "$1"
      zip -j "/out/midnight-rust-commander_windows-$2-${VERSION}.zip" "/build/target/$1/release/midnight-rust-commander.exe"
    }
    case "$WHICH" in
      x64|all) build x86_64-pc-windows-msvc x64 ;;&
      arm64|all) build aarch64-pc-windows-msvc arm64 ;;
    esac
  '
ls -lh "$OUT"/*windows*
