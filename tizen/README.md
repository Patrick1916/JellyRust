# JellyRust für Samsung-Fernseher (Tizen)

JellyRust gibt es auch als App für Samsung-Smart-TVs (Tizen, etwa ab Baujahr
2020). Sie sieht aus wie die PC-Version und lässt sich komplett mit der
normalen Fernbedienung bedienen.

## Bedienung

| Taste | Wirkung |
| --- | --- |
| Pfeiltasten | bewegen die Auswahl. Wer aus einer Reihe nach oben geht und zurückkommt, landet wieder auf derselben Karte. |
| OK | öffnet, startet, bestätigt |
| Zurück | eine Ebene zurück; auf einer Hauptseite erst zur oberen Leiste, dann zur Startseite, dann „Beenden?“ |
| Play / Pause | spielt den gewählten Titel direkt ab, im Player Pause/Weiter |

**Im Player**

| Taste | Wirkung |
| --- | --- |
| OK | Pause / Weiter (oder „Intro überspringen“ bzw. „Nächste Folge“, wenn eingeblendet) |
| Links / Rechts | 10 Sekunden zurück/vor. Gedrückt halten spult immer schneller, mit Vorschaubild |
| Hoch / Runter | Leiste mit Zeitleiste, Ton, Untertitel, Autoplay einblenden |
| Zurück | Leiste ausblenden, „Nächste Folge“ abbrechen, sonst Player beenden |
| ◀◀ / ▶▶ | spulen |
| ■ Stop | Player beenden |
| Programm ▲ / ▼ (oder ⏭ / ⏮) | nächste / vorige Folge |

Beim Start sucht die App den Server selbst: Sie fragt die zuletzt benutzte
und die fest eingebauten Adressen (`src/servers.ts`) gleichzeitig an und
nimmt die erste, die antwortet. Antwortet keine, erscheint das Eingabefeld.

Die Anmeldung geht am bequemsten mit **Quick Connect**: Der Fernseher zeigt
einen sechsstelligen Code, den man am Handy oder PC in Jellyfin bestätigt
(Profilbild → Quick Connect). Tippen auf der Fernbedienung ist dann nicht
nötig.

„Nächste Folge automatisch abspielen“ wird im Jellyfin-Konto gespeichert und
gilt damit auch für JellyRust am PC.

## Auf den Fernseher bringen

Samsung erlaubt Apps außerhalb des App-Stores nur im Entwicklermodus. Das ist
einmalig etwas Arbeit, danach bleibt die App wie jede andere auf dem
Fernseher.

**Was du brauchst:** den PC und den Fernseher im selben Netzwerk, ein
kostenloses Samsung-Konto und die Datei `jellyrust-<Version>-samsung-tv.wgt`
von der [Releases-Seite](https://github.com/Patrick1916/JellyRust/releases).

### 1. Entwicklermodus am Fernseher einschalten

1. Am PC die eigene IP-Adresse nachsehen: unter Windows `ipconfig` in der
   Eingabeaufforderung, unter Linux `ip -4 addr` im Terminal (die Adresse
   sieht aus wie `192.168.178.20`).
2. Am Fernseher die Smart-Hub-Taste drücken und **Apps** öffnen.
3. Auf der Fernbedienung **1 2 3 4 5** eingeben. Hat die Fernbedienung keine
   Zifferntasten, die Taste **123** drücken und die Ziffern auf dem
   Bildschirm-Ziffernblock wählen.
4. Im Fenster „Developer Mode“ auf **On** stellen, die IP-Adresse des PCs
   eintragen und mit OK bestätigen.
5. Den Fernseher neu starten: am besten Netzstecker ziehen, 15 Sekunden
   warten, wieder einstecken.

### 2. App installieren (empfohlen: Samsung Jellyfin Installer)

Der kostenlose [Samsung Jellyfin Installer](https://github.com/Jellyfin2Samsung/Samsung-Jellyfin-Installer)
(Windows, Linux, macOS) übernimmt das Zertifikat und die Installation. Er
kann nicht nur Jellyfin, sondern auch eigene `.wgt`-Dateien installieren.

1. Den Installer von seiner Releases-Seite laden und starten
   (unter Linux z. B. die AppImage-Datei).
2. Den Fernseher in der Liste auswählen. Wird er nicht gefunden: Ist der
   Entwicklermodus an und stimmt die IP-Adresse des PCs am Fernseher?
3. Statt Jellyfin die eigene Datei (Custom WGT) wählen und die
   heruntergeladene `jellyrust-…-samsung-tv.wgt` angeben.
4. Beim ersten Mal öffnet sich der Browser zur Anmeldung beim Samsung-Konto.
   Das Programm erstellt damit das Zertifikat für deinen Fernseher und merkt
   es sich für spätere Installationen.
5. Nach der Installation steht **JellyRust** unter **Apps** (oft ganz
   hinten in der Liste).

**Update:** neue `.wgt` genauso installieren. Die App-ID bleibt immer gleich,
der Fernseher behält Anmeldung und Einstellungen also, solange er die App
wirklich *aktualisiert*. Gelöscht werden sie, wenn der Installer die alte App
vorher entfernt. Das passiert in zwei Fällen:

- In den Einstellungen des Installers ist **„Installierte Version zuerst
  deinstallieren“** eingeschaltet. Ausschalten und dafür **„Über installierte
  Version installieren“** einschalten.
- Der Installer fragt **„JellyRust ersetzen?“**: Die installierte App wurde
  mit einem anderen Zertifikat signiert (z. B. weil der Installer ein neues
  erstellt hat, auf einem anderen PC lief oder das alte abgelaufen ist).
  Immer dasselbe Zertifikat wiederverwenden, dann kommt die Frage nicht.

Falls es doch passiert: Die App sucht beim Start ihre eingebauten
Server-Adressen (`src/servers.ts`) und springt direkt zu Quick Connect, eine
Adresse muss man nicht mehr tippen.

### Weg für Fortgeschrittene: Tizen Studio

Wer Samsungs eigene Werkzeuge nutzen möchte: Tizen Studio mit „TV
Extensions“ und dem „Samsung Certificate Extension“ installieren, im
Certificate Manager ein **Samsung**-Zertifikat (nicht Tizen) anlegen, dann:

```sh
sdb connect <IP-des-Fernsehers>
tizen package -t wgt -s <Zertifikatsprofil> -- jellyrust-…-samsung-tv.wgt
tizen install -n jellyrust-…-samsung-tv.wgt -t <Gerätename aus "sdb devices">
```

## Entwickeln

Die App ist eine Tizen-Web-App (TypeScript, ohne Framework). Gespielt wird
mit Samsungs AVPlay, das MKV, HEVC, AC3/E-AC3 usw. selbst kann; was der
Fernseher nicht kann (z. B. DTS-Ton, Bild-Untertitel), wandelt der Server um.
Symbole und Farben kommen aus der Desktop-App (`app/ui`).

```sh
cd tizen
npm ci
npm run dev        # http://localhost:8080, Fenster auf 1920 x 1080
npm run typecheck
npm test           # Logik (Navigation, Untertitel, Trickplay, Geräteprofil)
npm run package    # JellyRust-<Version>.wgt (unsigniert)
npm run e2e        # Durchklick-Test nur mit Tasten gegen scripts/ci-jellyfin.sh
```

Im Browser übernimmt ein normales `<video>`-Element die Rolle von AVPlay;
Esc ist Zurück, die Leertaste Play/Pause.
