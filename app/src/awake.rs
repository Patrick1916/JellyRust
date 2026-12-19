//! Hält Bildschirm und Rechner wach, solange ein Video läuft.
//!
//! mpv kann das selbst nur für sein eigenes Fenster (`stop-screensaver`); wir
//! zeichnen über die Render-API in Slint, also übernimmt das die App:
//! - Windows: `SetThreadExecutionState` (Bildschirm und Standby).
//! - Linux: `org.freedesktop.ScreenSaver.Inhibit` (KDE, GNOME, XFCE, …) und
//!   zusätzlich `org.freedesktop.PowerManagement.Inhibit` gegen Standby, wo
//!   vorhanden.
//!
//! Die Aufrufe laufen in einem eigenen Thread: D-Bus kann kurz blockieren, und
//! unter Windows gilt der Zustand für den Thread, der ihn gesetzt hat.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

static WANTED: AtomicBool = AtomicBool::new(false);
static WORKER: OnceLock<Mutex<Sender<bool>>> = OnceLock::new();

/// Sperrt (`true`) oder erlaubt (`false`) Bildschirmschoner und Standby.
/// Wiederholte Aufrufe mit demselben Wert kosten nichts.
pub fn set(awake: bool) {
    if WANTED.swap(awake, Ordering::SeqCst) == awake {
        return;
    }
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = channel::<bool>();
        let spawned = std::thread::Builder::new()
            .name("awake".into())
            .spawn(move || {
                let mut inhibitor = imp::Inhibitor::new();
                while let Ok(mut on) = rx.recv() {
                    // Nur der letzte Wunsch zählt.
                    while let Ok(next) = rx.try_recv() {
                        on = next;
                    }
                    inhibitor.set(on);
                }
                inhibitor.set(false);
            });
        if let Err(e) = spawned {
            tracing::warn!("Wachhalte-Thread nicht gestartet: {e}");
        }
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(awake);
    }
}

#[cfg(windows)]
mod imp {
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    pub struct Inhibitor;

    impl Inhibitor {
        pub fn new() -> Self {
            Inhibitor
        }

        pub fn set(&mut self, on: bool) {
            let flags = if on {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            // SAFETY: reine Win32-Funktion ohne Zeiger.
            let prev = unsafe { SetThreadExecutionState(flags) };
            if prev == 0 {
                tracing::warn!("SetThreadExecutionState fehlgeschlagen");
            } else {
                tracing::info!(
                    "Bildschirmschoner/Standby {}",
                    if on { "gesperrt" } else { "freigegeben" }
                );
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use zbus::blocking::Connection;

    const APP: &str = "JellyRust";
    const REASON: &str = "Video wird abgespielt";

    /// Dienste, die `Inhibit(app, reason) -> u32` und `UnInhibit(u32)` kennen.
    const SERVICES: &[(&str, &str, &str)] = &[
        (
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver",
        ),
        (
            "org.freedesktop.PowerManagement",
            "/org/freedesktop/PowerManagement/Inhibit",
            "org.freedesktop.PowerManagement.Inhibit",
        ),
    ];

    /// Die Sperren hängen an der D-Bus-Verbindung, also bleibt sie offen.
    #[derive(Default)]
    pub struct Inhibitor {
        conn: Option<Connection>,
        cookies: Vec<(usize, u32)>,
    }

    impl Inhibitor {
        pub fn new() -> Self {
            Self::default()
        }

        fn connection(&mut self) -> Option<&Connection> {
            if self.conn.is_none() {
                match Connection::session() {
                    Ok(c) => self.conn = Some(c),
                    Err(e) => {
                        tracing::warn!("Kein D-Bus für Bildschirmschoner-Sperre: {e}");
                        return None;
                    }
                }
            }
            self.conn.as_ref()
        }

        pub fn set(&mut self, on: bool) {
            if on {
                if !self.cookies.is_empty() {
                    return;
                }
                let Some(conn) = self.connection().cloned() else {
                    return;
                };
                for (i, (dest, path, iface)) in SERVICES.iter().enumerate() {
                    match conn.call_method(
                        Some(*dest),
                        *path,
                        Some(*iface),
                        "Inhibit",
                        &(APP, REASON),
                    ) {
                        Ok(reply) => match reply.body().deserialize::<u32>() {
                            Ok(cookie) => {
                                tracing::info!("{dest}: gesperrt");
                                self.cookies.push((i, cookie));
                            }
                            Err(e) => tracing::debug!("{dest}: unerwartete Antwort: {e}"),
                        },
                        Err(e) => tracing::debug!("{dest} nicht verfügbar: {e}"),
                    }
                }
                if self.cookies.is_empty() {
                    tracing::warn!("Bildschirmschoner ließ sich nicht sperren");
                }
            } else {
                let cookies = std::mem::take(&mut self.cookies);
                let Some(conn) = self.conn.as_ref() else {
                    return;
                };
                for (i, cookie) in cookies {
                    let (dest, path, iface) = SERVICES[i];
                    match conn.call_method(Some(dest), path, Some(iface), "UnInhibit", &(cookie,)) {
                        Ok(_) => tracing::info!("{dest}: freigegeben"),
                        Err(e) => tracing::debug!("{dest}: Freigabe fehlgeschlagen: {e}"),
                    }
                }
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub struct Inhibitor;

    impl Inhibitor {
        pub fn new() -> Self {
            Inhibitor
        }

        pub fn set(&mut self, _on: bool) {}
    }
}
