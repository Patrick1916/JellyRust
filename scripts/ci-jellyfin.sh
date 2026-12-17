#!/usr/bin/env bash
# Startet einen Jellyfin-Testserver in Docker mit kleinen Testvideos,
# richtet ihn ein (Benutzer "jellyrust" / "test123") und legt eine Film- und
# eine Serienbibliothek an. Für CI und lokale Tests.
set -euo pipefail

PORT="${JELLYFIN_PORT:-8096}"
# GHCR statt Docker Hub: Docker Hub drosselt anonyme Abrufe von CI-Rechnern.
IMAGE="${JELLYFIN_IMAGE:-ghcr.io/jellyfin/jellyfin:latest}"
MEDIA="${JELLYFIN_MEDIA:-/tmp/jellyrust-media}"
URL="http://localhost:${PORT}"
H='Authorization: MediaBrowser Client="jellyrust-ci", Device="ci", DeviceId="jellyrust-ci-setup", Version="1"'

mkdir -p "$MEDIA/Filme/Testfilm (2024)" "$MEDIA/Serien/Testserie/Season 01"
if [ ! -f "$MEDIA/Filme/Testfilm (2024)/Testfilm (2024).mkv" ]; then
  ffmpeg -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=24 -f lavfi -i sine=frequency=440 \
    -t 20 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac "$MEDIA/Filme/Testfilm (2024)/Testfilm (2024).mkv"
  # Kapitelmarken für die Zeitleiste
  printf ';FFMETADATA1\n' > "$MEDIA/chapters.txt"
  start=0
  for c in "4000 Vorspann" "9000 Die Ankunft" "14000 Der Streit am Hafen" "20000 Abspann"; do
    end=${c%% *}
    printf '[CHAPTER]\nTIMEBASE=1/1000\nSTART=%s\nEND=%s\ntitle=%s\n' "$start" "$end" "${c#* }" >> "$MEDIA/chapters.txt"
    start=$end
  done
  ffmpeg -loglevel error -y -i "$MEDIA/Filme/Testfilm (2024)/Testfilm (2024).mkv" -i "$MEDIA/chapters.txt" \
    -map_metadata 1 -map_chapters 1 -c copy "$MEDIA/chapters.mkv"
  mv "$MEDIA/chapters.mkv" "$MEDIA/Filme/Testfilm (2024)/Testfilm (2024).mkv"
  rm "$MEDIA/chapters.txt"
  for e in 01 02; do
    ffmpeg -loglevel error -y -f lavfi -i smptebars=size=1280x720:rate=24 -f lavfi -i sine=frequency=660 \
      -t 10 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac "$MEDIA/Serien/Testserie/Season 01/Testserie S01E$e.mkv"
  done
fi

# Abruf mit Wiederholung; als letzte Möglichkeit Docker Hub.
pulled=false
for image in "$IMAGE" "$IMAGE" "$IMAGE" jellyfin/jellyfin:latest; do
  if docker pull -q "$image"; then IMAGE="$image"; pulled=true; break; fi
  echo "Abruf von $image fehlgeschlagen, neuer Versuch ..."
  sleep 10
done
$pulled || { echo "Jellyfin-Image nicht abrufbar"; exit 1; }

docker rm -f jellyrust-jellyfin >/dev/null 2>&1 || true
docker run -d --name jellyrust-jellyfin -p "${PORT}:8096" -v "$MEDIA:/media:ro" "$IMAGE" >/dev/null

echo "Warte auf Jellyfin unter $URL ..."
for _ in $(seq 1 90); do
  if curl -fsS "$URL/System/Info/Public" >/dev/null 2>&1; then break; fi
  sleep 2
done
# Jellyfin startet beim ersten Mal kurz neu; deshalb hier mit Wiederholungen.
curl -fsS --retry 15 --retry-all-errors --retry-delay 2 "$URL/System/Info/Public"; echo

post() { curl -fsS -X POST "$URL$1" -H "$H" -H 'Content-Type: application/json' -d "$2" >/dev/null; }

# Der Server meldet sich schon, bevor die Einrichtung bereit ist (503).
for _ in $(seq 1 60); do
  if curl -fsS "$URL/Startup/User" -H "$H" >/dev/null 2>&1; then break; fi
  sleep 2
done
post /Startup/Configuration '{"UICulture":"de","MetadataCountryCode":"DE","PreferredMetadataLanguage":"de"}'
post /Startup/User '{"Name":"jellyrust","Password":"test123"}'
post /Startup/RemoteAccess '{"EnableRemoteAccess":true}'
curl -fsS -X POST "$URL/Startup/Complete" -H "$H" >/dev/null

TOKEN=$(curl -fsS -X POST "$URL/Users/AuthenticateByName" -H "$H" -H 'Content-Type: application/json' \
  -d '{"Username":"jellyrust","Pw":"test123"}' | python3 -c 'import sys,json;print(json.load(sys.stdin)["AccessToken"])')
HT="$H, Token=\"$TOKEN\""
curl -fsS -X POST "$URL/Library/VirtualFolders?name=Filme&collectionType=movies&paths=%2Fmedia%2FFilme&refreshLibrary=false" \
  -H "$HT" -H 'Content-Type: application/json' -d '{"LibraryOptions":{}}' >/dev/null
curl -fsS -X POST "$URL/Library/VirtualFolders?name=Serien&collectionType=tvshows&paths=%2Fmedia%2FSerien&refreshLibrary=true" \
  -H "$HT" -H 'Content-Type: application/json' -d '{"LibraryOptions":{}}' >/dev/null

echo "Warte auf den Bibliotheksscan ..."
for _ in $(seq 1 60); do
  COUNT=$(curl -fsS "$URL/Items?recursive=true&includeItemTypes=Movie,Episode" -H "$HT" \
    | python3 -c 'import sys,json;print(json.load(sys.stdin)["TotalRecordCount"])')
  if [ "$COUNT" -ge 3 ]; then break; fi
  sleep 2
done
echo "Jellyfin bereit: $COUNT abspielbare Einträge"
