# JellyRust für Android

Native Android-App (Kotlin, Jetpack Compose) mit mpv als Player. Kein
eingebetteter Browser: Oberfläche und Wiedergabe laufen direkt auf dem Gerät.

## Installieren

1. Unter [Releases](../../../releases) die APK laden:
   - `jellyrust-<Version>-android-arm64.apk` für fast alle Handys und Tablets
     der letzten Jahre,
   - `…-android-armv7.apk` für ältere 32-Bit-Geräte,
   - `…-android.apk`, wenn du unsicher bist (passt überall, ist größer).
2. Die Datei auf dem Handy öffnen. Android fragt beim ersten Mal, ob der
   Browser bzw. die Dateien-App Apps installieren darf: erlauben.
3. JellyRust starten, Serveradresse eingeben (z. B. `192.168.1.10:8096`
   oder `https://jellyfin.example.org`) und anmelden.

Updates: JellyRust meldet neue Versionen oben auf der Startseite.
„Installieren“ lädt die passende APK und startet die Installation; beim ersten
Mal fragt Android, ob JellyRust Apps installieren darf. Einstellungen und
Anmeldung bleiben erhalten.

## Formate

mpv dekodiert per Hardware (MediaCodec), was das Gerät kann, und alles andere
in Software mit FFmpeg. Deshalb spielt die App Dateien fast immer direkt ab,
ohne dass der Server umwandeln muss: H.264, HEVC/H.265, AV1, VP9, MPEG-2,
10-Bit/HDR, AAC, AC-3, E-AC-3, DTS, Dolby TrueHD, FLAC, Opus sowie
Untertitel in SRT, ASS/SSA (mit Formatierung), PGS und VobSub.

Ruckelt ein Video oder zeigt Bildfehler, hilft in den Einstellungen oft
„Hardware-Dekodierung“ aus- oder einzuschalten. „Info“ im Player zeigt, ob
gerade in Hardware oder Software dekodiert wird.

## Fire TV Stick

Für Fire TV gibt es die Datei `jellyrust-firetv.apk` (32-Bit-ARM, läuft auf
allen Fire-TV-Geräten mit Fire OS). Ihr Name enthält keine Versionsnummer,
deshalb lädt diese Adresse immer die neueste Version:

```
https://github.com/Patrick1916/JellyRust/releases/latest/download/jellyrust-firetv.apk
```

**Geht nicht auf Geräten mit Vega OS.** Darauf lassen sich keine Android-Apps
installieren. Betroffen sind der Fire TV Stick 4K Select (2025), der Fire TV
Stick HD der 2. Generation (2026) und der Fire TV Stick 4K der 3. Generation
(2026, weißer Karton, „4K“ am HDMI-Stecker). Fire TV Stick 4K Max, 4K Plus,
Lite, Cube und ältere Sticks haben Fire OS und funktionieren.

Einmalig einrichten:

1. **Entwickleroptionen freischalten:** Einstellungen → Mein Fire TV → Info.
   Dort siebenmal hintereinander OK auf den Gerätenamen drücken, bis
   „Sie sind jetzt Entwickler“ erscheint.
2. **Downloader installieren:** Auf der Startseite „Downloader“ suchen und die
   kostenlose App von AFTVnews installieren.
3. **Installation erlauben:** Einstellungen → Mein Fire TV → Entwickleroptionen
   → „Apps unbekannter Herkunft installieren“ → Downloader einschalten.

Installieren:

4. Downloader öffnen, die Adresse oben eintippen und „Go“ drücken.
5. Nach dem Herunterladen „Installieren“ wählen, danach „Öffnen“. Die
   APK-Datei kann Downloader anschließend löschen.
6. JellyRust steht jetzt unter „Apps“ (ganz hinten in der App-Liste; mit der
   Menütaste lässt es sich nach vorne verschieben).

**Eigenes Zertifikat** (z. B. `https://jellyfin.home.arpa`): Beim ersten
Verbinden zeigt JellyRust den Fingerabdruck des Zertifikats und fragt, ob es
ihm vertrauen soll. Nach „Vertrauen“ merkt sich die App das Zertifikat; ein
Nutzerzertifikat in den Android-Einstellungen ist nicht nötig.

Anmelden geht mit der Fernbedienung, bequemer ist aber **Quick Connect**: Am
Fernseher „Quick Connect“ wählen und den angezeigten Code am Handy oder PC in
Jellyfin unter Profil → Quick Connect eingeben.

**Updates** installiert die App selbst: Ist eine neue Version da, erscheint
oben ein Hinweis. „Installieren“ lädt sie herunter; beim ersten Mal fragt
Fire OS, ob JellyRust Apps installieren darf. Das einmal erlauben, danach nur
noch „Installieren“ bestätigen.

Alternativ geht die Installation vom PC aus per `adb` (Entwickleroptionen →
ADB-Debugging an, IP unter Mein Fire TV → Info → Netzwerk):

```sh
adb connect 192.168.1.50
adb install -r jellyrust-firetv.apk
```

## Android TV und Google TV (z. B. GigaTV-Box)

Auf Boxen und Fernsehern mit Android TV läuft dieselbe Datei wie auf dem Fire TV
Stick, `jellyrust-firetv.apk`. Nötig ist Android 8 oder neuer. Auf einer echten
GigaTV-Box ist JellyRust noch nicht getestet.

