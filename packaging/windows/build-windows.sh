#!/usr/bin/env bash
# Cross-compila o .exe do Windows (x64 e/ou arm64) via Docker + cargo-xwin.
# Uso: ./packaging/windows/build-windows.sh [x64|arm64|all]   (padrão: all)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/packaging/output"
mkdir -p "$OUT"
WHICH="${1:-all}"
case "$WHICH" in
  x64|arm64) arches=("$WHICH") ;;
  all) arches=(x64 arm64) ;;
  *) echo "Arquitetura inválida: $WHICH" >&2; exit 2 ;;
esac

docker run --rm \
  -v "$ROOT":/src:ro -v "$OUT":/out \
  -v mrc-cargo-registry:/usr/local/cargo/registry \
  -v mrc-xwin-cache:/root/.cache/cargo-xwin \
  -v mrc-target-win:/build/target \
  -e WHICH="$WHICH" \
  rust:1-bookworm bash -euxc '
    apt-get update
    apt-get install -y --no-install-recommends clang lld llvm
    command -v cargo-xwin >/dev/null || cargo install --locked cargo-xwin
    mkdir -p /build/src_copy && cp -r /src/Cargo.toml /src/Cargo.lock /src/src /build/src_copy/
    cd /build/src_copy
    build() { # $1=alvo rust  $2=rótulo
      rustup target add "$1"
      CARGO_TARGET_DIR=/build/target cargo xwin build --release --locked --target "$1"
      install -Dm755 "/build/target/$1/release/midnight-rust-commander.exe" "/out/bin-$2/midnight-rust-commander.exe"
    }
    case "$WHICH" in
      x64|all) build x86_64-pc-windows-msvc x64 ;;&
      arm64|all) build aarch64-pc-windows-msvc arm64 ;;
    esac
  '
bash "$ROOT/packaging/windows/package-docker.sh" "${arches[@]}"
ls -lh "$OUT"/*windows*
