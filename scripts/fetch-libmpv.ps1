# Lädt einen libmpv-Build für Windows (shinchiro/mpv-winbuild-cmake), entpackt
# ihn nach third_party/mpv und erzeugt die Importbibliothek mpv.lib für MSVC.
#
# Voraussetzungen: GitHub CLI (gh), 7-Zip und eine MSVC-Entwicklerumgebung
# (dumpbin.exe und lib.exe im PATH, z. B. "Developer PowerShell for VS").
param(
    [string]$Dest = "third_party/mpv",
    [string]$Tag = ""
)
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force $Dest | Out-Null
$Dest = (Resolve-Path $Dest).Path

$endpoint = if ($Tag) { "repos/shinchiro/mpv-winbuild-cmake/releases/tags/$Tag" } else { "repos/shinchiro/mpv-winbuild-cmake/releases/latest" }
$release = gh api $endpoint | ConvertFrom-Json
$asset = $release.assets | Where-Object { $_.name -match '^mpv-dev-x86_64-\d{8}-git-[0-9a-f]+\.7z$' } | Select-Object -First 1
if (-not $asset) { throw "Kein mpv-dev-x86_64-Paket in Release $($release.tag_name) gefunden" }
Write-Host "libmpv: $($asset.name) aus Release $($release.tag_name)"

$archive = Join-Path $env:TEMP $asset.name
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $archive
7z x $archive "-o$Dest" -y | Out-Null

$dll = Get-ChildItem $Dest -Recurse -Filter "libmpv-2.dll" | Select-Object -First 1
if (-not $dll) { throw "libmpv-2.dll nicht im Archiv gefunden" }
if ($dll.DirectoryName -ne $Dest) { Copy-Item $dll.FullName $Dest -Force }

# Importbibliothek aus den Exporten der DLL erzeugen
$exports = dumpbin /exports (Join-Path $Dest "libmpv-2.dll")
$names = $exports | ForEach-Object {
    if ($_ -match '^\s+\d+\s+[0-9A-Fa-f]+\s+[0-9A-Fa-f]{8}\s+(\S+)') { $Matches[1] }
}
if (-not $names) { throw "Keine Exporte in libmpv-2.dll gefunden" }
$def = Join-Path $Dest "mpv.def"
@("LIBRARY libmpv-2", "EXPORTS") + $names | Set-Content -Encoding ascii $def
$importLib = Join-Path $Dest "mpv.lib"
$libOut = lib /nologo "/def:$def" "/out:$importLib" /MACHINE:X64
if ($LASTEXITCODE -ne 0) { $libOut | Write-Host; throw "lib.exe ist fehlgeschlagen ($LASTEXITCODE)" }
if (-not (Test-Path $importLib)) { throw "mpv.lib wurde nicht erzeugt" }

Write-Host "mpv.lib erzeugt in $Dest ($($names.Count) Exporte)"
if ($env:GITHUB_ENV) {
    # In GitHub Actions: Linker-Pfad setzen und die DLL für Tests auffindbar machen
    "MPV_LIB_DIR=$Dest" | Out-File -Append -Encoding utf8 -FilePath $env:GITHUB_ENV
    $Dest | Out-File -Append -Encoding utf8 -FilePath $env:GITHUB_PATH
}
exit 0
