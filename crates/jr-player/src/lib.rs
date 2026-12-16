//! `jr-player`: Wiedergabe mit libmpv.
//!
//! mpv zeichnet über die Render-API in den OpenGL-Framebuffer des Fensters,
//! die Oberfläche (Slint) legt ihre Bedienelemente darüber. Die Steuerung
//! (Laden, Pause, Spulen, Spuren) läuft über [`Player`], Zustandsänderungen
//! kommen als [`PlayerEvent`] aus einem eigenen Ereignis-Thread.

mod player;
mod render;

pub use player::{Player, PlayerEvent, PlayerOptions, Track, TrackKind};
pub use render::VideoRenderer;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("libmpv: {0}")]
    Mpv(String),
}

impl From<libmpv2::Error> for Error {
    fn from(e: libmpv2::Error) -> Self {
        Error::Mpv(format!("{e:?}"))
    }
}

pub type Result<T> = std::result::Result<T, Error>;
