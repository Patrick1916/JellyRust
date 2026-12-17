//! Automatische Updates über die GitHub-Releases des Projekts.
//!
//! Die App fragt beim Start (und danach alle paar Stunden) nach der neuesten
//! Version. Ist eine neuere da, erscheint ein Hinweis; ein Klick lädt das
//! passende Paket, prüft es gegen `SHA256SUMS.txt` und installiert es je nach
//! Installationsart:
//!
//! * Windows-Installer (MSI): `msiexec` im Hintergrund, danach Neustart.
//! * Windows-ZIP und Linux-Tarball: Dateien neben der App ersetzen.
//! * AppImage: neue AppImage-Datei an die Stelle der alten.
//! * Flatpak: `flatpak install --bundle` auf dem Host.
//! * Paket der Distribution: nur Hinweis, das Update kommt über die Paketverwaltung.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use slint::ComponentHandle;

use crate::state::{AppState, run_ui};
use crate::{AppWindow, SettingsState};

const REPO_API: &str = "https://api.github.com/repos/Patrick1916/JellyRust/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/Patrick1916/JellyRust/releases/latest";
/// Abstand der automatischen Prüfungen.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag_name.trim_start_matches('v')
    }
}

/// Wie die laufende App installiert ist.
#[derive(Debug, Clone, PartialEq)]
pub enum InstallKind {
    /// Windows-Installer, Ordner unter `%LOCALAPPDATA%\Programs\JellyRust`.
    Msi,
    /// Entpacktes ZIP (Windows) oder Tarball (Linux) in einem beschreibbaren Ordner.
    Portable(PathBuf),
    AppImage(PathBuf),
    Flatpak,
    /// Paket der Distribution o. Ä.: kein Selbst-Update.
    Managed,
}

#[derive(Default)]
pub struct UpdateState {
    pub latest: Option<Release>,
    pub busy: bool,
    pub timer: Option<slint::Timer>,
    /// Wird nach dem Beenden der Oberfläche gestartet (Installer, neue Version).
    pub after_exit: Option<std::process::Command>,
}

/// Vergleicht `a` und `b` als x.y.z (fehlende Teile = 0).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.trim_start_matches('v')
            .split(['.', '-', '+'])
            .take(3)
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    }
    let (mut a, mut b) = (parts(candidate), parts(current));
    a.resize(3, 0);
    b.resize(3, 0);
    a > b
}

pub fn detect_install() -> InstallKind {
    if std::env::var_os("FLATPAK_ID").is_some() {
        return InstallKind::Flatpak;
    }
    if let Some(app) = std::env::var_os("APPIMAGE") {
        return InstallKind::AppImage(PathBuf::from(app));
    }
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.canonicalize().ok())
        .and_then(|e| e.parent().map(Path::to_path_buf))
    else {
        return InstallKind::Managed;
    };
    if cfg!(windows)
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        let msi_dir = PathBuf::from(local).join("Programs").join("JellyRust");
        let same = msi_dir.canonicalize().map(|m| m == dir).unwrap_or(false);
        if same {
            return InstallKind::Msi;
        }
    }
    if cfg!(unix) && (dir.starts_with("/usr") || dir.starts_with("/nix") || dir.starts_with("/opt"))
    {
        return InstallKind::Managed;
    }
    if is_writable(&dir) {
        InstallKind::Portable(dir)
    } else {
        InstallKind::Managed
    }
}

fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".jellyrust-write-test");
    let ok = std::fs::write(&probe, b"x").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// Endung des Pakets, das zur Installationsart passt.
fn asset_suffix(kind: &InstallKind) -> Option<&'static str> {
    match kind {
        InstallKind::Msi => Some("-windows-x86_64.msi"),
        InstallKind::Portable(_) if cfg!(windows) => Some("-windows-x86_64.zip"),
        InstallKind::Portable(_) => Some("-linux-x86_64.tar.gz"),
        InstallKind::AppImage(_) => Some("-linux-x86_64.AppImage"),
        InstallKind::Flatpak => Some("-linux-x86_64.flatpak"),
        InstallKind::Managed => None,
    }
}

