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

/// Ein gespeicherter Server samt Benutzer (das Token liegt im Schlüsselbund).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedServer {
    pub url: String,
    pub name: String,
    pub user_id: String,
    pub user_name: String,
    /// Seerr gehört zum jeweiligen Jellyfin-Server.
    pub seerr_url: Option<String>,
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
    /// Lautstärke angleichen (Standard: aus).
    pub normalize_audio: Option<bool>,
    /// Alle Vorschaubilder der Bibliotheken vorab auf die Platte laden
    /// (Standard: aus).
    pub cache_all_images: Option<bool>,
    /// Alle Server, bei denen man angemeldet ist (einschließlich des aktiven).
    pub servers: Vec<SavedServer>,
}

impl Config {
    pub fn load(paths: &Paths) -> Self {
        let mut config: Config = std::fs::read(paths.config_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut changed = false;
        if config.device_id.is_empty() {
            config.device_id = uuid::Uuid::new_v4().simple().to_string();
            changed = true;
        }
        // Ältere Versionen kannten nur einen Server.
        if config.servers.is_empty() && config.active_server().is_some() {
            config.remember_active();
            changed = true;
        }
        if changed {
            let _ = config.save(paths);
        }
        config
    }

    /// Der gerade angemeldete Server.
    pub fn active_server(&self) -> Option<SavedServer> {
        Some(SavedServer {
            url: self.server_url.clone()?,
            name: self.server_name.clone().unwrap_or_default(),
            user_id: self.user_id.clone()?,
            user_name: self.user_name.clone().unwrap_or_default(),
            seerr_url: self.seerr_url.clone(),
        })
    }

    /// Nummer des aktiven Servers in `servers`.
    pub fn active_index(&self) -> Option<usize> {
        let url = self.server_url.as_deref()?;
        let user = self.user_id.as_deref()?;
        self.servers
            .iter()
            .position(|s| s.url == url && s.user_id == user)
    }

    /// Übernimmt den aktiven Server in die Liste (bzw. aktualisiert ihn dort).
    pub fn remember_active(&mut self) {
        let Some(active) = self.active_server() else {
            return;
        };
        match self.active_index() {
            Some(i) => self.servers[i] = active,
            None => self.servers.push(active),
        }
    }

    /// Macht einen gespeicherten Server zum aktiven.
    pub fn activate(&mut self, server: &SavedServer) {
        self.server_url = Some(server.url.clone());
        self.server_name = Some(server.name.clone());
        self.user_id = Some(server.user_id.clone());
        self.user_name = Some(server.user_name.clone());
        self.seerr_url = server.seerr_url.clone();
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

    /// Inhalt der Ersatzdatei: Konto → Token. Ältere Versionen schrieben nur
    /// ein einzelnes Token; das gilt dann für jedes Konto.
    fn read_file(&self) -> (std::collections::BTreeMap<String, String>, Option<String>) {
        let Ok(text) = std::fs::read_to_string(&self.file) else {
            return Default::default();
        };
        match serde_json::from_str(&text) {
            Ok(map) => (map, None),
            Err(_) => {
                let legacy = text.trim().to_owned();
                (Default::default(), (!legacy.is_empty()).then_some(legacy))
            }
        }
    }

    fn write_file(&self, map: &std::collections::BTreeMap<String, String>) {
        let result = if map.is_empty() {
            match std::fs::remove_file(&self.file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            serde_json::to_string_pretty(map)
                .map_err(std::io::Error::other)
                .and_then(|json| write_private(&self.file, &json))
        };
        if let Err(e) = result {
            tracing::error!("Token konnte nicht gespeichert werden: {e}");
        }
    }

    pub fn save(&self, server: &str, user_id: &str, token: &str) {
        let account = self.account(server, user_id);
        let stored =
            keyring::Entry::new(KEYRING_SERVICE, &account).and_then(|e| e.set_password(token));
        let (mut map, _) = self.read_file();
        match stored {
            Ok(()) => {
                map.remove(&account);
            }
            Err(e) => {
                tracing::warn!(
                    "Schlüsselbund nicht verfügbar ({e}), Token wird in Datei gespeichert"
                );
                map.insert(account, token.to_owned());
            }
        }
        self.write_file(&map);
    }

    pub fn load(&self, server: &str, user_id: &str) -> Option<String> {
        let account = self.account(server, user_id);
        keyring::Entry::new(KEYRING_SERVICE, &account)
            .and_then(|e| e.get_password())
            .ok()
            .or_else(|| {
                let (mut map, legacy) = self.read_file();
                if let Some(token) = map.remove(&account) {
                    return Some(token);
                }
                // Altes Format beim ersten Lesen dem Konto zuordnen
                let token = legacy?;
                map.insert(account.clone(), token.clone());
                self.write_file(&map);
                Some(token)
            })
            .filter(|t| !t.is_empty())
    }

    pub fn delete(&self, server: &str, user_id: &str) {
        let account = self.account(server, user_id);
        if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, &account) {
            let _ = e.delete_credential();
        }
        let (mut map, _) = self.read_file();
        map.remove(&account);
        self.write_file(&map);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_tokens_per_account() {
        let dir = std::env::temp_dir().join(format!("jr-tokens-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = TokenStore {
            file: dir.join("token"),
            prefix: "",
        };
        // Altes Format: ein einzelnes Token gilt für jedes Konto
        std::fs::write(&store.file, "alt\n").unwrap();
        assert_eq!(store.read_file().1.as_deref(), Some("alt"));
        let mut map = std::collections::BTreeMap::new();
        map.insert(store.account("a", "1"), "t1".to_string());
        map.insert(store.account("b", "2"), "t2".to_string());
        store.write_file(&map);
        let (read, legacy) = store.read_file();
        assert_eq!(read, map);
        assert!(legacy.is_none());
        map.clear();
        store.write_file(&map);
        assert!(!store.file.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
