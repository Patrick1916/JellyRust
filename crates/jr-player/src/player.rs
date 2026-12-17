use std::path::PathBuf;
use std::sync::Arc;

use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv};

use crate::Result;

/// Einstellungen beim Anlegen des Players.
#[derive(Debug, Clone, Default)]
pub struct PlayerOptions {
    /// Ordner mit einer eigenen `mpv.conf` (und `input.conf`), optional.
    pub config_dir: Option<PathBuf>,
    /// Hardware-Dekodierung, Standard `auto-safe`.
    pub hwdec: Option<String>,
}

/// Ereignisse aus mpv, die die Oberfläche interessieren.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Aktuelle Position in Sekunden.
    Position(f64),
    /// Gesamtlänge in Sekunden.
    Duration(f64),
    Paused(bool),
    /// mpv puffert gerade (Netzwerk).
    Buffering(bool),
    Volume(f64),
    /// Ton stummgeschaltet.
    Muted(bool),
    /// Wiedergabegeschwindigkeit (1.0 = normal).
    Speed(f64),
    /// Datei ist geladen, Spuren sind bekannt.
    FileLoaded,
    /// Wiedergabe läuft (wieder), nach dem Laden oder nach einem Sprung.
    Restarted,
    /// Wiedergabe beendet. `eof` ist `true`, wenn das Ende erreicht wurde.
    Ended {
        eof: bool,
        error: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
    Subtitle,
}

/// Eine Ton-, Bild- oder Untertitelspur aus mpvs `track-list`.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: i64,
    pub kind: TrackKind,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub selected: bool,
    pub external: bool,
}

impl Track {
    /// Anzeigename wie "Deutsch (ger)" oder "Spur 2".
    pub fn label(&self) -> String {
        match (&self.title, &self.lang) {
            (Some(t), Some(l)) => format!("{t} ({l})"),
            (Some(t), None) => t.clone(),
            (None, Some(l)) => l.clone(),
            (None, None) => format!("Spur {}", self.id),
        }
    }
}

const OBS_TIME_POS: u64 = 1;
const OBS_DURATION: u64 = 2;
const OBS_PAUSE: u64 = 3;
const OBS_BUFFERING: u64 = 4;
const OBS_VOLUME: u64 = 5;
const OBS_MUTE: u64 = 6;
const OBS_SPEED: u64 = 7;

/// Steuerung einer mpv-Instanz.
///
/// Es gibt pro App genau einen Player, der bis zum Programmende lebt. Die
/// mpv-Instanz wird deshalb bewusst nie freigegeben (`'static`), damit der
/// Render-Kontext, der auf sie verweist, ohne selbstreferenzielle Strukturen
/// auskommt.
#[derive(Clone)]
pub struct Player {
    mpv: &'static Mpv,
    _events: Arc<std::thread::JoinHandle<()>>,
}

