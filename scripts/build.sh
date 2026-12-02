#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CORE_MANIFEST="$ROOT_DIR/core/Cargo.toml"
TARGET="wasm32-unknown-unknown"
OUT_DIR="$ROOT_DIR/web/pkg"

if ! rustup target list --installed | grep -q "^${TARGET}$"; then
  echo "Installing Rust target: ${TARGET}..."
  rustup target add "${TARGET}"
fi

echo "Building Rust WASM core (${TARGET}, release)..."
cargo build --manifest-path "$CORE_MANIFEST" --target "$TARGET" --release

mkdir -p "$OUT_DIR"
cp "$ROOT_DIR/core/target/${TARGET}/release/rust_2d_game_core.wasm" "$OUT_DIR/rust_2d_game_core.wasm"

echo "Build complete: $OUT_DIR/rust_2d_game_core.wasm"
echo "Run locally with: python3 -m http.server 8080 --directory \"$ROOT_DIR/web\""
