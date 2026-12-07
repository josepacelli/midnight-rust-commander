#!/usr/bin/env bash
# Gera o instalador .pkg em packaging/output/mac/ (usa build-pkg.sh).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)/output/mac"

mkdir -p "$OUT_DIR"
"$SCRIPT_DIR/build-pkg.sh" "$OUT_DIR/Midnight Rust Commander.pkg"
