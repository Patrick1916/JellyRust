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

Updates: JellyRust meldet neue Versionen oben auf der Startseite. „Laden“
holt die passende APK; installieren wie oben. Einstellungen und Anmeldung
bleiben erhalten.

## Formate

mpv dekodiert per Hardware (MediaCodec), was das Gerät kann, und alles andere
in Software mit FFmpeg. Deshalb spielt die App Dateien fast immer direkt ab,
ohne dass der Server umwandeln muss: H.264, HEVC/H.265, AV1, VP9, MPEG-2,
10-Bit/HDR, AAC, AC-3, E-AC-3, DTS, Dolby TrueHD, FLAC, Opus sowie
Untertitel in SRT, ASS/SSA (mit Formatierung), PGS und VobSub.

Ruckelt ein Video oder zeigt Bildfehler, hilft in den Einstellungen oft
„Hardware-Dekodierung“ aus- oder einzuschalten. „Info“ im Player zeigt, ob
gerade in Hardware oder Software dekodiert wird.

## Fernbedienung (Android TV, Fire TV)

Die App erscheint auch im Startmenü von Android TV und lässt sich mit dem
Steuerkreuz bedienen: Im Player spult Links/Rechts, OK zeigt die
Bedienelemente oder überspringt das Intro, Zurück blendet sie aus.
Eine eigens angepasste Fire-TV-Version folgt.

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
