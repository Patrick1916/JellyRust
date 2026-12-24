# JellyRust

Ein schneller, nativer Jellyfin-Player für **Windows und Linux**, geschrieben in Rust.
Dazu gibt es eine **Android-App** (Kotlin, ebenfalls mit mpv) und eine **Samsung-TV-App**.
Oberfläche mit [Slint](https://slint.dev), Wiedergabe mit [libmpv](https://mpv.io) –
kein eingebetteter Browser, kein Electron.

JellyRust ist ein **reiner Player**: Anmelden, Bibliothek durchstöbern, abspielen.
Server-Einstellungen bleiben in der Jellyfin-Weboberfläche.

> Status: **Fire-TV-Version der Android-App** (Version 0.15.0). Getestet gegen Jellyfin 12.4.

![Startseite](docs/screenshots/startseite.png)

## Was schon geht

- **Anmeldung** mit Benutzername und Passwort oder per **Quick Connect** (Code in der
  Jellyfin-Weboberfläche bestätigen); die Sitzung bleibt gespeichert (Token im Schlüsselbund)
- **Startseite** mit großem Titelbild (mit Trailer im Hintergrund, wenn einer da ist) und den Reihen „Weiterschauen“, „Nächste Folgen“ und
  „Neu in …“ für jede Bibliothek
  - erscheint beim Start sofort aus dem Zwischenspeicher und wird danach im Hintergrund
    aktualisiert (auch wenn der Server gerade nicht erreichbar ist)
- **Bibliotheken** als Posterraster, sortierbar (Name, zuletzt hinzugefügt, Erscheinungsjahr,
  Bewertung), Filter „Nur ungesehene“
  - Poster werden nur für den sichtbaren Bereich geladen und zwischengespeichert,
    damit auch große Bibliotheken flüssig bleiben; bis dahin zeigt eine unscharfe
    Farbvorschau (BlurHash), was kommt
- **Detailseiten** für Filme, Serien und Folgen: Hintergrundbild, Genres, Bewertung,
  Altersfreigabe, Beschreibung, Fortschritt; „Fortsetzen“, „Von vorn“, gesehen, Favorit
- **Besetzung & Team** auf Film- und Serienseiten (Regie, Drehbuch, Darsteller mit Rolle und Foto)
- **Personenseiten** mit Foto, Lebensdaten, Biografie und allen Filmen und Serien aus deiner
  Bibliothek; mit Seerr zusätzlich die Titel, die dir von der Person noch fehlen, zum Anfragen
- **Serien** mit Staffelübersicht (alle Staffeln als Kacheln mit Stand) und Folgenliste; „Abspielen“ startet die nächste ungesehene
  Folge, danach geht es automatisch weiter
- **IMDb-Wertungen** direkt von IMDb für Filme, Serien und jede einzelne Folge; Staffelkacheln
  zeigen den Durchschnitt ihrer Folgen
- **Ähnliche Titel** auf Film- und Serienseiten
- **Mittlere Maustaste** zum automatischen Scrollen (klicken, Maus bewegen)
- **Favoriten** als eigene Seite in der Seitenleiste
- **Eigene Listen** (Jellyfin-Wiedergabelisten): auf jeder Film- und Serienseite mit „Zur Liste“
  hinzufügen oder entfernen, neue Listen anlegen, umbenennen, löschen und mit „Alle abspielen“
  der Reihe nach schauen. Die Listen sind auch in der Weboberfläche und den anderen Apps da
- **Filter** in den Bibliotheken nach Genre, Jahrzehnt, Bewertung und „Nur ungesehene“
- **Suche** über Filme, Serien, Folgen und Personen, Ergebnisse schon beim Tippen
- **Gemeinsam schauen** (Jellyfin SyncPlay): Gruppen anlegen oder beitreten, Pause und Spulen gelten für alle
- **Discord-Status** (abschaltbar): zeigt Titel bzw. Serie und Folge, ohne Programmnamen
- **Seerr-Anbindung** (optional, unter *Einstellungen*): Die Suche zeigt auch Filme und
  Serien, die noch fehlen, gekennzeichnet („Fehlt“, „Angefragt“ …), und fragt sie mit
  einem Klick bei Seerr an. Bei Serien lassen sich einzelne Staffeln wählen, dazu 4K und
  (mit der Seerr-Berechtigung „Erweiterte Anfragen“) Server, Qualitätsprofil, Zielordner,
  Sprachprofil und Tags. Angemeldet wird mit dem Jellyfin-Benutzer (Quick Connect
  oder Passwort)
- **Player** mit libmpv direkt im Fenster (Direct Play, Transcoding nur als Rückfall)
  - Seekbar mit Zeitvorschau, 10 s zurück / 30 s vor, nächste Folge
  - Folgenliste im Player (Staffel wechseln, andere Folge starten)
  - **Mini-Player:** Video läuft klein in der Ecke weiter, während man stöbert (Taste `I`)
  - „Endet um …“-Uhrzeit, Geschwindigkeit 0,25× bis 2×
  - Countdown „Nächste Folge in …“ beim Abspann
  - Ton- und Untertitelspur werden pro Serie gemerkt
  - **Vorschaubilder beim Spulen** (Trickplay), wenn der Server sie erzeugt
  - **„Intro überspringen“**, „Rückblick überspringen“ und beim Abspann „Nächste Folge“,
    wenn der Server Segmente kennt (z. B. über das Plugin *Intro Skipper*)
  - Menüs für Ton- und Untertitelspur, externe Untertitel vom Server
  - Fortschritt und „gesehen“ werden an den Server gemeldet
  - Vollbild, Lautstärke, eigene `mpv.conf` möglich (siehe unten)

| Detailseite | Player |
|---|---|
| ![Serie](docs/screenshots/serie.png) | ![Player](docs/screenshots/player.png) |

| Folgenliste im Player | Suche mit Seerr |
|---|---|
| ![Folgenliste](docs/screenshots/folgenliste.png) | ![Seerr in der Suche](docs/screenshots/seerr-suche.png) |

| Mini-Player | |
|---|---|
| ![Mini-Player](docs/screenshots/mini-player.png) | |

| Intro überspringen | Vorschau beim Spulen |
|---|---|
| ![Intro überspringen](docs/screenshots/intro-ueberspringen.png) | ![Spul-Vorschau](docs/screenshots/spul-vorschau.png) |

## Tastenkürzel im Player

| Taste | Aktion |
|---|---|
| Leertaste, `k`, `p`, Klick | Pause / Weiter |
| ← / → | 10 s zurück / 30 s vor (mit Umschalt: 60 s) |
| ↑ / ↓, `0` / `9`, Mausrad | Lauter / Leiser |
| `m` | Stumm |
| `f`, F11, Doppelklick | Vollbild |
| `a` bzw. `#` | Nächste Tonspur |
| `s` bzw. `j` | Nächste Untertitelspur |
| `n` | Nächste Folge |
| `e` | Folgenliste |
| `i` | Mini-Player (weiter stöbern) |
| `<` / `>`, `=` | Langsamer / Schneller, normal |
| Pos1 | Zum Anfang |
| `?`, F1 | Übersicht der Tastenkürzel |
| Enter | Intro, Rückblick bzw. Abspann überspringen, bei „Nächste Folge in …“ sofort starten |
| Esc | Menü schließen, Vollbild verlassen bzw. Player schließen |
| `q`, Rücktaste | Player schließen |

## Installation

Alle Pakete gibt es unter [Releases](../../releases). Was sich geändert hat, steht im
[CHANGELOG](CHANGELOG.md).

| System | Paket | Hinweis |
|---|---|---|
| Windows | `…-windows-x86_64.msi` | Installer, ohne Administratorrechte. Startmenü und Desktop-Verknüpfung |
| Windows | `…-windows-x86_64.zip` | Portabel: entpacken, `jellyrust.exe` starten |
| Linux | `…-linux-x86_64.AppImage` | Ausführbar machen (`chmod +x`), starten. Bringt libmpv mit |
| Linux | `…-linux-x86_64.flatpak` | `flatpak install --user jellyrust-…-linux-x86_64.flatpak` |
| Arch, CachyOS, Manjaro | `…-linux-x86_64.pkg.tar.zst` | `sudo pacman -U jellyrust-…-linux-x86_64.pkg.tar.zst`. Holt mpv und Co. selbst, legt den Startmenü-Eintrag an |
| Linux | `…-linux-x86_64.tar.gz` | Nur das Programm zum Entpacken (kein pacman-Paket), braucht libmpv vom System (siehe unten) |
| Android (Handy, Tablet) | `…-android-arm64.apk` | Native App mit mpv, spielt praktisch jedes Format direkt ab. Auf dem Handy öffnen und Installation erlauben; Details in [android/README.md](android/README.md). Ältere 32-Bit-Geräte: `…-android-armv7.apk`; wer unsicher ist, nimmt `…-android.apk` (passt überall, ist aber größer) |
| Fire TV Stick | `jellyrust-firetv.apk` | Die Android-App für die Fernbedienung. Installation mit der App „Downloader“, Schritt für Schritt in [android/README.md](android/README.md#fire-tv-stick). Nicht für Geräte mit Vega OS (z. B. Fire TV Stick 4K Select) |
| Android TV, Google TV | `jellyrust-firetv.apk` | Dieselbe Datei wie für Fire TV, auch für GigaTV-Boxen mit Google Play Store. Schritt für Schritt in [android/README.md](android/README.md#android-tv-und-google-tv-z-b-gigatv-box) |
| Samsung-Fernseher | `…-samsung-tv.wgt` | Tizen-App für die Fernbedienung. Installation im Entwicklermodus, Schritt für Schritt in [tizen/README.md](tizen/README.md) |

**Updates:** JellyRust sucht beim Start und danach alle sechs Stunden nach einer neuen
Version. Ist eine da, erscheint unten in der Seitenleiste „Update verfügbar“; unter
*Einstellungen → Updates* lädt „Jetzt aktualisieren“ das passende Paket, prüft es gegen
`SHA256SUMS.txt` und startet die neue Version. Das klappt mit allen Paketen oben außer
dem pacman-Paket: Dort meldet JellyRust die neue Version, installiert wird sie wie oben
mit `sudo pacman -U`. Die automatische Suche lässt sich dort abschalten.

YouTube-Trailer auf der Startseite brauchen yt-dlp. Es liegt allen Paketen bei (unter
Linux braucht es Python 3, das fast jede Distribution mitbringt). Beim pacman-Paket
kommt es aus den Paketquellen: `sudo pacman -S yt-dlp`.

Für das Tarball wird libmpv vom System benötigt, z. B.:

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

## Wenn etwas nicht klappt

- **Kein Knopf „Intro überspringen“:** JellyRust liest die Intro-Zeiten über die
  Mediensegmente des Servers. Im Jellyfin-Dashboard unter *Bibliotheken → Bibliothek
  bearbeiten* muss bei *Mediensegment-Anbieter* „Intro Skipper“ angehakt sein, und das
  Plugin muss die Folge schon analysiert haben (geplante Aufgabe „Detect and Analyze
  Media Segments“).
- **Kein Trailer auf der Startseite:** Trailer-Dateien auf dem Server (z. B.
  `Film (2020)-trailer.mkv` neben dem Film oder über das Plugin *Trailers*) gehen immer.
  YouTube-Trailer aus den Metadaten brauchen [yt-dlp](https://github.com/yt-dlp/yt-dlp)
  im PATH oder neben `jellyrust(.exe)`.
- **Seerr verbindet nicht automatisch:** Die automatische Anmeldung braucht Quick Connect
  auf dem Jellyfin-Server (Dashboard → *Allgemein* → *Quick Connect aktivieren*). Ist es
  aus, fragt JellyRust nach dem Jellyfin-Passwort. Poster in der Seerr-Suche kommen
  direkt von TMDB (image.tmdb.org).
- **Etwas ist langsam oder hakt:** Die Datei `jellyrust.log` (siehe unten) enthält
  Zeitmessungen zum Wiedergabestart; bitte bei einem Fehlerbericht mitschicken.

## Einstellungen und Daten

| | Linux | Windows |
|---|---|---|
| Einstellungen | `~/.config/jellyrust/` | `%APPDATA%\JellyRust\JellyRust\config\` |
| Eigene mpv-Konfiguration | `~/.config/jellyrust/mpv/mpv.conf` | `...\config\mpv\mpv.conf` |
| Bilder-Cache | `~/.cache/jellyrust/images/` | `%LOCALAPPDATA%\JellyRust\JellyRust\cache\images\` |
| Gemerkte Spuren je Serie | `~/.config/jellyrust/tracks.json` | `...\config\tracks.json` |
| Log-Datei | `~/.cache/jellyrust/jellyrust.log` | `...\cache\jellyrust.log` |
| Start-Cache (Startseite) | `~/.cache/jellyrust/start-<Benutzer>.json` | `...\cache\start-<Benutzer>.json` |

Das Zugriffstoken liegt in der Windows-Anmeldeinformationsverwaltung bzw. im Secret Service
(GNOME Keyring, KWallet). Gibt es keinen, wird es in einer nur für den Benutzer lesbaren
Datei im Einstellungsordner gespeichert. Für die Seerr-Sitzung gilt dasselbe (Datei
`seerr-session`).

## Aufbau

```
crates/jf-api     schlanker Jellyfin-API-Client (reqwest + serde), Jellyfin 12.x
crates/seerr      Seerr-Client: Anmeldung mit Jellyfin-Benutzer, Suche, Anfragen
crates/jr-player  libmpv-Anbindung: Steuerung, Ereignisse, OpenGL-Render-API
app/              die App: Slint-Oberfläche (app/ui) und Logik (app/src)
android/          Android-App: Kotlin, Jetpack Compose, libmpv (siehe android/README.md)
tizen/            Samsung-TV-App (TypeScript)
scripts/          CI-Hilfen: Jellyfin-Testserver, libmpv für Windows, Smoke-Test, Release-Notizen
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

1. ~~Grundgerüst: Anmeldung, Bibliotheken, Wiedergabe~~ (0.1.0)
2. ~~Startseite, Detailseiten, Suche, Quick Connect, neues Design~~ (0.2.0)
3. ~~Intro überspringen, Trickplay-Vorschaubilder in der Seekbar, Cache für schnelleren Start~~ (0.3.0, Verbesserungen in 0.4.0)
4. ~~Player-Ausbau und Seerr~~ (0.5.0), ~~Mini-Player, Trailer, Discord, gemeinsam schauen, Installer, automatische Updates~~ (0.6.0)
5. ~~Besetzung und Regie, Personenseiten, Personensuche~~ (0.7.0)
6. ~~Favoriten und eigene Listen, „Ähnliche Titel“, Filter in den Bibliotheken~~ (0.8.0)
7. Kapitelmarken in der Zeitleiste, Statistik „zuletzt gesehen“, mehrere Server

## Versionen veröffentlichen

1. Version in `Cargo.toml` (`[workspace.package]`) erhöhen.
2. Abschnitt für die neue Version oben in `CHANGELOG.md` ergänzen.
3. Auf `main` bringen. Die CI baut Windows (MSI, ZIP) und Linux (AppImage, Flatpak,
   pacman-Paket, Tarball) und legt das Release `vX.Y.Z` mit allen Paketen, `SHA256SUMS.txt` und den
   Notizen aus dem CHANGELOG an. Die App-Updates suchen genau diese Dateinamen.

## Lizenz

GPL-3.0-or-later, siehe [LICENSE](LICENSE). libmpv und FFmpeg stehen unter (L)GPL,
die Symbole sind [Material Icons](https://fonts.google.com/icons) (Apache 2.0).
