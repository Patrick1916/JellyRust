#!/usr/bin/env bash
# Startet JellyRust kurz unter Xvfb (Software-OpenGL) und prüft, dass Fenster,
# OpenGL und der mpv-Renderer hochkommen. Optional mit Screenshot.
set -euo pipefail

BIN="${1:-target/release/jellyrust}"
LOG="$(mktemp)"
export XDG_CONFIG_HOME="$(mktemp -d)" XDG_CACHE_HOME="$(mktemp -d)"
export LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=info

xvfb-run -a -s "-screen 0 1280x800x24" timeout 15 "$BIN" >"$LOG" 2>&1 || status=$?
cat "$LOG"
# timeout beendet die App nach 15 s mit Status 124 – das ist hier der Normalfall.
if [ "${status:-0}" != "124" ]; then
  echo "App ist vorzeitig beendet worden (Status ${status:-0})"
  exit 1
fi
grep -q "mpv-Renderer bereit" "$LOG" || { echo "mpv-Renderer wurde nicht initialisiert"; exit 1; }
echo "Smoke-Test bestanden"
