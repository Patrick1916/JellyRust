//! Start-Cache: Bibliotheken und Startseite vom letzten Mal.
//!
//! Beim Start zeigt die App diesen Stand sofort an und lädt danach im
//! Hintergrund frisch. Eine Datei je Benutzer im Cache-Verzeichnis; beim
//! Abmelden wird sie gelöscht.

use std::path::PathBuf;
use std::rc::Rc;

use jf_api::models::BaseItemDto;
use serde::{Deserialize, Serialize};

use crate::config::Paths;
use crate::state::AppState;

/// Bei Änderungen am Format erhöhen; ältere Dateien werden dann ignoriert.
const FORMAT: u32 = 1;

/// Eine Zeile der Startseite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub title: String,
    pub wide: bool,
    pub items: Vec<BaseItemDto>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct StartCache {
    pub format: u32,
    pub libraries: Vec<BaseItemDto>,
    pub rows: Vec<Row>,
}

fn path(paths: &Paths, user_id: &str) -> PathBuf {
    let safe: String = user_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    paths.cache_dir.join(format!("start-{safe}.json"))
}

fn current_user(state: &AppState) -> Option<String> {
    state.config.borrow().user_id.clone()
}

/// Liest den Stand des letzten Starts (falls vorhanden und lesbar).
pub fn load(state: &AppState) -> Option<StartCache> {
    let user = current_user(state)?;
    let bytes = std::fs::read(path(&state.paths, &user)).ok()?;
    match serde_json::from_slice::<StartCache>(&bytes) {
        Ok(c) if c.format == FORMAT && !c.libraries.is_empty() => Some(c),
        Ok(_) => None,
        Err(e) => {
            tracing::debug!("Start-Cache unlesbar: {e}");
            None
        }
    }
}

/// Speichert Bibliotheken und Startseite im Hintergrund.
pub fn save(state: &Rc<AppState>, rows: &[Row]) {
    let Some(user) = current_user(state) else {
        return;
    };
    let cache = StartCache {
        format: FORMAT,
        libraries: state.libraries.borrow().clone(),
        rows: rows.to_vec(),
    };
    if cache.libraries.is_empty() {
        return;
    }
    let file = path(&state.paths, &user);
    state.rt.spawn_blocking(move || {
        let result = serde_json::to_vec(&cache)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                // Erst in eine Nachbardatei schreiben, dann umbenennen:
                // ein Absturz hinterlässt nie eine halbe Datei.
                let tmp = file.with_extension("json.tmp");
                std::fs::write(&tmp, bytes)?;
                std::fs::rename(&tmp, &file)
            });
        if let Err(e) = result {
            tracing::debug!("Start-Cache nicht gespeichert: {e}");
        }
    });
}

/// Löscht den Cache des Benutzers (beim Abmelden).
pub fn delete(paths: &Paths, user_id: &str) {
    let _ = std::fs::remove_file(path(paths, user_id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_keeps_items() {
        let item: BaseItemDto = serde_json::from_str(
            r#"{"Id":"a1","Name":"Lichtjahre","Type":"Movie",
                "UserData":{"PlaybackPositionTicks":50000000,"Played":false}}"#,
        )
        .unwrap();
        let cache = StartCache {
            format: FORMAT,
            libraries: vec![item.clone()],
            rows: vec![Row {
                title: "Weiterschauen".into(),
                wide: true,
                items: vec![item],
            }],
        };
        let json = serde_json::to_vec(&cache).unwrap();
        let back: StartCache = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.rows[0].items[0].name, "Lichtjahre");
        assert_eq!(back.libraries[0].id, "a1");
    }
}
