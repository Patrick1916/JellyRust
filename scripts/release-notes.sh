#!/usr/bin/env bash
# Gibt den CHANGELOG-Abschnitt einer Version aus (für die Release-Notizen).
# Aufruf: scripts/release-notes.sh 0.2.0
set -euo pipefail
version="$1"
notes=$(awk -v v="$version" '
  /^## \[/ { if (found) exit; if (index($0, "## [" v "]") == 1) { found = 1; next } }
  found && !/^\[[^]]+\]: / { print }
' CHANGELOG.md)
if [ -z "${notes//[[:space:]]/}" ]; then
  echo "Kein Abschnitt für Version $version in CHANGELOG.md gefunden" >&2
  exit 1
fi
printf '%s\n' "$notes"
