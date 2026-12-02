#!/usr/bin/env bash
set -euo pipefail

# Checks BOTH GitHub (rust-2d-game-assets) AND Google Drive (rust-2d-game-raw)
# for new/updated raw GIF/MP4/PNG files, downloads only changed files, and
# runs zero-token sprite sheet packing without loading images into LLM vision.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PRIVATE_DIR="$ROOT_DIR/web/assets-private"
DRIVE_ROOT_FOLDER_ID="${DRIVE_ROOT_FOLDER_ID:-1zqW8FlFuV99NXdDMK6kfjJF0Q0-aruW4}"

# 1. Sync GitHub private assets repository
"$ROOT_DIR/scripts/sync-assets.sh"

# 2. Check Google Drive raw folder (if gdrive CLI is available and logged in)
if command -v gdrive >/dev/null 2>&1; then
  echo "Checking Google Drive folder (rust-2d-game-raw: $DRIVE_ROOT_FOLDER_ID)..."
  python3 - "$DRIVE_ROOT_FOLDER_ID" "$PRIVATE_DIR" <<'PY'
import json, pathlib, subprocess, sys

folder_id = sys.argv[1]
private_dir = pathlib.Path(sys.argv[2])
raw_dir = private_dir / "raw"
state_path = private_dir / ".drive_sync_state.json"
state = json.loads(state_path.read_text(encoding="utf-8")) if state_path.is_file() else {}

def gdrive_ls(fid: str) -> list[dict]:
    res = subprocess.run(
        ["gdrive", "readonly", "ls", fid, "--max", "100", "--json"],
        capture_output=True, text=True, check=False,
    )
    if res.returncode != 0 or not res.stdout.strip():
        return []
    return json.loads(res.stdout)

downloaded = 0
for char_folder in gdrive_ls(folder_id):
    if char_folder.get("mimeType") != "application/vnd.google-apps.folder":
        continue
    char_name = char_folder["name"]
    dest_dir = raw_dir / char_name
    dest_dir.mkdir(parents=True, exist_ok=True)

    for item in gdrive_ls(char_folder["id"]):
        if item.get("mimeType") == "application/vnd.google-apps.folder":
            continue
        fid = item["id"]
        fname = item["name"]
        mtime = item.get("modifiedTime", "")
        key = f"{char_name}/{fname}"
        dest = dest_dir / fname
        if state.get(key) == mtime and dest.is_file():
            continue
        print(f"Downloading from Drive: {key}")
        subprocess.run(
            ["gdrive", "readonly", "download", fid, "--out", str(dest)],
            check=True,
        )
        state[key] = mtime
        downloaded += 1

state_path.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")
print(f"Google Drive check complete: {downloaded} new/updated file(s).")
PY
else
  echo "gdrive CLI not found; skipped Google Drive check."
fi

# 3. Run zero-token sprite packer
if [ -f "$PRIVATE_DIR/scripts/pack_sprites.py" ]; then
  python3 "$PRIVATE_DIR/scripts/pack_sprites.py" --root "$PRIVATE_DIR"
else
  echo "Warning: $PRIVATE_DIR/scripts/pack_sprites.py not found."
fi