fn api_url() -> String {
    std::env::var("JELLYRUST_UPDATE_URL").unwrap_or_else(|_| REPO_API.to_string())
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("JellyRust/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_default()
}

async fn fetch_latest() -> anyhow::Result<Release> {
    let resp = http()
        .get(api_url())
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?;
    Ok(resp.json().await?)
}

// --- Oberfläche ------------------------------------------------------------

/// Beim Start: Aufräumen, Anzeige setzen, automatische Prüfung planen.
pub fn init(state: &Rc<AppState>, ui: &AppWindow) {
    cleanup_old_files();
    let s = ui.global::<SettingsState>();
    let auto = state.config.borrow().update_check.unwrap_or(true);
    s.set_update_auto(auto);
    s.set_update_status(
        match detect_install() {
            InstallKind::Managed => {
                "Diese Installation wird über die Paketverwaltung aktualisiert."
            }
            _ => "",
        }
        .into(),
    );
    schedule(state);
}

fn schedule(state: &Rc<AppState>) {
    let timer = slint::Timer::default();
    // Erste Prüfung kurz nach dem Start, dann regelmäßig.
    timer.start(
        slint::TimerMode::SingleShot,
        Duration::from_secs(8),
        move || {
            let s = crate::state::state();
            if let Some(ui) = s.ui.upgrade()
                && s.config.borrow().update_check.unwrap_or(true)
            {
                check(&s, &ui, false);
            }
            let again = slint::Timer::default();
            again.start(slint::TimerMode::Repeated, CHECK_EVERY, move || {
                let s = crate::state::state();
                if let Some(ui) = s.ui.upgrade()
                    && s.config.borrow().update_check.unwrap_or(true)
                {
                    check(&s, &ui, false);
                }
            });
            s.update.borrow_mut().timer = Some(again);
        },
    );
    state.update.borrow_mut().timer = Some(timer);
}

pub fn set_auto(state: &Rc<AppState>, ui: &AppWindow) {
    let on = ui.global::<SettingsState>().get_update_auto();
    state.config.borrow_mut().update_check = Some(on);
    state.save_config();
}

/// Fragt die neueste Version ab. `manual`: auch „aktuell“ melden.
pub fn check(state: &Rc<AppState>, ui: &AppWindow, manual: bool) {
    if state.update.borrow().busy {
        return;
    }
    let s = ui.global::<SettingsState>();
    if manual {
        s.set_update_status("Suche nach Updates …".into());
    }
    state.rt.spawn(async move {
        let result = fetch_latest().await;
        run_ui(move |st, ui| {
            let s = ui.global::<SettingsState>();
            match result {
                Ok(release) if is_newer(release.version(), CURRENT) => {
                    tracing::info!("Update verfügbar: {}", release.version());
                    s.set_update_version(release.version().into());
                    s.set_update_available(true);
                    s.set_update_can_install(asset_for(&release).is_some());
                    s.set_update_status(
                        if asset_for(&release).is_some() {
                            format!("Version {} ist da.", release.version())
                        } else {
                            managed_hint(release.version())
                        }
                        .into(),
                    );
                    st.update.borrow_mut().latest = Some(release);
                }
                Ok(_) => {
                    s.set_update_available(false);
                    if manual {
                        s.set_update_status(
                            format!("JellyRust ist aktuell (Version {CURRENT}).").into(),
                        );
                    }
                }
                Err(e) => {
                    tracing::warn!("Update-Prüfung fehlgeschlagen: {e}");
                    if manual {
                        s.set_update_status(format!("Update-Prüfung fehlgeschlagen: {e}").into());
                    }
                }
            }
        });
    });
}

/// Hinweis für Installationen über die Paketverwaltung.
fn managed_hint(version: &str) -> String {
    if installed_with_pacman() {
        format!(
            "Version {version} ist da. Lade das Paket (.pkg.tar.zst) von der Release-Seite und installiere es mit „sudo pacman -U“."
        )
    } else {
        format!(
            "Version {version} ist da. Bitte über die Paketverwaltung oder die Release-Seite aktualisieren."
        )
    }
}

/// Wurde JellyRust mit pacman installiert (Arch, CachyOS …)?
fn installed_with_pacman() -> bool {
    cfg!(target_os = "linux")
        && std::fs::read_dir("/var/lib/pacman/local")
            .map(|dir| {
                dir.flatten().any(|e| {
                    e.file_name()
                        .to_str()
                        .and_then(|n| n.strip_prefix("jellyrust-"))
                        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                })
            })
            .unwrap_or(false)
}

fn asset_for(release: &Release) -> Option<Asset> {
    let suffix = asset_suffix(&detect_install())?;
    release
        .assets
        .iter()
        .find(|a| a.name.ends_with(suffix))
        .cloned()
}

pub fn open_release_page(state: &Rc<AppState>) {
    let url = state
        .update
        .borrow()
        .latest
        .as_ref()
        .map(|r| r.html_url.clone())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| RELEASES_PAGE.to_string());
    let _ = open_url(&url);
}

