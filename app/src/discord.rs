//! Discord-Status („Schaut …“) über die lokale Discord-App (IPC).
//!
//! Angezeigt werden nur Titel und Folge, kein Programmname: Den Namen der
//! Aktivität legt die Discord-Anwendung fest, deren ID hier steht.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, ActivityType, StatusDisplayType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

/// Discord Application ID (von Patrick angelegt).
const APPLICATION_ID: &str = "1582820196203364442";
/// Abstand zwischen Verbindungsversuchen, wenn Discord nicht läuft.
const RETRY: Duration = Duration::from_secs(30);

/// Was gerade läuft.
#[derive(Debug, Clone, PartialEq)]
pub struct Presence {
    /// Erste Zeile, z. B. Film- oder Serienname.
    pub details: String,
    /// Zweite Zeile, z. B. „S1:F2 · Die Ankunft“.
    pub state: String,
    /// Position und Länge in Sekunden (für den Fortschrittsbalken).
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
}

enum Command {
    Set(Presence),
    Clear,
    Enable(bool),
}

/// Schickt Statusänderungen an einen eigenen Thread, damit die Oberfläche
/// nie auf Discord wartet.
pub struct Discord {
    tx: Sender<Command>,
}

impl Discord {
    pub fn start(enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || run(rx, enabled));
        Self { tx }
    }

    pub fn set(&self, presence: Presence) {
        let _ = self.tx.send(Command::Set(presence));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(Command::Clear);
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(Command::Enable(enabled));
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Discord verlangt 2 bis 128 Zeichen je Zeile.
fn fit(text: &str) -> String {
    let mut t: String = text.chars().take(128).collect();
    while t.chars().count() < 2 {
        t.push(' ');
    }
    t
}

fn send(
    client: &mut DiscordIpcClient,
    p: &Presence,
) -> Result<(), discord_rich_presence::error::Error> {
    let details = fit(&p.details);
    let state = fit(&p.state);
    let mut activity = Activity::new()
        .activity_type(ActivityType::Watching)
        .status_display_type(StatusDisplayType::Details)
        .details(details.as_str());
    let state = if p.paused {
        fit(&format!("{} (pausiert)", p.state.trim()))
    } else {
        state
    };
    activity = activity.state(state.as_str());
    if !p.paused && p.duration > 0.0 {
        let start = now_ms() - (p.position * 1000.0) as i64;
        let end = start + (p.duration * 1000.0) as i64;
        activity = activity.timestamps(Timestamps::new().start(start).end(end));
    }
    client.set_activity(activity)
}

fn run(rx: Receiver<Command>, mut enabled: bool) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut current: Option<Presence> = None;
    let mut last_try: Option<std::time::Instant> = None;
    loop {
        // Auf Befehle warten; regelmäßig aufwachen, um neu zu verbinden.
        let cmd = rx.recv_timeout(RETRY);
        let timed_out = cmd.is_err();
        match cmd {
            Ok(Command::Set(p)) => current = Some(p),
            Ok(Command::Clear) => current = None,
            Ok(Command::Enable(e)) => enabled = e,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // Weitere schnell folgende Befehle zusammenfassen.
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Command::Set(p) => current = Some(p),
                Command::Clear => current = None,
                Command::Enable(e) => enabled = e,
            }
        }

        let wanted = current.as_ref().filter(|_| enabled);
        if wanted.is_none() {
            if let Some(mut c) = client.take() {
                let _ = c.clear_activity();
                let _ = c.close();
            }
            continue;
        }
        if client.is_none() {
            if last_try.is_some_and(|t| t.elapsed() < RETRY) && timed_out {
                continue;
            }
            last_try = Some(std::time::Instant::now());
            let mut c = DiscordIpcClient::new(APPLICATION_ID);
            match c.connect() {
                Ok(()) => {
                    tracing::info!("Mit Discord verbunden");
                    client = Some(c);
                }
                Err(e) => {
                    tracing::debug!("Discord nicht erreichbar: {e}");
                    continue;
                }
            }
        }
        if let (Some(c), Some(p)) = (client.as_mut(), wanted)
            && let Err(e) = send(c, p)
        {
            tracing::debug!("Discord-Status nicht gesetzt: {e}");
            let _ = c.close();
            client = None;
        }
    }
    if let Some(mut c) = client {
        let _ = c.clear_activity();
        let _ = c.close();
    }
}
