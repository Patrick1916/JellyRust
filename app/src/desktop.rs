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
    if let Err(e) = write_entry() {
        tracing::debug!("Desktop-Eintrag nicht angelegt: {e}");
    }
}

#[cfg(not(target_os = "linux"))]
pub fn install_desktop_entry() {}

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

    let icon_dir = data.join("icons/hicolor/512x512/apps");
    std::fs::create_dir_all(&icon_dir)?;
    let icon = icon_dir.join(format!("{APP_ID}.png"));
    const ICON: &[u8] = include_bytes!("../../assets/jellyrust-512.png");
    if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
        std::fs::write(&icon, ICON)?;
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
    }
    Ok(())
}