pub fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
    }
}

/// Lädt das Update, prüft es und installiert es.
pub fn install(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(release) = state.update.borrow().latest.clone() else {
        return;
    };
    let kind = detect_install();
    let Some(asset) = asset_for(&release) else {
        open_release_page(state);
        return;
    };
    if std::mem::replace(&mut state.update.borrow_mut().busy, true) {
        return;
    }
    let s = ui.global::<SettingsState>();
    s.set_update_busy(true);
    s.set_update_progress(0.0);
    s.set_update_status(format!("Lade Version {} …", release.version()).into());
    let dir = state.paths.cache_dir.join("updates");
    state.rt.spawn(async move {
        let result = download_and_verify(&release, &asset, &dir).await;
        run_ui(move |st, ui| {
            let s = ui.global::<SettingsState>();
            let file = match result {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("Update fehlgeschlagen: {e:#}");
                    st.update.borrow_mut().busy = false;
                    s.set_update_busy(false);
                    s.set_update_status(format!("Update fehlgeschlagen: {e}").into());
                    return;
                }
            };
            s.set_update_status("Installiere …".into());
            match apply(&kind, &file) {
                Ok(cmd) => {
                    tracing::info!("Update vorbereitet, starte neu");
                    st.update.borrow_mut().after_exit = Some(cmd);
                    let _ = slint::quit_event_loop();
                }
                Err(e) => {
                    tracing::warn!("Update nicht installiert: {e:#}");
                    st.update.borrow_mut().busy = false;
                    s.set_update_busy(false);
                    s.set_update_status(format!("Update nicht installiert: {e}").into());
                }
            }
        });
    });
}

async fn download_and_verify(
    release: &Release,
    asset: &Asset,
    dir: &Path,
) -> anyhow::Result<PathBuf> {
    use anyhow::Context as _;
    std::fs::create_dir_all(dir)?;
    // Alte Downloads weg.
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let client = http();
    let expected = match release.assets.iter().find(|a| a.name == "SHA256SUMS.txt") {
        Some(sums) => {
            let text = client
                .get(&sums.browser_download_url)
                .timeout(Duration::from_secs(30))
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            parse_sums(&text, &asset.name)
        }
        None => None,
    }
    .context("Prüfsumme fehlt im Release")?;

    let target = dir.join(&asset.name);
    let mut resp = client
        .get(&asset.browser_download_url)
        .send()
        .await?
        .error_for_status()?;
    let total = resp.content_length().unwrap_or(asset.size).max(1);
    let mut file = std::fs::File::create(&target)?;
    let mut hasher = Sha256::new();
    let mut done: u64 = 0;
    let mut last_report = 0.0f32;
    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        done += chunk.len() as u64;
        let p = (done as f32 / total as f32).min(1.0);
        if p - last_report >= 0.01 {
            last_report = p;
            run_ui(move |_, ui| ui.global::<SettingsState>().set_update_progress(p));
        }
    }
    file.flush()?;
    drop(file);
    let actual = hex(&hasher.finalize());
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = std::fs::remove_file(&target);
        anyhow::bail!("Prüfsumme stimmt nicht, Download verworfen");
    }
    Ok(target)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Sucht die Zeile für `name` in einer `sha256sum`-Ausgabe.
fn parse_sums(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64).then(|| hash.to_string())
    })
}

// --- Installation ------------------------------------------------------------

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Bereitet die Installation vor und liefert den Befehl, der nach dem
/// Beenden läuft (Installer bzw. neue Version).
fn apply(kind: &InstallKind, file: &Path) -> anyhow::Result<std::process::Command> {
    match kind {
        InstallKind::Msi => apply_msi(file),
        InstallKind::Portable(dir) => {
            replace_from_archive(file, dir)?;
            Ok(relaunch(&dir.join(exe_name())))
        }
        InstallKind::AppImage(path) => {
            apply_appimage(file, path)?;
            Ok(relaunch(path))
        }
        InstallKind::Flatpak => apply_flatpak(file),
        InstallKind::Managed => {
            anyhow::bail!("Diese Installation aktualisiert die Paketverwaltung")
        }
    }
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "jellyrust.exe"
    } else {
        "jellyrust"
    }
}

