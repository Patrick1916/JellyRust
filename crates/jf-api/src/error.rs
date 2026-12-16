use thiserror::Error;

/// Fehler, die beim Zugriff auf einen Jellyfin-Server auftreten können.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Ungültige Serveradresse: {0}")]
    InvalidUrl(String),

    #[error("Server nicht erreichbar: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Benutzername oder Passwort ist falsch")]
    Unauthorized,

    #[error("Keine Berechtigung für diese Aktion")]
    Forbidden,

    #[error("Nicht gefunden")]
    NotFound,

    #[error("Server meldet Fehler {status}: {message}")]
    Status { status: u16, message: String },

    #[error("Nicht angemeldet")]
    NotLoggedIn,

    #[error("Antwort des Servers nicht lesbar: {0}")]
    Decode(String),
}

pub type Result<T> = std::result::Result<T, Error>;
