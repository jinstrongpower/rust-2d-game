#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CORE_MANIFEST="$ROOT_DIR/core/Cargo.toml"
TARGET="wasm32-unknown-unknown"
OUT_DIR="$ROOT_DIR/web/pkg"
PRIVATE_ASSETS_DIR="$ROOT_DIR/web/assets-private"

if ! rustup target list --installed | grep -q "^${TARGET}$"; then
  echo "Installing Rust target: ${TARGET}..."
  rustup target add "${TARGET}"
fi

echo "Building Rust WASM core (${TARGET}, release)..."
cargo build --manifest-path "$CORE_MANIFEST" --target "$TARGET" --release

mkdir -p "$OUT_DIR"
cp "$ROOT_DIR/core/target/${TARGET}/release/rust_2d_game_core.wasm" "$OUT_DIR/rust_2d_game_core.wasm"

# Generate asset override manifest (zero-404 lookup for web/assets-private/)
python3 - "$PRIVATE_ASSETS_DIR" "$OUT_DIR/assets-manifest.json" <<'PY'
import json, pathlib, sys

private_dir = pathlib.Path(sys.argv[1])
manifest_path = pathlib.Path(sys.argv[2])
overrides = []

if private_dir.is_dir():
    for path in sorted(private_dir.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(private_dir)
        # Skip hidden files/dirs (.git, .github, .pack_state.json), raw sources, scripts, and docs
        if any(part.startswith(".") for part in rel.parts):
            continue
        if rel.parts[0] in {"raw", "scripts"} or rel.name == "README.md":
            continue
        overrides.append(rel.as_posix())

manifest_path.write_text(
    json.dumps({"overrides": overrides}, indent=2) + "\n",
    encoding="utf-8",
)
print(f"Asset manifest generated: {manifest_path} ({len(overrides)} private overrides)")
PY

# Generate build-flags.json (Method A admin gate: enabled only when WITH_ADMIN=1)
if [ "${WITH_ADMIN:-0}" = "1" ]; then
  printf '{\n  "adminEnabled": true\n}\n' > "$OUT_DIR/build-flags.json"
  echo "Build flags generated: $OUT_DIR/build-flags.json (adminEnabled=true)"
else
  printf '{\n  "adminEnabled": false\n}\n' > "$OUT_DIR/build-flags.json"
  echo "Build flags generated: $OUT_DIR/build-flags.json (adminEnabled=false)"
fi

echo "Build complete: $OUT_DIR/rust_2d_game_core.wasm"
echo "Run locally with: python3 -m http.server 8080 --directory \"$ROOT_DIR/web\""
