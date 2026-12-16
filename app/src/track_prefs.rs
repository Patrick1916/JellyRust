//! Ton- und Untertitelspur je Serie merken.
//!
//! Wählt man in einer Folge eine Spur, gilt sie für alle weiteren Folgen
//! derselben Serie. Gespeichert wird die Sprache (und der Titel als
//! Unterscheidung, z. B. „Forced“ oder „Kommentar“) in `tracks.json` im
//! Einstellungsordner.

use std::collections::HashMap;
use std::path::PathBuf;

use jr_player::{Track, TrackKind};
use serde::{Deserialize, Serialize};

use crate::config::Paths;

/// Merkmale einer Spur, an denen sie in der nächsten Folge wiedererkannt wird.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackKey {
    pub lang: Option<String>,
    pub title: Option<String>,
}

impl TrackKey {
    pub fn of(track: &Track) -> Self {
        Self {
            lang: track.lang.clone(),
            title: track.title.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesPref {
    pub audio: Option<TrackKey>,
    /// `Some(None)` heißt: Untertitel bewusst aus.
    pub subtitle: Option<Option<TrackKey>>,
}

#[derive(Debug, Default)]
pub struct TrackPrefs {
    file: Option<PathBuf>,
    series: HashMap<String, SeriesPref>,
}

impl TrackPrefs {
    pub fn load(paths: &Paths) -> Self {
        let file = paths.config_dir.join("tracks.json");
        let series = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            file: Some(file),
            series,
        }
    }

    pub fn get(&self, series_id: &str) -> Option<&SeriesPref> {
        self.series.get(series_id)
    }

    pub fn set_audio(&mut self, series_id: &str, key: TrackKey) {
        self.series.entry(series_id.to_owned()).or_default().audio = Some(key);
        self.save();
    }

    pub fn set_subtitle(&mut self, series_id: &str, key: Option<TrackKey>) {
        self.series
            .entry(series_id.to_owned())
            .or_default()
            .subtitle = Some(key);
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        match serde_json::to_vec_pretty(&self.series) {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(file, bytes) {
                    tracing::warn!("Spurwahl nicht gespeichert: {e}");
                }
            }
            Err(e) => tracing::warn!("Spurwahl nicht gespeichert: {e}"),
        }
    }
}

/// Die Spur der Art `kind`, die am besten zu `key` passt: gleiche Sprache
/// und gleicher Titel, sonst gleiche Sprache.
pub fn find(tracks: &[Track], kind: TrackKind, key: &TrackKey) -> Option<i64> {
    let candidates: Vec<&Track> = tracks.iter().filter(|t| t.kind == kind).collect();
    candidates
        .iter()
        .find(|t| TrackKey::of(t) == *key)
        .or_else(|| {
            key.lang.as_ref().and_then(|lang| {
                candidates
                    .iter()
                    .find(|t| t.lang.as_deref() == Some(lang.as_str()))
            })
        })
        .map(|t| t.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, kind: TrackKind, lang: &str, title: Option<&str>) -> Track {
        Track {
            id,
            kind,
            title: title.map(str::to_owned),
            lang: Some(lang.to_owned()),
            selected: false,
            external: false,
        }
    }

    #[test]
    fn prefers_same_title_then_language() {
        let tracks = vec![
            track(1, TrackKind::Audio, "eng", None),
            track(2, TrackKind::Audio, "ger", Some("Kommentar")),
            track(3, TrackKind::Audio, "ger", None),
            track(1, TrackKind::Subtitle, "ger", Some("Forced")),
        ];
        let key = TrackKey {
            lang: Some("ger".into()),
            title: None,
        };
        assert_eq!(find(&tracks, TrackKind::Audio, &key), Some(3));
        let key = TrackKey {
            lang: Some("ger".into()),
            title: Some("Kommentar".into()),
        };
        assert_eq!(find(&tracks, TrackKind::Audio, &key), Some(2));
        let key = TrackKey {
            lang: Some("ger".into()),
            title: Some("Voll".into()),
        };
        assert_eq!(find(&tracks, TrackKind::Subtitle, &key), Some(1));
        let key = TrackKey {
            lang: Some("fre".into()),
            title: None,
        };
        assert_eq!(find(&tracks, TrackKind::Audio, &key), None);
    }
}