impl Player {
    pub fn new(
        options: PlayerOptions,
        on_event: impl Fn(PlayerEvent) + Send + 'static,
    ) -> Result<Self> {
        // libmpv verlangt LC_NUMERIC=C, sonst lehnt mpv_create ab.
        #[cfg(unix)]
        unsafe {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }

        let mpv = Mpv::with_initializer(|init| {
            init.set_option("vo", "libmpv")?;
            init.set_option("hwdec", options.hwdec.as_deref().unwrap_or("auto-safe"))?;
            init.set_option("keep-open", "no")?;
            init.set_option("idle", "yes")?;
            init.set_option("osc", "no")?;
            init.set_option("input-default-bindings", "no")?;
            init.set_option("ytdl", "no")?;
            init.set_option("cache", "yes")?;
            init.set_option("demuxer-max-bytes", "150MiB")?;
            init.set_option("sub-auto", "no")?;
            init.set_option("audio-client-name", "JellyRust")?;
            // Ohne Audiogerät trotzdem Bild zeigen statt abzubrechen.
            init.set_option("audio-fallback-to-null", "yes")?;
            init.set_option("terminal", "no")?;
            if let Some(dir) = &options.config_dir
                && dir.join("mpv.conf").exists()
            {
                init.set_option("config-dir", dir.to_string_lossy().as_ref())?;
                init.set_option("config", "yes")?;
            }
            Ok(())
        })?;
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));

        mpv.disable_deprecated_events()?;
        mpv.observe_property("time-pos", Format::Double, OBS_TIME_POS)?;
        mpv.observe_property("duration", Format::Double, OBS_DURATION)?;
        mpv.observe_property("pause", Format::Flag, OBS_PAUSE)?;
        mpv.observe_property("paused-for-cache", Format::Flag, OBS_BUFFERING)?;
        mpv.observe_property("volume", Format::Double, OBS_VOLUME)?;
        mpv.observe_property("mute", Format::Flag, OBS_MUTE)?;
        mpv.observe_property("speed", Format::Double, OBS_SPEED)?;

        let events = std::thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || event_loop(mpv, on_event))
            .expect("Thread für mpv-Ereignisse konnte nicht gestartet werden");

        Ok(Self {
            mpv,
            _events: Arc::new(events),
        })
    }

    pub(crate) fn mpv(&self) -> &'static Mpv {
        self.mpv
    }

    /// Lädt eine URL und startet die Wiedergabe.
    ///
    /// `headers` werden bei jeder HTTP-Anfrage mitgeschickt (z. B. der
    /// Jellyfin-Authorization-Header, der Kommas enthält und deshalb einzeln
    /// angehängt wird). `start_seconds` setzt die Startposition.
    pub fn load(&self, url: &str, headers: &[String], start_seconds: f64) -> Result<()> {
        self.mpv
            .command("change-list", &["http-header-fields", "clr", ""])?;
        for h in headers {
            self.mpv
                .command("change-list", &["http-header-fields", "append", h])?;
        }
        let start = if start_seconds > 0.5 {
            format!("{start_seconds:.3}")
        } else {
            "none".into()
        };
        self.mpv.set_property("start", start.as_str())?;
        self.mpv.set_property("pause", false)?;
        self.mpv.command("loadfile", &[url, "replace"])?;
        Ok(())
    }

    /// Fügt eine externe Untertiteldatei hinzu, ohne sie auszuwählen.
    pub fn add_subtitle(&self, url: &str, title: &str, lang: &str) -> Result<()> {
        self.mpv.command("sub-add", &[url, "auto", title, lang])?;
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.mpv.command("stop", &[])?;
        Ok(())
    }

    pub fn set_pause(&self, paused: bool) -> Result<()> {
        self.mpv.set_property("pause", paused)?;
        Ok(())
    }

    pub fn toggle_pause(&self) -> Result<()> {
        self.mpv.command("cycle", &["pause"])?;
        Ok(())
    }

    pub fn seek_absolute(&self, seconds: f64) -> Result<()> {
        self.mpv
            .command("seek", &[&format!("{seconds:.3}"), "absolute"])?;
        Ok(())
    }

    /// Setzt die Wiedergabegeschwindigkeit (0.25 bis 4).
    pub fn set_speed(&self, speed: f64) -> Result<()> {
        self.mpv.set_property("speed", speed.clamp(0.25, 4.0))?;
        Ok(())
    }

    pub fn seek_relative(&self, seconds: f64) -> Result<()> {
        self.mpv
            .command("seek", &[&format!("{seconds:.3}"), "relative"])?;
        Ok(())
    }

    /// Lautstärke 0–100 (mpv erlaubt bis 130).
    pub fn set_volume(&self, volume: f64) -> Result<()> {
        self.mpv.set_property("volume", volume.clamp(0.0, 130.0))?;
        Ok(())
    }

    pub fn set_mute(&self, muted: bool) -> Result<()> {
        self.mpv.set_property("mute", muted)?;
        Ok(())
    }

    pub fn is_muted(&self) -> bool {
        self.mpv.get_property::<bool>("mute").unwrap_or(false)
    }

    /// Erlaubt Web-Adressen wie YouTube über yt-dlp (für Trailer), höchstens 1080p.
    pub fn set_ytdl(&self, enabled: bool) -> Result<()> {
        self.mpv
            .set_property("ytdl", if enabled { "yes" } else { "no" })?;
        if enabled {
            self.mpv.set_property(
                "ytdl-format",
                "bestvideo[height<=?1080]+bestaudio/best[height<=?1080]/best",
            )?;
        }
        Ok(())
    }

    /// Pfad zu yt-dlp für mpvs ytdl_hook (sonst sucht mpv nur im PATH).
    pub fn set_ytdl_path(&self, path: &str) -> Result<()> {
        self.mpv.command(
            "change-list",
            &[
                "script-opts",
                "append",
                &format!("ytdl_hook-ytdl_path={path}"),
            ],
        )?;
        Ok(())
    }

    /// Gleicht laute und leise Stellen an (dynamische Normalisierung über
    /// den ffmpeg-Filter `dynaudnorm`), z. B. gegen laute Effekte und leise
    /// Dialoge.
    pub fn set_normalize(&self, enabled: bool) -> Result<()> {
        let filter = if enabled {
            "lavfi=[dynaudnorm=f=250:g=31:p=0.9:m=10]"
        } else {
            ""
        };
        self.mpv.set_property("af", filter)?;
        Ok(())
    }

    pub fn toggle_mute(&self) -> Result<()> {
        self.mpv.command("cycle", &["mute"])?;
        Ok(())
    }

    pub fn position(&self) -> Option<f64> {
        self.mpv.get_property::<f64>("time-pos").ok()
    }

    pub fn is_paused(&self) -> bool {
        self.mpv.get_property::<bool>("pause").unwrap_or(false)
    }

    /// Wählt die Tonspur mit der mpv-ID `id`.
    pub fn select_audio(&self, id: i64) -> Result<()> {
        self.mpv.set_property("aid", id)?;
        Ok(())
    }

    /// Wählt die Untertitelspur `id`, `None` schaltet Untertitel aus.
    pub fn select_subtitle(&self, id: Option<i64>) -> Result<()> {
        match id {
            Some(id) => self.mpv.set_property("sid", id)?,
            None => self.mpv.set_property("sid", "no")?,
        }
        Ok(())
    }

    /// Schaltet zur nächsten Spur der Art `kind` weiter.
    pub fn cycle_track(&self, kind: TrackKind) -> Result<()> {
        let prop = match kind {
            TrackKind::Audio => "aid",
            TrackKind::Subtitle => "sid",
            TrackKind::Video => "vid",
        };
        self.mpv.command("cycle", &[prop])?;
        Ok(())
    }

    /// Liest die Spurliste der aktuellen Datei.
    pub fn tracks(&self) -> Vec<Track> {
        let count = self
            .mpv
            .get_property::<i64>("track-list/count")
            .unwrap_or(0);
        (0..count)
            .filter_map(|i| {
                let get_s = |k: &str| {
                    self.mpv
                        .get_property::<String>(&format!("track-list/{i}/{k}"))
                        .ok()
                };
                let kind = match get_s("type")?.as_str() {
                    "video" => TrackKind::Video,
                    "audio" => TrackKind::Audio,
                    "sub" => TrackKind::Subtitle,
                    _ => return None,
                };
                Some(Track {
                    id: self
                        .mpv
                        .get_property::<i64>(&format!("track-list/{i}/id"))
                        .ok()?,
                    kind,
                    title: get_s("title"),
                    lang: get_s("lang"),
                    selected: self
                        .mpv
                        .get_property::<bool>(&format!("track-list/{i}/selected"))
                        .unwrap_or(false),
                    external: self
                        .mpv
                        .get_property::<bool>(&format!("track-list/{i}/external"))
                        .unwrap_or(false),
                })
            })
            .collect()
    }
}

