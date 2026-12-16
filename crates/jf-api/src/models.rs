//! Datentypen der Jellyfin-API, beschränkt auf die Felder, die JellyRust nutzt.
//!
//! Alle Felder sind tolerant deserialisiert (`default`), damit neue oder
//! fehlende Felder in künftigen Serverversionen nicht zum Absturz führen.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PublicSystemInfo {
    pub server_name: String,
    pub version: String,
    pub id: String,
    pub product_name: Option<String>,
    pub startup_wizard_completed: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserDto {
    pub id: String,
    pub name: String,
    pub server_id: Option<String>,
    pub primary_image_tag: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AuthenticationResult {
    pub user: UserDto,
    pub access_token: String,
    pub server_id: String,
}

/// Art eines Eintrags. Unbekannte Arten landen in [`BaseItemKind::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BaseItemKind {
    Movie,
    Series,
    Season,
    Episode,
    BoxSet,
    Folder,
    CollectionFolder,
    UserView,
    Video,
    MusicVideo,
    Audio,
    MusicAlbum,
    Playlist,
    #[default]
    #[serde(other)]
    Other,
}

impl BaseItemKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Movie => "Movie",
            Self::Series => "Series",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::BoxSet => "BoxSet",
            Self::Folder => "Folder",
            Self::CollectionFolder => "CollectionFolder",
            Self::UserView => "UserView",
            Self::Video => "Video",
            Self::MusicVideo => "MusicVideo",
            Self::Audio => "Audio",
            Self::MusicAlbum => "MusicAlbum",
            Self::Playlist => "Playlist",
            Self::Other => "",
        }
    }

    /// Kann der Eintrag direkt abgespielt werden?
    pub fn is_playable(&self) -> bool {
        matches!(
            self,
            Self::Movie | Self::Episode | Self::Video | Self::MusicVideo
        )
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserItemData {
    pub playback_position_ticks: i64,
    pub play_count: i32,
    pub is_favorite: bool,
    pub played: bool,
    pub played_percentage: Option<f64>,
    pub unplayed_item_count: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct BaseItemDto {
    pub id: String,
    pub name: String,
    #[serde(rename = "Type")]
    pub kind: BaseItemKind,
    pub collection_type: Option<String>,
    pub is_folder: Option<bool>,
    pub overview: Option<String>,
    pub production_year: Option<i32>,
    pub official_rating: Option<String>,
    pub community_rating: Option<f32>,
    pub run_time_ticks: Option<i64>,
    pub series_id: Option<String>,
    pub series_name: Option<String>,
    pub season_id: Option<String>,
    pub season_name: Option<String>,
    pub index_number: Option<i32>,
    pub parent_index_number: Option<i32>,
    pub child_count: Option<i32>,
    pub primary_image_aspect_ratio: Option<f64>,
    pub image_tags: HashMap<String, String>,
    pub backdrop_image_tags: Vec<String>,
    pub image_blur_hashes: HashMap<String, HashMap<String, String>>,
    pub user_data: Option<UserItemData>,
    pub genres: Vec<String>,
    pub taglines: Vec<String>,
    pub premiere_date: Option<String>,
    pub end_date: Option<String>,
    pub status: Option<String>,
    pub series_primary_image_tag: Option<String>,
    pub parent_backdrop_item_id: Option<String>,
    pub parent_backdrop_image_tags: Option<Vec<String>>,
    pub parent_thumb_item_id: Option<String>,
    pub parent_thumb_image_tag: Option<String>,
}

impl BaseItemDto {
    /// Tag des Hauptbildes, falls vorhanden.
    pub fn primary_image_tag(&self) -> Option<&str> {
        self.image_tags.get("Primary").map(String::as_str)
    }

    /// BlurHash des Hauptbildes, falls der Server einen liefert.
    pub fn primary_blur_hash(&self) -> Option<&str> {
        let tag = self.primary_image_tag()?;
        self.image_blur_hashes
            .get("Primary")?
            .get(tag)
            .map(String::as_str)
    }

    /// Bild für Querformat-Karten (16:9): eigenes Vorschaubild, sonst
    /// Hintergrundbild, sonst das der Serie. Liefert (Eintrags-ID, Bildtyp, Tag).
    pub fn wide_image(&self) -> Option<(String, &'static str, String)> {
        if self.kind == BaseItemKind::Episode
            && let Some(tag) = self.primary_image_tag()
        {
            return Some((self.id.clone(), "Primary", tag.to_owned()));
        }
        if let Some(tag) = self.image_tags.get("Thumb") {
            return Some((self.id.clone(), "Thumb", tag.clone()));
        }
        if let Some(tag) = self.backdrop_image_tags.first() {
            return Some((self.id.clone(), "Backdrop", tag.clone()));
        }
        if let (Some(id), Some(tag)) = (&self.parent_thumb_item_id, &self.parent_thumb_image_tag) {
            return Some((id.clone(), "Thumb", tag.clone()));
        }
        if let (Some(id), Some(tags)) = (
            &self.parent_backdrop_item_id,
            &self.parent_backdrop_image_tags,
        ) && let Some(tag) = tags.first()
        {
            return Some((id.clone(), "Backdrop", tag.clone()));
        }
        self.primary_image_tag()
            .map(|t| (self.id.clone(), "Primary", t.to_owned()))
    }

    /// Hochformat-Poster: eigenes Hauptbild, bei Folgen das der Serie.
    pub fn poster_image(&self) -> Option<(String, &'static str, String)> {
        if self.kind == BaseItemKind::Episode
            && let (Some(id), Some(tag)) = (&self.series_id, &self.series_primary_image_tag)
        {
            return Some((id.clone(), "Primary", tag.clone()));
        }
        self.primary_image_tag()
            .map(|t| (self.id.clone(), "Primary", t.to_owned()))
    }

    /// Großes Hintergrundbild für Detailseiten.
    pub fn backdrop_image(&self) -> Option<(String, &'static str, String)> {
        if let Some(tag) = self.backdrop_image_tags.first() {
            return Some((self.id.clone(), "Backdrop", tag.clone()));
        }
        if let (Some(id), Some(tags)) = (
            &self.parent_backdrop_item_id,
            &self.parent_backdrop_image_tags,
        ) && let Some(tag) = tags.first()
        {
            return Some((id.clone(), "Backdrop", tag.clone()));
        }
        None
    }

    /// Gespeicherte Wiedergabeposition in Sekunden (0, wenn keine).
    pub fn resume_position_seconds(&self) -> f64 {
        self.user_data
            .as_ref()
            .map(|d| crate::ticks_to_seconds(d.playback_position_ticks))
            .unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ItemsResult {
    pub items: Vec<BaseItemDto>,
    pub total_record_count: u32,
    pub start_index: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaStream {
    pub index: i32,
    #[serde(rename = "Type")]
    pub stream_type: String,
    pub codec: Option<String>,
    pub language: Option<String>,
    pub title: Option<String>,
    pub display_title: Option<String>,
    pub is_default: bool,
    pub is_forced: bool,
    pub is_external: bool,
    pub delivery_method: Option<String>,
    pub delivery_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSourceInfo {
    pub id: String,
    pub name: Option<String>,
    pub container: Option<String>,
    pub protocol: Option<String>,
    pub run_time_ticks: Option<i64>,
    pub supports_direct_play: bool,
    pub supports_direct_stream: bool,
    pub supports_transcoding: bool,
    pub transcoding_url: Option<String>,
    pub e_tag: Option<String>,
    pub media_streams: Vec<MediaStream>,
    pub default_audio_stream_index: Option<i32>,
    pub default_subtitle_stream_index: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PlaybackInfoResponse {
    pub media_sources: Vec<MediaSourceInfo>,
    pub play_session_id: Option<String>,
    pub error_code: Option<String>,
}

/// Geräteprofil für `PlaybackInfo`.
///
/// mpv spielt praktisch jedes Format selbst ab, deshalb erlauben wir Direct Play
/// für alles und geben als Rückfall nur HLS mit H.264/AAC an.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceProfile {
    pub name: String,
    pub max_streaming_bitrate: i64,
    pub max_static_bitrate: i64,
    pub direct_play_profiles: Vec<DirectPlayProfile>,
    pub transcoding_profiles: Vec<TranscodingProfile>,
    pub subtitle_profiles: Vec<SubtitleProfile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct DirectPlayProfile {
    #[serde(rename = "Type")]
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct TranscodingProfile {
    #[serde(rename = "Type")]
    pub kind: String,
    pub container: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub protocol: String,
    pub context: String,
    pub max_audio_channels: String,
    pub break_on_non_key_frames: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SubtitleProfile {
    pub format: String,
    pub method: String,
}

impl DeviceProfile {
    /// Profil für einen mpv-basierten Desktop-Player.
    pub fn mpv_desktop() -> Self {
        let subtitle_formats = [
            "srt", "subrip", "ass", "ssa", "vtt", "webvtt", "pgs", "pgssub", "dvdsub", "dvbsub",
            "sub",
        ];
        Self {
            name: "JellyRust mpv".into(),
            max_streaming_bitrate: 400_000_000,
            max_static_bitrate: 400_000_000,
            direct_play_profiles: vec![
                DirectPlayProfile {
                    kind: "Video".into(),
                },
                DirectPlayProfile {
                    kind: "Audio".into(),
                },
            ],
            transcoding_profiles: vec![TranscodingProfile {
                kind: "Video".into(),
                container: "ts".into(),
                video_codec: "h264,hevc".into(),
                audio_codec: "aac,ac3,eac3,mp3,opus,flac".into(),
                protocol: "hls".into(),
                context: "Streaming".into(),
                max_audio_channels: "8".into(),
                break_on_non_key_frames: true,
            }],
            subtitle_profiles: subtitle_formats
                .iter()
                .flat_map(|f| {
                    [
                        SubtitleProfile {
                            format: (*f).into(),
                            method: "Embed".into(),
                        },
                        SubtitleProfile {
                            format: (*f).into(),
                            method: "External".into(),
                        },
                    ]
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackInfoRequest {
    pub user_id: String,
    pub start_time_ticks: Option<i64>,
    pub auto_open_live_stream: bool,
    pub enable_direct_play: bool,
    pub enable_direct_stream: bool,
    pub enable_transcoding: bool,
    pub device_profile: DeviceProfile,
}

/// Fortschrittsmeldung an den Server (Start, Fortschritt und Stopp nutzen
/// dieselben Felder).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackReport {
    pub item_id: String,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub position_ticks: Option<i64>,
    pub is_paused: bool,
    pub is_muted: bool,
    pub can_seek: bool,
    pub play_method: Option<PlayMethod>,
    pub audio_stream_index: Option<i32>,
    pub subtitle_stream_index: Option<i32>,
    pub volume_level: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct QuickConnectResult {
    pub authenticated: bool,
    pub secret: String,
    pub code: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PlayMethod {
    DirectPlay,
    DirectStream,
    Transcode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_item_kind_is_other() {
        let item: BaseItemDto =
            serde_json::from_str(r#"{"Id":"1","Name":"x","Type":"AudioBook"}"#).unwrap();
        assert_eq!(item.kind, BaseItemKind::Other);
    }

    #[test]
    fn blur_hash_lookup() {
        let item: BaseItemDto = serde_json::from_str(
            r#"{"Id":"1","Name":"x","Type":"Movie","ImageTags":{"Primary":"t1"},
                "ImageBlurHashes":{"Primary":{"t1":"LEHV6nWB2yk8"}}}"#,
        )
        .unwrap();
        assert_eq!(item.primary_image_tag(), Some("t1"));
        assert_eq!(item.primary_blur_hash(), Some("LEHV6nWB2yk8"));
        assert!(item.kind.is_playable());
    }
}
