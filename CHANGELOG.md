# Changelog

Alle nennenswerten Änderungen an JellyRust stehen in dieser Datei.
Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
die Versionsnummern folgen [Semantic Versioning](https://semver.org/lang/de/).

Jede neue Version auf `main` wird automatisch gebaut und unter
[Releases](https://github.com/Patrick1916/JellyRust/releases) veröffentlicht.
Die Versionshinweise dort stammen aus dem passenden Abschnitt dieser Datei.

## [0.16.0] – 2026-12-30

### Geändert
- Fire TV und Android TV: Menüführung mit der Fernbedienung neu gestaltet.
  - Es gibt genau ein Zeichen für „hier stehst du“: weiß gefüllt (Knöpfe, Menüs)
    oder weiß umrandet und vergrößert (Bilder, Zeilen). Lila heißt nur noch „aktiv“.
  - Das Menü links klappt nur auf, solange du darin bist; der Inhalt wird dann
    dunkler. Links öffnet es, Rechts oder „Zurück“ schließt es. Mit Hoch und Runter
    gerät man nicht mehr versehentlich hinein.
  - Die Startseite zeigt oben groß den gewählten Titel und was OK damit tut. Der
    zufällige Titel mit „Abspielen“-Knopf entfällt am Fernseher.
  - Jede Seite öffnet mit dem Cursor auf dem wichtigsten Element, zum Beispiel
    „Abspielen“. Nach „Zurück“ steht er wieder dort, wo er war.
  - Auf der Startseite führt „Zurück“ erst an den Anfang; beendet wird die App erst
    mit einem zweiten Druck.
  - OK halten öffnet bei „Weiterschauen“, „Als Nächstes“ und Folgen die Details.
  - Die Zurück-Pfeile und der doppelte Sortierknopf entfallen am Fernseher.

## [0.15.2] – 2026-12-30

### Behoben
- „Nur ungesehene“ (Windows, Linux) und „Ungesehen“ (Samsung-TV): Was man gerade
  gesehen oder als gesehen markiert hat, verschwindet beim Zurückgehen aus der
  Sammlung bzw. Bibliothek. Vorher blieb es trotz Filter stehen.

## [0.15.1] – 2026-12-29

### Behoben
- Sammlungen: „Nur ungesehene“ (am Samsung-TV „Ungesehen“) gilt jetzt auch in der
  Sammlung, die man aus der gefilterten Übersicht öffnet. Vorher sprang der
  Filter beim Öffnen auf „aus“, unter Windows und Linux auch beim Zurückgehen.
- Windows und Linux: Die Folgenzahl einer Staffel stimmt („9 von 14 offen“ bei 9
  Folgen). Jellyfin 12.0 zählt Folgen, die in mehreren Versionen vorliegen
  (z. B. 1080p und 4K), mehrfach; JellyRust nimmt jetzt die richtige Zahl.
- Seerr: Beim Anfragen einer Serie sind alle Staffeln zu sehen. Sie brechen in
  mehrere Zeilen um, statt nach der siebten am Rand abgeschnitten zu werden.
  Dasselbe gilt für Tags.

## [0.15.0] – 2026-12-24

### Neu
- Android und Fire TV: Schalter „Bild im Bild“ in den Einstellungen (nur auf
  Geräten, die das können). Am Fernseher ist es zunächst aus, am Handy an.

### Geändert
- Suche (Android, Fire TV, Windows, Linux): Filme und Serien stehen oben,
  Personen darunter. Die Samsung-App hatte diese Reihenfolge schon.

### Behoben
- Fire TV und Android TV: Eingabefelder öffnen die Tastatur erst mit OK. Vorher
  ging sie schon auf, wenn man nur daran vorbei wollte. „Zurück“ schließt sie.
- Fire TV und Android TV: „Zurück“ schließt im Player zuverlässig das, was gerade
  offen ist: Menüs (Tonspur, Untertitel, Tempo, Info), die Karte „Nächste Folge“
  und dann die Bedienelemente. Vorher wurde die Taste oft ignoriert.
- Fire TV und Android TV: Bei „Nächste Folge“ wählen Links/Rechts und OK jetzt die
  Knöpfe der Karte. Das Steuerkreuz bleibt in offenen Menüs, und nach dem
  Schließen steht der Fokus wieder auf dem passenden Knopf.
- Einstellungen am Fernseher: Der Fokusrahmen schneidet keinen Text mehr ab, jede
  Zeile bekommt nur noch einmal den Fokus, und die Untertitelgröße hält das
  Steuerkreuz nicht mehr fest.

## [0.14.5] – 2026-12-19

### Behoben
- Android und Fire TV: Kein grüner Balken mehr am unteren Bildrand. Bei Videos
  mit 1080 Zeilen (und anderen Höhen, die der Hardware-Decoder intern aufrundet)
  zeigte die direkte Ausgabe die leeren Füllzeilen des Decoders mit an. Für
  solche Videos nimmt JellyRust jetzt den Kopier-Pfad der Hardware-Dekodierung,
  der den Bildzuschnitt beachtet. 4K bleibt auf dem schnellen direkten Pfad.

## [0.14.4] – 2026-12-19

### Behoben
- PC (Windows und Linux): Während ein Video läuft, gehen Bildschirm,
  Bildschirmschoner und Standby nicht mehr an. Bei Pause, Ende oder Fehler gibt
  JellyRust das wieder frei. Unter Linux über `org.freedesktop.ScreenSaver`
  (KDE, GNOME, XFCE u. a.), unter Windows über `SetThreadExecutionState`.

## [0.14.3] – 2026-12-19

### Geändert
- Fire TV / Android TV / Tablet: Die Bibliotheken stehen jetzt in der linken
  Seitenleiste, die Einstellungen ganz unten. Mit der Fernbedienung führt
  Links aus dem Inhalt zum gewählten Eintrag der Leiste, Rechts wieder zurück.

### Behoben
- Android/Fire TV: Die Rückfrage zum eigenen Zertifikat erschien nicht, wenn
  die Adresse ohne `https://` eingegeben wurde und der Server auf https
  umleitet. Die App folgt jetzt der Umleitung (oder probiert https:// auf
  demselben Namen) und zeigt das Zertifikat zum Bestätigen an.

## [0.14.2] – 2026-12-19

### Neu
- **Android/Fire TV: Eigene Zertifikate.** Nutzt der Server ein selbst
  ausgestelltes Zertifikat (z. B. `https://jellyfin.home.arpa`), zeigt die App
  beim Verbinden Name und Fingerabdruck und fragt, ob sie ihm vertrauen soll.
  Danach merkt sie es sich, ein Nutzerzertifikat in Android ist nicht mehr
  nötig (auf Fire TV geht das ohnehin kaum). Unter Einstellungen lassen sich
  gespeicherte Zertifikate wieder vergessen.

## [0.14.1] – 2026-12-19

### Neu
- **Samsung-TV: Server wird beim Start automatisch gefunden.** Die App fragt
  die zuletzt benutzte und die fest eingebauten Adressen
  (`https://jellyfin.home.arpa`, `http://192.168.178.120:8096`) gleichzeitig
  an und springt bei der ersten Antwort direkt zu Quick Connect. Nach einer
  Neuinstallation muss niemand mehr die Adresse mit der Fernbedienung tippen.

### Dokumentation
- TV-Anleitung erklärt, warum ein Update mit dem Samsung Jellyfin Installer
  Anmeldung und Einstellungen löschen kann und wie man das vermeidet.

## [0.14.0] – 2026-12-19

### Neu
- **Fire TV:** Eigene Datei `jellyrust-firetv.apk` im Release, mit fester
  Adresse für die App „Downloader“. Anleitung in `android/README.md`.
- Android: Updates installiert die App jetzt selbst (Herunterladen und
  Paketinstaller). Das klappt auch auf Fire TV und Android TV ohne Browser.
- Android: Die Zeitleiste im Player lässt sich mit dem Steuerkreuz bedienen.
  Links/Rechts verschiebt eine Vorschau mit Standbild, gesprungen wird nach
  kurzer Pause oder mit OK, Hoch/Runter verlässt die Leiste.

### Behoben
- Android: Auf Fernsehern stand der Fokus nach dem Einblenden der
  Player-Bedienelemente, von Menüs oder der Suche manchmal nirgends.

## [0.13.3] – 2026-12-19

### Behoben
- Android: Die App erfragt ab Android 17 den Zugriff aufs lokale Netzwerk. Ohne
  ihn war ein Server im Heimnetz weder per IP noch per Name erreichbar.
- Android: Fehlt bei der Serveradresse der Port, versucht die App zusätzlich den
  Jellyfin-Standardport 8096.
- Android: Verbindungsfehler nennen jetzt die Ursache (Zertifikat, Name nicht
  gefunden, Zeitüberschreitung).
- Release-Lauf: Fehlende Android-APKs werden an ein schon bestehendes Release
  angehängt.

## [0.13.2] – 2026-12-19

### Behoben
- **Windows: App-Symbol fehlte.** Startmenü- und Desktop-Verknüpfung zeigten
  nach der Installation per MSI ein leeres Symbol, weil der Installer das
  Symbol ohne Dateiendung ablegte. Die Verknüpfungen nehmen jetzt das in die
  exe eingebettete Symbol. Außerdem zeigen Taskleiste und Alt+Tab das
  JellyRust-Symbol statt des Windows-Standardsymbols.

## [0.13.0] – 2026-12-18

JellyRust gibt es jetzt auch für Android.

### Neu
- **Android-App** (Handy und Tablet, ab Android 8): eine echte, native App in
  Kotlin mit Jetpack Compose, kein eingebetteter Browser. Wiedergabe mit mpv
  wie am PC: Hardware-Dekodierung über MediaCodec, alles andere dekodiert
  FFmpeg in Software. Damit laufen HEVC/H.265, AV1, VP9, 10-Bit und HDR,
  DTS, Dolby TrueHD, E-AC-3, FLAC sowie ASS/SSA- und PGS-Untertitel direkt,
  ohne dass der Server umwandeln muss.
- Anmeldung mit Benutzername und Passwort oder per Quick Connect.
- Startseite mit Titelbild, „Weiterschauen“, „Als Nächstes“ und „Neu in …“;
  Bibliotheken als Posterraster mit Sortierung und „Nur ungesehene“;
  Detailseiten mit Staffeln, Folgenliste, Besetzung, ähnlichen Titeln,
  Genres und Dateiinfo; Suche nach Titeln und Personen; Favoriten.
- Player: Ton- und Untertitelspur wählen, Tempo, Doppeltippen zum Spulen,
  Vorschaubilder beim Spulen (Trickplay), „Intro überspringen“ und
  „Abspann überspringen“ (Mediensegmente), nächste Folge mit Countdown
  (Jellyfin-Kontoeinstellung „Nächste Folge automatisch“), Endzeit,
  Bild-in-Bild, Pause bei Anruf oder abgezogenem Kopfhörer. Der Stand wird
  laufend an Jellyfin gemeldet.
- Einstellungen: Hardware-Dekodierung, bevorzugte Ton- und
  Untertitelsprachen, Untertitelgröße, Intro automatisch überspringen.
- Meldet neue Versionen und lädt auf Wunsch die passende APK.
- Bedienbar mit Fernbedienung und Tastatur (Grundlage für Fire TV und
  Android TV).

## [0.12.0] – 2026-12-18

IMDb-Wertungen bis hinunter zur einzelnen Folge und mehr Auswahl beim
Anfragen über Seerr.

### Neu
- IMDb-Wertungen je Staffel und je Folge: Auf der Serienseite trägt jede
  Folge in der Liste ihr IMDb-Schild mit Wertung, jede Staffelkachel den
  Durchschnitt ihrer Folgen („Ø 8,4“; IMDb selbst führt keine Wertung je
  Staffel). Auch die Folgenseite zeigt die Wertung der Folge.
- IMDb-Wertungen kommen jetzt direkt von IMDb, ohne Schlüssel und auch
  ohne Seerr, für Filme, Serien und Folgen. Geladen wird einmal je Serie,
  danach bleibt alles einige Stunden im Speicher.
- Seerr: Beim Anfragen lässt sich jetzt auswählen, was angefragt wird.
  Bei Serien die einzelnen Staffeln (vorhandene und schon angefragte sind
  gekennzeichnet), „In 4K anfragen“ (wenn Seerr einen 4K-Server hat und du
  4K anfragen darfst) und mit der Seerr-Berechtigung „Erweiterte Anfragen“
  auch Server, Qualitätsprofil, Zielordner (mit freiem Platz),
  Sprachprofil und Tags. Vorgewählt sind die Voreinstellungen aus Seerr.

### Behoben
- Seerr-Anfrage: Kurze Beschreibungen standen mitten im Dialog statt oben.

## [0.11.2] – 2026-12-17

Korrekturen an der Fernseher-App nach dem ersten Test am echten Gerät.

### Neu
- Fernseher: Folgenauswahl unten im Player. In der eingeblendeten Leiste
  „Folgen“ wählen oder einfach Pfeil runter drücken: Alle Folgen der Serie
  erscheinen als Reihe, die laufende ist vorgewählt, OK spielt die gewählte.

### Behoben
- Fernseher: Bei vielen Bibliotheken verschwanden die Reiter oben hinter
  Uhrzeit und Profilbild, und die Auswahl lief ins Leere. Die Reiter
  scrollen jetzt mit der Auswahl mit.
- Fernseher: Nach dem Wechsel des Reiters stand die Auswahl auf „Start“
  statt im Inhalt bzw. auf dem gewählten Reiter.
- Fernseher: „Intro überspringen“ ließ sich oft nicht auswählen, vor allem
  solange die Leiste eingeblendet war. Der Knopf bekommt jetzt den Fokus,
  OK überspringt immer, sobald er zu sehen ist, und Pfeil hoch von der
  Zeitleiste erreicht ihn auch. Der Sprung selbst ist auf Samsung-Geräten
  robuster, und der Knopf taucht direkt danach nicht wieder auf.
- Fernseher: Im Filmraster fehlte bei manchen Postern der Abstand (z. B.
  zwischen „Taken 2“ und „Taken 3“). Das Raster hat jetzt feste, gleiche
  Abstände.

## [0.11.1] – 2026-12-17

Gleicher Stand wie 0.11.0, jetzt mit der Fernseher-App im Release. (Die
Fernseher-App und die PC-Neuerungen wurden beide als 0.11.0 fertig; das
Release 0.11.0 entstand, bevor die Fernseher-App dazukam.)

### Neu
- JellyRust für Samsung-Fernseher (Tizen, etwa ab Baujahr 2020) als
  `jellyrust-<Version>-samsung-tv.wgt`. Gleiche Optik wie am PC, ganz auf
  die Fernbedienung ausgelegt: Startseite mit großem Titelbild, Bibliotheken
  mit Sortierung und Filter, Favoriten nach Bibliothek, Detailseiten mit
  Staffeln und Folgen, Personen, Suche mit Bildschirmtastatur (nur Filme,
  Serien, Sammlungen und Personen, keine einzelnen Folgen).
- Anmeldung am Fernseher per Quick Connect (Code am Handy oder PC
  bestätigen) oder mit Benutzername und Passwort.
- Player am Fernseher: spielt MKV, HEVC, AC3 und Co. direkt ab, spult mit
  Links/Rechts (gedrückt halten wird schneller, mit Vorschaubild),
  Kapitelmarken, Ton- und Untertitelwahl, Intro überspringen, nächste Folge
  mit Countdown und Autoplay-Schalter (gilt fürs ganze Jellyfin-Konto, wie
  am PC). Medientasten und Programm hoch/runter (nächste/vorige Folge)
  gehen auch.
- Anleitung zum Installieren (Entwicklermodus, Samsung-Konto, Installer) in
  `tizen/README.md`.

## [0.11.0] – 2026-12-17

### Neu
- Ausschalt-Timer im Player (Mond-Symbol): fährt den Rechner nach 15, 30,
  60 oder 120 Minuten oder am Ende der Folge herunter. Vorher hält die
  Wiedergabe an und eine Rückfrage zählt eine Minute herunter
  („Abbrechen“ oder „Jetzt herunterfahren“). Ein laufender Timer steht in
  der Seitenleiste und lässt sich dort mit dem Kreuz abbrechen.
- Autoplay-Schalter im Player: Ist er aus, startet die nächste Folge nicht
  mehr von selbst. Gespeichert wird das in deinem Jellyfin-Konto und gilt
  damit auf jedem Gerät.
- Suche von überall mit Strg+F (zusätzlich Strg+K wie im Browser).
- Maustasten „Zurück“ und „Vor“ (Daumentasten) blättern wie im Browser.
- Favoriten nach Bibliothek: jede Bibliothek bekommt einen eigenen
  Abschnitt (Filme, Serien …).
- Staffelübersicht: Ein Klick auf eine Folge öffnet ihre Seite, ein Klick
  auf das Vorschaubild spielt sie direkt ab.
- Einstellungen → Vorschaubilder: zeigt, wie viel Platz die gespeicherten
  Bilder belegen, und „Bildspeicher löschen“ leert ihn (mit „vorab
  speichern“ werden sie danach neu geladen).
- „Über JellyRust“ verrät jetzt, womit programmiert wurde.

### Verbessert
- Startseite: Das Hintergrundbild beginnt ganz oben, statt oben
  abgeschnitten zu werden, reicht hinter die ersten Reihen und blendet
  dann weich aus.
- Suche nach einer Serie zeigt die Serie statt jeder einzelnen Folge.
- Zurück von einer Detailseite auf eine andere zeigt wieder die richtige
  Seite.
- KDE Plasma: pacman-Paket und Flatpak bringen das Symbol jetzt in allen
  Größen mit (16 bis 512 px), damit die Taskleiste es findet.

## [0.10.0] – 2026-12-17

### Neu
- Bewertungen: Die Detailseite zeigt IMDb, Rotten Tomatoes (Kritiker und
  Publikum), TMDB und TVDB mit ihren Farben. Ein Klick öffnet die Seite des
  Titels beim jeweiligen Anbieter. Mit Seerr kommen die aktuellen Werte von
  IMDb und Rotten Tomatoes dazu.
- Studios: Die Detailseite nennt die Studios, ein Klick zeigt alle Titel des
  Studios. In Filme und Serien gibt es einen Filter „Studio“.
- Besetzung und Team stehen getrennt in zwei Reihen.
- Besetzung je Staffel: Hat eine Staffel eine eigene Besetzung (z. B. bei
  Altered Carbon), zeigt die Serienseite beim Wechsel der Staffel genau
  diese.
- Folgenseite: Der Serienname ist anklickbar und öffnet die ganze Serie.
- Sammlungen und Ordner zeigen ihre Beschreibung, wenn eine hinterlegt ist.
- Favoriten lassen sich nach Bibliothek sortieren (jetzt Standard).
- Einstellungen → Wiedergabe: „Lautstärke angleichen“ gleicht laute und
  leise Stellen aus (z. B. leise Dialoge, laute Explosionen).
- Einstellungen → Vorschaubilder: „Alle Vorschaubilder vorab speichern“
  lädt alle Cover und Vorschaubilder der Bibliothek im Hintergrund auf die
  Platte, damit beim Blättern nichts mehr nachlädt. Standardmäßig aus.
- Arch, CachyOS und Manjaro: Neues pacman-Paket
  `jellyrust-…-linux-x86_64.pkg.tar.zst` unter Releases. Installieren mit
  `sudo pacman -U <Datei>`; es zieht mpv und die übrigen Bibliotheken selbst
  nach und legt Startmenü-Eintrag und Symbol an. (Das `.tar.gz` ist nur ein
  Archiv zum Entpacken und kein pacman-Paket.)

### Verbessert
- Startseite: Das große Titelbild oben ist größer und bleibt beim Wechsel
  zwischen den Seiten stehen, statt jedes Mal neu zu laden.
- Schnelles Durchschalten der Staffeln springt nicht mehr nach oben, und
  „Ähnliche Titel“ blitzt nicht mehr kurz oben auf.

## [0.9.0] – 2026-12-17

### Neu
- Kapitelmarken: Die Zeitleiste im Player zeigt die Kapitel des Films als
  kleine Lücken, die Vorschau über der Zeitleiste nennt den Kapitelnamen.
  Der neue Knopf „Kapitel“ (oder Taste C) öffnet die Kapitelliste, mit
  Vorschaubildern, wenn der Server welche erzeugt hat. Bild ↑ / Bild ↓
  springen zum vorigen bzw. nächsten Kapitel.
- Verlauf: Neue Seite „Verlauf“ in der Seitenleiste mit allem, was du
  zuletzt gesehen hast, nach Tagen sortiert (Heute, Gestern, Wochentag,
  Datum). Oben stehen Zahlen: gesehene Filme und Folgen, gesehene Zeit
  insgesamt und in den letzten 7 bzw. 30 Tagen, meistgesehene Serie.
- Mehrere Server: Ein Klick auf Benutzer und Server unten in der
  Seitenleiste öffnet die Serverliste. Dort wechselst du mit einem Klick
  zwischen deinen Servern oder fügst einen weiteren hinzu. Jeder Server
  behält seine Anmeldung und seine Seerr-Verbindung. Die Anmeldemaske zeigt
  die gespeicherten Server ebenfalls an.

### Verbessert
- Ohne Schlüsselbund (Token-Datei) merkt sich JellyRust die Anmeldung für
  jeden Server getrennt.

## [0.8.1] – 2026-12-16

Rückmeldungen zu 0.8.0.

### Neu
- Startseite: Das große Titelbild zeigt wechselnde Zufallstitel aus allen
  Bibliotheken (alle 12 Sekunden, mit Pfeilen und Punkten zum Blättern).
- Das Profilbild des Jellyfin-Benutzers erscheint unten in der Seitenleiste.
- Mittlere Maustaste: Klicken und die Maus bewegen scrollt die Seite
  automatisch, je weiter weg, desto schneller (wie im Browser). Ein weiterer
  Klick beendet es; gedrückt halten und ziehen geht auch.

### Verbessert
- Das Mausrad scrollt schneller.
- Die Menüs im Player (Tempo, Tonspur, Untertitel) öffnen sich direkt über
  ihrem Knopf statt am rechten Rand.
- „Weiterschauen“ und „Nächste Folgen“ zeigen das Vorschaubild der Serie
  bzw. des Films statt eines Standbilds aus der Folge.
- Seerr-Anfrage: Lange Beschreibungen lassen sich scrollen, die Knöpfe
  bleiben immer sichtbar. Die Suche verteilt wenige Ergebnisse nicht mehr
  über die ganze Höhe.
- Linux (Tarball, AppImage): Das Symbol wird in allen Größen abgelegt, und
  KDE Plasma wird beim ersten Start sofort über den neuen Starter
  informiert, damit das Fenster gleich sein Symbol bekommt.

## [0.8.0] – 2026-12-16

Favoriten, eigene Listen, ähnliche Titel und Filter.

### Neu
- „Favoriten“ in der Seitenleiste: alle Filme und Serien mit Herz auf einer
  Seite, sortier- und filterbar.
- Eigene Listen: Auf jeder Film-, Serien- und Folgenseite fügt „Zur Liste“
  den Titel einer oder mehreren Listen hinzu (Serien mit allen Folgen) oder
  nimmt ihn wieder heraus. Neue Listen legst du dort oder mit „+“ unter
  „Meine Listen“ in der Seitenleiste an. Eine Liste lässt sich umbenennen,
  löschen (mit Rückfrage) und mit „Alle abspielen“ der Reihe nach schauen.
  Es sind normale, private Jellyfin-Wiedergabelisten, also auch in der
  Weboberfläche und den anderen Apps sichtbar.
- „Ähnliche Titel“ auf Film- und Serienseiten.
- Filter in den Bibliotheken: Genre, Jahrzehnt und Mindestbewertung, dazu
  wie bisher „Nur ungesehene“. „Filter zurücksetzen“ zeigt wieder alles.

### Verbessert
- Bei einer Liste mit Filmen heißt die Karte am Ende „Als Nächstes“ statt
  „Nächste Folge“.

## [0.7.0] – 2026-12-16

Besetzung und Regie.

### Neu
- Film- und Serienseiten zeigen „Besetzung & Team“: Regie und Drehbuch zuerst,
  danach die Darsteller mit ihrer Rolle und Foto. Wer mehrere Aufgaben hat,
  steht nur einmal da („Regie, Drehbuch“).
- Personenseiten: Ein Klick auf eine Person zeigt Foto, Geburtstag und -ort,
  Biografie und alle Filme und Serien mit ihr aus deiner Bibliothek.
- Mit Seerr zeigt die Personenseite zusätzlich „Nicht in deiner Bibliothek“:
  die Filme und Serien der Person, die dir noch fehlen, gekennzeichnet und mit
  einem Klick anfragbar.
- Die Suche findet jetzt auch Personen und zeigt sie in einer eigenen Reihe
  über den Titeln.

## [0.6.0] – 2026-12-16

Meilenstein 4, Rest: Mini-Player, Trailer, Discord, gemeinsam schauen,
Installer und automatische Updates.

### Neu
- Installer und Pakete: Windows-Installer (MSI, ohne Administratorrechte, mit
  Startmenü- und Desktop-Verknüpfung) und portables ZIP; für Linux AppImage
  (bringt libmpv mit), Flatpak und wie bisher das Tarball. yt-dlp für
  YouTube-Trailer liegt allen Paketen bei.
- Automatische Updates: Die App sucht beim Start und alle sechs Stunden nach
  einer neuen Version und zeigt dann „Update verfügbar“ in der Seitenleiste.
  „Jetzt aktualisieren“ unter *Einstellungen → Updates* lädt das passende
  Paket, prüft die Prüfsumme und startet die neue Version. Abschaltbar.
- Gemeinsam schauen (Jellyfin SyncPlay): „Gemeinsam schauen“ in der
  Seitenleiste oder der Knopf in der Steuerleiste öffnet die Gruppen. Neue
  Gruppe anlegen (läuft gerade etwas, kommen die anderen direkt mit) oder
  einer offenen Gruppe beitreten. Start, Pause, Spulen und die nächste Folge
  gelten dann für alle, auch für Mitglieder in der Weboberfläche oder der
  Handy-App. Die Uhrzeit wird mit dem Server abgeglichen.
- Discord-Status: Läuft Discord auf dem Rechner, zeigt es „Schaut …“ mit
  Titel bzw. Serie und Folge samt Restzeit (bei Pause „pausiert“). Der
  Programmname taucht nicht auf. Abschaltbar unter *Einstellungen*.
- Trailer auf der Startseite: Ein paar Sekunden nach dem Öffnen läuft der
  Trailer des großen Titelbilds stumm im Hintergrund (Ton per Knopf rechts
  unten). Quellen: Trailer-Dateien auf dem Server (z. B. `*-trailer.mkv`
  oder das Plugin „Trailers“) und YouTube-Trailer aus den Metadaten, wenn
  yt-dlp installiert ist. Jeder Trailer läuft pro Sitzung einmal.
- Mini-Player: Knopf in der Steuerleiste (oder Taste `I`) verkleinert das
  Video in die untere rechte Ecke. Man kann weiter stöbern, das Video läuft
  weiter. Beim Zeigen: Pause, zurück ins große Fenster, schließen. Ein Klick
  aufs Video holt es wieder groß. Die nächste Folge startet im Mini-Player.

## [0.5.0] – 2026-12-16

Meilenstein 4, Teile 1 und 2: Player und Seerr.

### Neu
- Seerr-Anbindung: Unter *Einstellungen* die Adresse der eigenen
  Seerr-Instanz eintragen und „Verbinden“. Angemeldet wird mit dem
  Jellyfin-Benutzer, automatisch per Quick Connect (die App bestätigt den
  Code selbst) oder, falls Quick Connect auf dem Server aus ist, mit dem
  Jellyfin-Passwort. Die Sitzung bleibt gespeichert.
- Die Suche zeigt dann unter „Nicht in deiner Bibliothek“ auch Filme und
  Serien, die auf dem Server fehlen, gekennzeichnet mit „Fehlt“,
  „Angefragt“, „Wird geladen“ oder „Teilweise vorhanden“. Ein Klick öffnet
  den Titel mit Beschreibung und dem Knopf „Anfragen“ (bei Serien alle
  fehlenden Staffeln).
- Neue Seite *Einstellungen* (Seerr, Version, Pfad der Log-Datei).
- Folgenliste im Player: Knopf unten rechts (oder Taste `E`) öffnet alle
  Folgen der Staffel. Staffel wechseln, andere Folge direkt starten; die
  laufende Folge ist markiert.
- „Endet um 21:43“: Uhrzeit, zu der die Folge bzw. der Film endet
  (berücksichtigt auch die Geschwindigkeit).
- Wiedergabegeschwindigkeit 0,25× bis 2× über das Tempo-Menü in der
  Steuerleiste oder die Tasten `<` / `>` (`=` setzt zurück).
- Countdown zur nächsten Folge: Beim Abspann (bzw. 20 s vor dem Ende)
  erscheint eine Karte „Nächste Folge in …“ mit „Jetzt abspielen“ und
  „Abbrechen“. Läuft der Countdown ab, startet die nächste Folge.
- Ton- und Untertitelspur werden je Serie gemerkt und in den nächsten
  Folgen automatisch gewählt (auch „Untertitel aus“).
- Übersicht der Tastenkürzel mit `?` oder F1 bzw. dem Tastatur-Knopf.
- Neue Tasten: Pos1 springt zum Anfang, Enter startet bei der Karte die
  nächste Folge sofort.

### Schneller
- „Nächste Folge“ startet ohne Wartezeit: 15 Sekunden nach dem Start einer
  Folge fragt die App schon die Abspieldaten der nächsten Folge beim Server
  ab und liest den Anfang der Datei vorab. Das weckt auch schlafende
  Festplatten im NAS rechtzeitig auf.
- Das Log des vorherigen Starts bleibt als `jellyrust.old.log` erhalten.

### Behoben
- „Nächste Folge“ hat manchmal eine Folge übersprungen: Nach dem Wechsel
  kamen noch Positionsmeldungen der vorigen Folge an und ließen den
  Countdown der neuen Folge sofort ablaufen. Außerdem zählt ein Doppelklick
  nur noch einmal.
- Linux/Wayland (z. B. KDE Plasma): Das App-Symbol fehlte in Taskleiste
  und Fensterliste. Das Fenster meldet jetzt die App-ID
  `io.github.patrick1916.JellyRust`, und die App legt beim Start einen
  passenden Starter samt Symbol im Benutzerordner an
  (`~/.local/share/applications`). Damit erscheint JellyRust auch im
  Startmenü.

## [0.4.0] – 2026-12-16

### Neu
- Staffelübersicht auf der Serienseite: alle Staffeln als Kacheln mit
  Poster und Stand („2 Folgen“, „1 von 2 offen“, „Gesehen“), darunter die
  Folgen der gewählten Staffel.
- Unscharfe Farbvorschau (BlurHash vom Server) für alle Bilder, bis das
  echte Bild geladen ist, wie in der Jellyfin-Weboberfläche.
- Log-Datei `jellyrust.log` im Cache-Ordner, mit Zeitmessung für den
  Wiedergabestart. Hilft bei Problemberichten (vor allem unter Windows).

### Geändert
- Deutlich flüssigerer Player: Das Zeichnen des Videos wartet nicht mehr
  im Oberflächen-Thread auf die Anzeigezeit jedes Bildes. Vorher hat das
  bei jedem Videobild kurz die Bedienung angehalten.
- Externe Untertitel werden erst nach dem Start der Wiedergabe geladen und
  verzögern den Start nicht mehr.
- Bis zu 10 Bilder werden gleichzeitig geladen (vorher 6).
- Sammlungen: Die Seite zeigt nur noch die Sammlungen selbst; der Eintrag
  steht in der Seitenleiste nach Filmen und Serien.
- Staffeln ohne eigenes Bild zeigen das Poster der Serie.

## [0.3.0] – 2026-12-16

### Neu
- Knopf „Intro überspringen“ im Player, außerdem „Rückblick überspringen“,
  „Vorschau überspringen“ und „Werbung überspringen“. Beim Abspann einer
  Folge heißt er „Nächste Folge“. Die Zeiten kommen vom Server
  (Mediensegmente, z. B. vom Plugin *Intro Skipper*). Enter löst ihn aus.
- Vorschaubilder beim Spulen: Wer mit der Maus über die Seekbar fährt,
  sieht ein Standbild der Stelle (Trickplay-Bilder vom Server).
- Schneller Start: Seitenleiste und Startseite erscheinen sofort mit dem
  Stand vom letzten Mal und werden danach im Hintergrund aktualisiert.
  Ist der Server kurz nicht erreichbar, bleibt dieser Stand stehen.

### Geändert
- Die Reihen „Neu in …“ der Startseite werden gleichzeitig statt
  nacheinander geladen.
- Beim Abmelden wird der Start-Cache des Benutzers gelöscht.

## [0.2.0] – 2026-12-16

### Neu
- Komplett überarbeitete Oberfläche im Stil gängiger Mediaplayer:
  Seitenleiste mit Startseite, Suche und Bibliotheken, dunkles Design,
  echte Symbole statt Emojis.
- Startseite mit großem Titelbild sowie den Reihen „Weiterschauen“,
  „Nächste Folgen“ und „Neu in …“ je Bibliothek.
- Detailseiten für Filme, Serien und Folgen mit Hintergrundbild, Poster,
  Genres, Bewertung, Altersfreigabe, Beschreibung und Fortschritt.
- Serien: Staffelauswahl und Folgenliste mit Vorschaubildern; „Abspielen“
  startet die nächste ungesehene Folge.
- „Fortsetzen“ und „Von vorn“, als gesehen markieren, Favoriten.
- Suche über Filme, Serien und Folgen (Ergebnisse schon beim Tippen).
- Bibliothek: Sortierung (Name, zuletzt hinzugefügt, Erscheinungsjahr,
  Bewertung) und Filter „Nur ungesehene“; die Scrollposition bleibt beim
  Zurückkehren erhalten.
- Neuer Player: Seekbar mit Zeitvorschau, 10 s zurück / 30 s vor,
  Menüs für Tonspur und Untertitel, Lautstärkeregler, Taste für die
  nächste Folge.
- Anmeldung per Quick Connect (Code in der Jellyfin-Weboberfläche bestätigen).
- Releases werden automatisch auf GitHub veröffentlicht.

### Geändert
- Tastenkürzel im Player: ← / → springen 10 s zurück bzw. 30 s vor
  (mit Umschalt 60 s), `N` startet die nächste Folge.
- Bilder werden im Speicher zwischengespeichert, Seitenwechsel sind dadurch
  schneller.

### Behoben
- Video konnte schwarz bleiben, wenn vorher zugeschnittene Bereiche der
  Oberfläche gezeichnet wurden.

## [0.1.0] – 2026-12-16

### Neu
- Erste Version: Anmeldung am Jellyfin-Server (ab Version 12),
  Bibliotheken mit Postern, Wiedergabe über mpv mit Hardware-Dekodierung,
  Fortschritt wird an den Server gemeldet, Folgen laufen automatisch weiter.
- Builds für Windows und Linux.

[0.12.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.12.0
[0.11.2]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.11.2
[0.11.1]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.11.1
[0.11.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.11.0
[0.10.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.10.0
[0.9.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.9.0
[0.8.1]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.8.1
[0.8.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.8.0
[0.7.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.7.0
[0.6.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.6.0
[0.5.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.5.0
[0.4.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.4.0
[0.3.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.3.0
[0.2.0]: https://github.com/Patrick1916/JellyRust/releases/tag/v0.2.0
[0.1.0]: https://github.com/Patrick1916/JellyRust/commits/main