fn event_loop(mpv: &'static Mpv, on_event: impl Fn(PlayerEvent)) {
    loop {
        let Some(event) = mpv.wait_event(-1.0) else {
            continue;
        };
        match event {
            Ok(Event::PropertyChange {
                reply_userdata,
                change,
                ..
            }) => {
                let ev = match (reply_userdata, change) {
                    (OBS_TIME_POS, PropertyData::Double(v)) => PlayerEvent::Position(v),
                    (OBS_DURATION, PropertyData::Double(v)) => PlayerEvent::Duration(v),
                    (OBS_PAUSE, PropertyData::Flag(v)) => PlayerEvent::Paused(v),
                    (OBS_BUFFERING, PropertyData::Flag(v)) => PlayerEvent::Buffering(v),
                    (OBS_VOLUME, PropertyData::Double(v)) => PlayerEvent::Volume(v),
                    (OBS_MUTE, PropertyData::Flag(v)) => PlayerEvent::Muted(v),
                    (OBS_SPEED, PropertyData::Double(v)) => PlayerEvent::Speed(v),
                    _ => continue,
                };
                on_event(ev);
            }
            Ok(Event::FileLoaded) => on_event(PlayerEvent::FileLoaded),
            Ok(Event::PlaybackRestart) => on_event(PlayerEvent::Restarted),
            Ok(Event::EndFile(reason)) => {
                // 0 = EOF, 2 = Stop, 3 = Quit, 4 = Fehler, 5 = Weiterleitung
                if reason == 5 {
                    continue;
                }
                on_event(PlayerEvent::Ended {
                    eof: reason == 0,
                    error: None,
                });
            }
            Ok(Event::Shutdown) => break,
            Ok(_) => {}
            // Audioausgabe fehlgeschlagen (-14): Wiedergabe lief ohne Ton weiter.
            Err(libmpv2::Error::Raw(-14)) => {
                tracing::warn!("mpv: Audioausgabe nicht verfügbar");
                on_event(PlayerEvent::Ended {
                    eof: true,
                    error: None,
                });
            }
            Err(e) => {
                tracing::warn!("mpv: {e:?}");
                on_event(PlayerEvent::Ended {
                    eof: false,
                    error: Some(format!("{e:?}")),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_labels() {
        let mut t = Track {
            id: 2,
            kind: TrackKind::Audio,
            title: None,
            lang: None,
            selected: false,
            external: false,
        };
        assert_eq!(t.label(), "Spur 2");
        t.lang = Some("ger".into());
        assert_eq!(t.label(), "ger");
        t.title = Some("Deutsch".into());
        assert_eq!(t.label(), "Deutsch (ger)");
    }
}
