#!/usr/bin/env bash
# Baut das pacman-Paket (.pkg.tar.zst) aus einem fertigen Programm.
# Aufruf (in einem Arch-System, nicht als root):
#   scripts/build-arch-package.sh target/release/jellyrust [Zielordner]
set -euo pipefail

bin=${1:?Pfad zum fertigen Programm fehlt}
out=${2:-dist}
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 '^version = ' "$root/Cargo.toml" | cut -d '"' -f2)
id=io.github.patrick1916.JellyRust

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sed "s/^pkgver=.*/pkgver=$version/" "$root/packaging/arch/PKGBUILD" > "$work/PKGBUILD"
install -m755 "$bin" "$work/jellyrust"
cp "$root/LICENSE" "$root/README.md" "$root/CHANGELOG.md" "$work/"
cp "$root/packaging/linux/$id.desktop" "$root/packaging/linux/$id.metainfo.xml" "$work/"
cp "$root/assets/jellyrust.png" "$work/jellyrust-256.png"
cp "$root/assets/jellyrust-512.png" "$work/jellyrust-512.png"

(cd "$work" && PKGDEST="$work/out" makepkg --nodeps --force --noconfirm)
mkdir -p "$out"
cp "$work"/out/*.pkg.tar.zst "$out/"
ls -l "$out"/*.pkg.tar.zst
