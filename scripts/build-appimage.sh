#!/usr/bin/env bash
# Baut das AppImage: JellyRust samt libmpv und allen Bibliotheken, die nicht
# zum Grundsystem gehören (linuxdeploy), plus yt-dlp für YouTube-Trailer.
#
#   ./scripts/build-appimage.sh <version> [binary] [ausgabeordner]
set -euo pipefail

VERSION="$1"
BIN="${2:-target/release/jellyrust}"
OUT="${3:-dist}"
APP_ID=io.github.patrick1916.JellyRust
WORK="$(mktemp -d)"
TOOLS="${TOOLS_DIR:-$HOME/.cache/jellyrust-tools}"
mkdir -p "$TOOLS" "$OUT"

fetch() { # url ziel
  [ -s "$2" ] || curl -fsSL --retry 3 -o "$2" "$1"
}
fetch https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage "$TOOLS/linuxdeploy"
fetch https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp "$WORK/yt-dlp"
chmod +x "$TOOLS/linuxdeploy" "$WORK/yt-dlp"

APPDIR="$WORK/AppDir"
install -Dm755 "$BIN" "$APPDIR/usr/bin/jellyrust"
install -Dm755 "$WORK/yt-dlp" "$APPDIR/usr/bin/yt-dlp"
install -Dm644 assets/jellyrust-512.png "$WORK/icons/$APP_ID.png"
install -Dm644 LICENSE "$APPDIR/usr/share/doc/jellyrust/LICENSE"

# Ohne FUSE (CI, Container): AppImage-Werkzeuge entpackt ausführen.
export APPIMAGE_EXTRACT_AND_RUN=1
export LDAI_OUTPUT="$OUT/jellyrust-$VERSION-linux-x86_64.AppImage"
"$TOOLS/linuxdeploy" \
  --appdir "$APPDIR" \
  --executable "$APPDIR/usr/bin/jellyrust" \
  --desktop-file "packaging/linux/$APP_ID.desktop" \
  --icon-file "$WORK/icons/$APP_ID.png" \
  --output appimage

rm -rf "$WORK"
echo "AppImage: $LDAI_OUTPUT"