fn relaunch(exe: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.env_remove("APPIMAGE");
    cmd
}

#[cfg(windows)]
fn apply_msi(file: &Path) -> anyhow::Result<std::process::Command> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe()?;
    // Kurz warten, bis die App beendet ist, dann installieren und neu starten.
    let script = format!(
        "timeout /t 2 /nobreak >nul & msiexec /i \"{}\" /passive /norestart & start \"\" \"{}\"",
        file.display(),
        exe.display()
    );
    let mut cmd = std::process::Command::new("cmd");
    cmd.raw_arg(format!("/C \"{script}\""))
        .creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

#[cfg(not(windows))]
fn apply_msi(_file: &Path) -> anyhow::Result<std::process::Command> {
    anyhow::bail!("MSI gibt es nur unter Windows")
}

/// Entpackt das Archiv und ersetzt die Dateien im App-Ordner. Laufende
/// Dateien werden vorher umbenannt (`*.old`), das geht auch unter Windows.
fn replace_from_archive(archive: &Path, dir: &Path) -> anyhow::Result<()> {
    let staging = archive.with_extension("staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    extract(archive, &staging)?;
    // Archive enthalten einen Ordner „jellyrust-…“ oder direkt die Dateien.
    let root = single_subdir(&staging).unwrap_or(staging.clone());
    if !root.join(exe_name()).is_file() {
        anyhow::bail!("Archiv enthält kein {}", exe_name());
    }
    for entry in std::fs::read_dir(&root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let target = dir.join(entry.file_name());
        if target.exists() {
            let old = old_name(&target);
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&target, &old)?;
        }
        std::fs::copy(entry.path(), &target)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(entry.path())?.permissions().mode();
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode))?;
        }
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

fn old_name(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    path.with_file_name(name)
}

fn single_subdir(dir: &Path) -> Option<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().collect();
    match entries.as_slice() {
        [one] if one.path().is_dir() => Some(one.path()),
        _ => None,
    }
}

#[cfg(windows)]
fn extract(archive: &Path, to: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    zip.extract(to)?;
    Ok(())
}

#[cfg(not(windows))]
fn extract(archive: &Path, to: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(archive)?;
    let gz = flate2::read::GzDecoder::new(file);
    tar::Archive::new(gz).unpack(to)?;
    Ok(())
}

fn apply_appimage(file: &Path, target: &Path) -> anyhow::Result<()> {
    let next = target.with_extension("AppImage.new");
    std::fs::copy(file, &next)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755))?;
    }
    // Umbenennen ersetzt die Datei, die laufende Version bleibt unberührt.
    std::fs::rename(&next, target)?;
    Ok(())
}

fn apply_flatpak(file: &Path) -> anyhow::Result<std::process::Command> {
    let id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| crate::desktop::APP_ID.to_string());
    let script = format!(
        "sleep 2; flatpak install --user -y --noninteractive --reinstall --bundle '{}' && flatpak run {id}",
        file.display()
    );
    let mut cmd = std::process::Command::new("flatpak-spawn");
    cmd.args(["--host", "sh", "-c", &script]);
    Ok(cmd)
}

/// Entfernt `*.old`-Dateien eines früheren Updates.
fn cleanup_old_files() {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    else {
        return;
    };
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "old") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Nach dem Beenden der Oberfläche: Installer bzw. neue Version starten.
pub fn run_after_exit(state: &AppState) {
    if let Some(mut cmd) = state.update.borrow_mut().after_exit.take() {
        tracing::info!("Starte {:?}", cmd.get_program());
        if let Err(e) = cmd.spawn() {
            tracing::error!("Neustart nach Update fehlgeschlagen: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("0.6.0", "0.5.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.5.1", "0.5.0"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        assert!(is_newer("0.10.0", "0.9.0"));
    }

    #[test]
    fn sums() {
        let text = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  jellyrust-0.6.0-windows-x86_64.msi\n\
                    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *jellyrust-0.6.0-linux-x86_64.AppImage\n";
        assert_eq!(
            parse_sums(text, "jellyrust-0.6.0-linux-x86_64.AppImage").unwrap(),
            "b".repeat(64)
        );
        assert!(parse_sums(text, "fehlt.zip").is_none());
    }
}
