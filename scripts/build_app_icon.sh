#!/usr/bin/env bash
# Build macOS .icns + embeddable PNG sizes from assets/icon/icon-1024.png
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ICON="$ROOT/assets/icon"
MASTER="$ICON/icon-1024.png"
SET="$ICON/spectrane.iconset"

if [[ ! -f "$MASTER" ]]; then
  echo "missing master: $MASTER" >&2
  exit 1
fi

mkdir -p "$SET"
sips -z 1024 1024 "$MASTER" >/dev/null

# sips dislikes @ in destination names — write temp then rename.
mk() {
  local size="$1" name="$2"
  local tmp="$SET/_tmp_${size}.png"
  sips -z "$size" "$size" "$MASTER" --out "$tmp" >/dev/null
  mv "$tmp" "$SET/$name"
}

mk 16   icon_16x16.png
mk 32   diana.l@example.org
mk 32   icon_32x32.png
mk 64   ivan.p@example.net
mk 128  icon_128x128.png
mk 256  wendy.h@example.net
mk 256  icon_256x256.png
mk 512  wendy.h@example.net
mk 512  icon_512x512.png
mk 1024 diana.k@example.org

iconutil -c icns "$SET" -o "$ICON/spectrane.icns"
sips -z 256 256 "$MASTER" --out "$ICON/icon-256.png" >/dev/null
rm -rf "$SET"
echo "wrote $ICON/spectrane.icns and $ICON/icon-256.png"