Bei Vodafone kommt es auf das Modell an:

| Box | System | JellyRust |
|---|---|---|
| GigaTV Home, GigaTV Home Sound | Android TV 11 oder 14 | sollte laufen |
| GigaTV Net Box | Android TV 8 oder 9 | sollte laufen, die Box ist aber schwach (2 Kerne, 2 GB RAM) |
| GigaTV Cable Box 2 („Giga Box 2“) | kein Android TV | geht nicht, eigene Apps sind nicht möglich |

Faustregel: Gibt es auf der Box den Google Play Store, ist es Android TV.

1. Im **Play Store** auf der Box „Downloader“ (von AFTVnews) installieren.
2. Downloader öffnen, diese Adresse eintippen und „Go“ drücken:

   ```
   https://github.com/Patrick1916/JellyRust/releases/latest/download/jellyrust-firetv.apk
   ```

3. „Installieren“ wählen. Beim ersten Mal meldet Android, dass Downloader keine
   Apps installieren darf: „Einstellungen“ wählen, Downloader einschalten,
   zurückgehen und noch einmal „Installieren“ drücken.
4. „Öffnen“ wählen. JellyRust steht anschließend bei den Apps auf der Startseite.

Meldet die Box, die App sei nicht kompatibel, passt die Datei nicht zum Prozessor.
Dann die große `jellyrust-<Version>-android.apk` aus den Releases nehmen.
Zertifikat, Quick Connect und Updates funktionieren wie beim Fire TV Stick
beschrieben.

## Fernbedienung (Android TV, Fire TV)

Die App erscheint im Startmenü von Android TV und Fire TV und lässt sich
komplett mit dem Steuerkreuz bedienen.

Weiß heißt immer „hier stehst du“, Lila heißt „ist aktiv“.

- **Links** am Rand öffnet das Menü, **Rechts** oder **Zurück** schließt es,
- **OK** öffnet oder spielt ab, **OK halten** zeigt bei „Weiterschauen“,
  „Als Nächstes“ und Folgen die Details,
- **Zurück** führt zur vorigen Seite und genau an die alte Stelle. Auf der
  Startseite beendet erst ein zweiter Druck die App.

Im Player:
- **Links** springt 10 Sekunden zurück, **Rechts** 30 vor (einstellbar),
- **OK** zeigt die Bedienelemente oder überspringt das Intro,
- **Hoch/Runter** zeigt die Bedienelemente; auf der Zeitleiste verschiebt
  Links/Rechts eine Vorschau mit Standbild, gesprungen wird nach kurzer
  Pause oder mit OK. Gedrückt halten spult schneller,
- **Play/Pause** und **Vor-/Zurückspulen** der Fernbedienung funktionieren
  direkt,
- **Zurück** schließt, was gerade offen ist (Menü, „Nächste Folge“,
  Bedienelemente); ist nichts mehr offen, endet die Wiedergabe.
- **Eingabefelder** öffnen die Tastatur erst mit OK.
- **Bild im Bild** ist am Fernseher aus und lässt sich in den Einstellungen
  einschalten, wenn das Gerät es unterstützt.

## Selbst bauen

Voraussetzungen: JDK 21, Android-SDK mit Plattform 37.2 und Build-Tools 37.

```sh
cd android
echo "sdk.dir=$ANDROID_HOME" > local.properties
./gradlew assembleDebug          # app/build/outputs/apk/debug/
./gradlew testDebugUnitTest      # Logik-Tests
```

Tests gegen einen echten Jellyfin-Server und Bildschirmfotos aller Seiten
(Robolectric, Ausgabe in `app/build/screenshots/`):

```sh
../scripts/ci-jellyfin.sh
JELLYFIN_TEST_URL=http://localhost:8096 ./gradlew testDebugUnitTest
JELLYFIN_TEST_URL=http://localhost:8096 JELLYRUST_SCREENSHOTS=1 \
  ./gradlew testDebugUnitTest --tests '*ScreenshotTest.phone'
```

Die Versionsnummer kommt aus der `Cargo.toml` im Hauptverzeichnis.

### Signatur

Release-APKs müssen immer mit demselben Schlüssel signiert sein, sonst lässt
Android kein Update zu. Die CI liest ihn aus zwei Repository-Secrets:

- `ANDROID_KEYSTORE_BASE64`: die Keystore-Datei, Base64-kodiert
- `ANDROID_KEYSTORE_PASSWORD`: ihr Passwort (Alias `jellyrust`)

Fehlen sie, baut und testet die CI trotzdem, veröffentlicht aber keine APK.
Lokal geht es über `android/keystore.properties` (`storeFile`, `storePassword`,
nicht im Repository).

## Aufbau

```
app/src/main/java/io/github/patrick1916/jellyrust/
  api/       Jellyfin-12-Client (OkHttp, kotlinx.serialization), Geräteprofil für mpv
  data/      Anmeldung, Einstellungen, Update-Prüfung
  ui/        Compose-Oberfläche: Seiten (screens/), Karten und Bausteine (components/)
  player/    PlayerActivity, mpv-Anbindung (libmpv), Ablauf und Bedienelemente
```

libmpv kommt fertig gebaut von
[libmpv-android](https://github.com/jarnedemeulemeester/libmpv-android)
(Maven Central, `dev.jdtech.mpv:libmpv`).
