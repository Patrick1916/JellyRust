//! `jf-api`: ein schlanker, asynchroner Client für die Jellyfin-API.
//!
//! Das Crate deckt bewusst nur die Endpunkte ab, die ein reiner Player braucht
//! (Anmeldung, Bibliotheken, Einträge, Bilder, Wiedergabe, Fortschritt).
//! Ziel ist die jeweils aktuelle Jellyfin-Version (12.x). Seit Jellyfin 12
//! wird ausschließlich der `Authorization: MediaBrowser ...`-Header akzeptiert,
//! `api_key`-Parameter und `X-Emby-*`-Header gibt es nicht mehr.

mod auth;
mod client;
mod error;
pub mod models;
mod query;
pub mod syncplay;

pub use auth::{ClientInfo, authorization_header};
pub use client::{Client, PlaybackDetails, Session, normalize_server_url};
pub use error::{Error, Result};
pub use query::{ItemsQuery, SortOrder};

/// Jellyfin rechnet Zeiten in "Ticks" zu je 100 Nanosekunden.
pub const TICKS_PER_SECOND: i64 = 10_000_000;

/// Wandelt Sekunden in Jellyfin-Ticks um.
pub fn seconds_to_ticks(seconds: f64) -> i64 {
    (seconds * TICKS_PER_SECOND as f64).round() as i64
}

/// Wandelt Jellyfin-Ticks in Sekunden um.
pub fn ticks_to_seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_conversion_roundtrips() {
        assert_eq!(seconds_to_ticks(1.5), 15_000_000);
        assert_eq!(ticks_to_seconds(300_230_000), 30.023);
    }
}
