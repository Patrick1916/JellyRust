//! Einbindung in den Linux-Desktop: App-ID, Starter und Symbol.
//!
//! Unter Wayland zeigt der Desktop (z. B. KDE Plasma) Fenstersymbole nur
//! über die App-ID des Fensters und eine passende `.desktop`-Datei mit
//! `Icon=`. Ein Symbol im Fenster selbst wird dort ignoriert. Wer JellyRust
//! aus dem ZIP/Tarball startet, hat keinen Installer, der das einrichtet;
//! deshalb legt die App beides beim Start im Benutzerordner an
//! (`~/.local/share/applications` und `~/.local/share/icons`).

/// App-ID (Wayland) bzw. Fensterklasse (X11), passend zur `.desktop`-Datei.
pub const APP_ID: &str = "io.github.patrick1916.JellyRust";

#[cfg(target_os = "linux")]
pub fn install_desktop_entry() {
    // In Flatpak übernimmt das die Paketierung.
    if std::env::var_os("FLATPAK_ID").is_some() {
        return;
    }
    // Aus einem Paket (pacman usw.) installiert: Starter und Symbol bringt
    // das Paket mit. Einen früher vom Tarball angelegten Starter entfernen,
    // sonst überdeckt er den des Pakets (mit altem Pfad).
    if matches!(
        crate::update::detect_install(),
        crate::update::InstallKind::Managed
    ) {
        remove_user_entry();
        return;
    }
    if let Err(e) = write_entry() {
        tracing::debug!("Desktop-Eintrag nicht angelegt: {e}");
    }
}

#[cfg(not(target_os = "linux"))]
pub fn install_desktop_entry() {}

#[cfg(target_os = "linux")]
fn remove_user_entry() {
    use std::path::PathBuf;
    let Some(data) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    else {
        return;
    };
    let entry = data.join(format!("applications/{APP_ID}.desktop"));
    if entry.exists() && std::fs::remove_file(&entry).is_ok() {
        tracing::info!("Alten Desktop-Eintrag entfernt: {}", entry.display());
        if let Some(apps) = entry.parent() {
            refresh_desktop_caches(apps);
        }
    }
}

#[cfg(target_os = "linux")]
fn write_entry() -> std::io::Result<()> {
    use std::path::PathBuf;

    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| std::io::Error::other("kein HOME"))?;

    // Ein AppImage läuft aus einem wechselnden Einhängepunkt: dann die
    // AppImage-Datei selbst starten.
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map_or_else(std::env::current_exe, Ok)?;

    // Symbol in mehreren Größen: manche Desktops (KDE) suchen nur in den
    // Größen, die sie gerade brauchen, und skalieren 512 px nicht herunter.
    const ICON: &[u8] = include_bytes!("../../assets/jellyrust-512.png");
    let mut changed = false;
    for size in [512u32, 256, 128, 64, 48, 32, 24, 16] {
        let icon_dir = data.join(format!("icons/hicolor/{size}x{size}/apps"));
        let icon = icon_dir.join(format!("{APP_ID}.png"));
        if icon.exists() && size != 512 {
            continue;
        }
        let bytes = if size == 512 {
            ICON.to_vec()
        } else {
            match resize_icon(ICON, size) {
                Some(b) => b,
                None => continue,
            }
        };
        if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
            std::fs::create_dir_all(&icon_dir)?;
            std::fs::write(&icon, &bytes)?;
            changed = true;
        }
    }

    let apps = data.join("applications");
    std::fs::create_dir_all(&apps)?;
    let entry = apps.join(format!("{APP_ID}.desktop"));
    let template = include_str!("../../packaging/linux/io.github.patrick1916.JellyRust.desktop");
    let exec = exe.to_string_lossy().replace('"', "\\\"");
    let content = template.replace("Exec=jellyrust", &format!("Exec=\"{exec}\""));
    if std::fs::read_to_string(&entry).ok().as_deref() != Some(content.as_str()) {
        std::fs::write(&entry, content)?;
        tracing::info!("Desktop-Eintrag angelegt: {}", entry.display());
        changed = true;
    }
    if changed {
        refresh_desktop_caches(&apps);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn resize_icon(png: &[u8], size: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory(png).ok()?;
    let small = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    let mut out = std::io::Cursor::new(Vec::new());
    small.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Sagt dem Desktop Bescheid, dass es einen neuen Starter gibt. KDE Plasma
/// liest neue `.desktop`-Dateien sonst erst später ein; das Fenster, das
/// gleich aufgeht, bekäme dann kein Symbol. Läuft nur, wenn sich etwas
/// geändert hat (erster Start, neuer Ort des Programms).
#[cfg(target_os = "linux")]
fn refresh_desktop_caches(apps: &std::path::Path) {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let run = |program: &str, args: &[&std::ffi::OsStr]| {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        // Nicht ewig warten: höchstens ein paar Sekunden.
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
    };
    run("update-desktop-database", &[apps.as_os_str()]);
    // KDE Plasma 6 bzw. 5
    if Command::new("kbuildsycoca6")
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
    {
        run("kbuildsycoca6", &[]);
    } else {
        run("kbuildsycoca5", &[]);
    }
}
