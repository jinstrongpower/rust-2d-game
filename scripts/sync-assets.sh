#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PRIVATE_DIR="$ROOT_DIR/web/assets-private"
ASSETS_REPO_URL="${ASSETS_REPO_URL:-https://github.com/jinstrongpower/rust-2d-game-assets.git}"

if [ -d "$PRIVATE_DIR/.git" ]; then
  echo "Updating private assets in $PRIVATE_DIR..."
  git -C "$PRIVATE_DIR" pull --ff-only
else
  if [ -d "$PRIVATE_DIR" ] && [ "$(ls -A "$PRIVATE_DIR" 2>/dev/null || true)" != "" ]; then
    echo "Error: $PRIVATE_DIR exists and is not a git repo. Move or remove it first." >&2
    exit 1
  fi
  echo "Cloning private assets from $ASSETS_REPO_URL..."
  git clone "$ASSETS_REPO_URL" "$PRIVATE_DIR"
fi

echo "Private assets synced: $PRIVATE_DIR"
echo "Run ./scripts/build.sh to refresh web/pkg/assets-manifest.json."
