//! Gespeicherte Einstellungen: Server, Benutzer, Geräte-ID und Token.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

/// Ordner für Konfiguration und Zwischenspeicher.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Paths {
    pub fn new() -> anyhow::Result<Self> {
        let dirs = directories::ProjectDirs::from("org", "JellyRust", "JellyRust")
            .context("Benutzerordner nicht gefunden")?;
        let paths = Self {
            config_dir: dirs.config_dir().to_path_buf(),
            cache_dir: dirs.cache_dir().to_path_buf(),
        };
        std::fs::create_dir_all(&paths.config_dir)?;
        std::fs::create_dir_all(paths.image_cache_dir())?;
        Ok(paths)
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn image_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("images")
    }

    /// Ordner für eine eigene `mpv.conf`.
    pub fn mpv_dir(&self) -> PathBuf {
        self.config_dir.join("mpv")
    }

    fn token_file(&self) -> PathBuf {
        self.config_dir.join("token")
    }

    fn seerr_session_file(&self) -> PathBuf {
        self.config_dir.join("seerr-session")
    }

    pub fn log_file(&self) -> PathBuf {
        self.cache_dir.join("jellyrust.log")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server_url: Option<String>,
    pub server_name: Option<String>,
    pub user_id: Option<String>,
    pub user_name: Option<String>,
    pub device_id: String,
    pub volume: Option<f64>,
    /// Adresse der Seerr-Instanz, leer = nicht eingerichtet.
    pub seerr_url: Option<String>,
    /// Discord-Status anzeigen (Standard: ja).
    pub discord_presence: Option<bool>,
    /// Automatisch nach Updates suchen (Standard: ja).
    pub update_check: Option<bool>,
}

impl Config {
    pub fn load(paths: &Paths) -> Self {
        let mut config: Config = std::fs::read(paths.config_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if config.device_id.is_empty() {
            config.device_id = uuid::Uuid::new_v4().simple().to_string();
            let _ = config.save(paths);
        }
        config
    }

    pub fn save(&self, paths: &Paths) -> anyhow::Result<()> {
        let tmp = paths.config_file().with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, paths.config_file())?;
        Ok(())
    }
}

/// Speichert das Zugriffstoken im Schlüsselbund des Systems
/// (Windows-Anmeldeinformationsverwaltung bzw. Secret Service unter Linux).
/// Ist keiner verfügbar, landet es in einer nur für den Benutzer lesbaren Datei.
pub struct TokenStore {
    /// Ersatzdatei, falls kein Schlüsselbund verfügbar ist.
    file: PathBuf,
    prefix: &'static str,
}

const KEYRING_SERVICE: &str = "JellyRust";

impl TokenStore {
    /// Zugriffstoken für Jellyfin.
    pub fn new(paths: &Paths) -> Self {
        Self {
            file: paths.token_file(),
            prefix: "",
        }
    }

    /// Sitzungs-Cookie für Seerr.
    pub fn seerr(paths: &Paths) -> Self {
        Self {
            file: paths.seerr_session_file(),
            prefix: "seerr:",
        }
    }

    fn account(&self, server: &str, user_id: &str) -> String {
        format!("{}{user_id}@{server}", self.prefix)
    }

    pub fn save(&self, server: &str, user_id: &str, token: &str) {
        let stored = keyring::Entry::new(KEYRING_SERVICE, &self.account(server, user_id))
            .and_then(|e| e.set_password(token));
        match stored {
            Ok(()) => {
                let _ = std::fs::remove_file(&self.file);
            }
            Err(e) => {
                tracing::warn!(
                    "Schlüsselbund nicht verfügbar ({e}), Token wird in Datei gespeichert"
                );
                if let Err(e) = write_private(&self.file, token) {
                    tracing::error!("Token konnte nicht gespeichert werden: {e}");
                }
            }
        }
    }

    pub fn load(&self, server: &str, user_id: &str) -> Option<String> {
        keyring::Entry::new(KEYRING_SERVICE, &self.account(server, user_id))
            .and_then(|e| e.get_password())
            .ok()
            .or_else(|| {
                std::fs::read_to_string(&self.file)
                    .ok()
                    .map(|s| s.trim().to_owned())
            })
            .filter(|t| !t.is_empty())
    }

    pub fn delete(&self, server: &str, user_id: &str) {
        if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, &self.account(server, user_id)) {
            let _ = e.delete_credential();
        }
        let _ = std::fs::remove_file(&self.file);
    }
}

fn write_private(path: &Path, content: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(content.as_bytes())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, content)
    }
}
