# JellyRust

Ein schneller, nativer Jellyfin-Player für **Windows und Linux**, geschrieben in Rust.
Oberfläche mit [Slint](https://slint.dev), Wiedergabe mit [libmpv](https://mpv.io) –
kein eingebetteter Browser, kein Electron.

JellyRust ist ein **reiner Player**: Anmelden, Bibliothek durchstöbern, abspielen.
Server-Einstellungen bleiben in der Jellyfin-Weboberfläche.

> Status: **Meilenstein 1** (erste lauffähige Version). Getestet gegen Jellyfin 12.4.

## Was schon geht

- Anmeldung mit Serveradresse, Benutzername und Passwort; die Sitzung bleibt gespeichert
  (Token im Schlüsselbund des Systems)
- Bibliotheken (Filme, Serien, Sammlungen, Ordner) als Raster mit Postern
  - Poster werden nur für den sichtbaren Bereich geladen und auf der Festplatte zwischengespeichert,
    damit auch große Bibliotheken flüssig bleiben
- Serien: alle Folgen in Reihenfolge, die nächste Folge startet automatisch
- Wiedergabe mit libmpv direkt im Fenster (Direct Play, Transcoding nur als Rückfall)
  - Fortsetzen an der gespeicherten Stelle, Fortschritt und "gesehen" werden an den Server gemeldet
  - Ton- und Untertitelspur wechseln, externe Untertitel vom Server
  - Vollbild, Lautstärke, Spulen
  - eigene `mpv.conf` möglich (siehe unten)

## Tastenkürzel im Player

| Taste | Aktion |
|---|---|
| Leertaste, `k`, `p`, Klick | Pause / Weiter |
| ← / → | 5 s zurück / vor (mit Umschalt: 60 s) |
| ↑ / ↓, Mausrad | Lauter / Leiser |
| `m` | Stumm |
| `f`, F11, Doppelklick | Vollbild |
| `a` bzw. `#` | Nächste Tonspur |
| `s` bzw. `j` | Nächste Untertitelspur |
| Esc | Vollbild verlassen bzw. zurück zur Bibliothek |
| `q`, Rücktaste | Zurück zur Bibliothek |

## Installation

Fertige Builds gibt es als Artefakte der [GitHub Actions](../../actions) (Windows: ZIP mit
`jellyrust.exe` und `libmpv-2.dll`; Linux: `jellyrust` als tar.gz). Installer (MSI) und
Flatpak/AppImage folgen in einem späteren Meilenstein.

Unter Linux wird libmpv vom System benötigt, z. B.:

```sh
sudo apt install libmpv2        # Debian/Ubuntu
sudo pacman -S mpv              # Arch
sudo dnf install mpv-libs       # Fedora
```

## Selbst bauen

Voraussetzung: aktuelles Rust (stable, mindestens 1.88).

**Linux**

```sh
sudo apt install libmpv-dev libfontconfig1-dev libxkbcommon-dev
cargo run --release
```

**Windows** (PowerShell in einer Visual-Studio-Entwicklerumgebung, mit `gh` und 7-Zip)

```powershell
./scripts/fetch-libmpv.ps1          # lädt libmpv nach third_party/mpv und erzeugt mpv.lib
cargo build --release
copy third_party\mpv\libmpv-2.dll target\release\
target\release\jellyrust.exe
```

## Einstellungen und Daten

| | Linux | Windows |
|---|---|---|
| Einstellungen | `~/.config/jellyrust/` | `%APPDATA%\JellyRust\JellyRust\config\` |
| Eigene mpv-Konfiguration | `~/.config/jellyrust/mpv/mpv.conf` | `...\config\mpv\mpv.conf` |
| Bilder-Cache | `~/.cache/jellyrust/images/` | `%LOCALAPPDATA%\JellyRust\JellyRust\cache\images\` |

Das Zugriffstoken liegt in der Windows-Anmeldeinformationsverwaltung bzw. im Secret Service
(GNOME Keyring, KWallet). Gibt es keinen, wird es in einer nur für den Benutzer lesbaren
Datei im Einstellungsordner gespeichert.

## Aufbau

```
crates/jf-api     schlanker Jellyfin-API-Client (reqwest + serde), Jellyfin 12.x
crates/jr-player  libmpv-Anbindung: Steuerung, Ereignisse, OpenGL-Render-API
app/              die App: Slint-Oberfläche (app/ui) und Logik (app/src)
scripts/          CI-Hilfen: Jellyfin-Testserver, libmpv für Windows, Smoke-Test
```

mpv zeichnet über die Render-API in den OpenGL-Framebuffer des Fensters, bevor Slint die
Bedienelemente darüber legt (OpenGL-Underlay).

## Tests

```sh
cargo test --workspace
# zusätzlich gegen einen echten Jellyfin-Server in Docker:
./scripts/ci-jellyfin.sh
JELLYFIN_TEST_URL=http://localhost:8096 JELLYFIN_TEST_USER=jellyrust JELLYFIN_TEST_PASSWORD=test123 \
  cargo test -p jf-api --test live_server
```

## Nächste Meilensteine

1. ~~Grundgerüst: Anmeldung, Bibliotheken, Wiedergabe~~ (dieser Stand)
2. Startseite (Weiterschauen, Nächste Folge, Neu hinzugefügt), Detailseiten, Suche, Quick Connect
3. Spurauswahl als Menü, Intro überspringen, Trickplay-Vorschaubilder, Cache für schnelleren Start
4. Installer: MSI und portables ZIP für Windows, Flatpak und AppImage für Linux

## Lizenz

GPL-3.0-or-later, siehe [LICENSE](LICENSE). libmpv und FFmpeg stehen unter (L)GPL.
