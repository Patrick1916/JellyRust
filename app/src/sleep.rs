//! Ausschalt-Timer: fährt den Rechner nach 15, 30, 60 oder 120 Minuten oder
//! nach der laufenden Folge herunter.
//!
//! Vor dem Herunterfahren hält die Wiedergabe an und eine Rückfrage zählt
//! eine Minute herunter; „Abbrechen“ stoppt alles. Der Timer lässt sich
//! jederzeit im Player oder in der Seitenleiste abbrechen.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::state::AppState;
use crate::{AppWindow, SleepState};

/// So lange zählt die Rückfrage herunter.
const CONFIRM_SECONDS: i32 = 60;

#[derive(Default)]
struct Sleep {
    /// Zeitpunkt, an dem die Rückfrage erscheint.
    deadline: Option<Instant>,
    /// Statt einer Zeit: nach der laufenden Folge.
    after_episode: bool,
    /// Rückfrage offen: verbleibende Sekunden.
    confirm_left: Option<i32>,
    ticker: Option<slint::Timer>,
}

thread_local! {
    static SLEEP: RefCell<Sleep> = RefCell::new(Sleep::default());
}

/// Auswahl im Menü: 0 = aus, -1 = nach dieser Folge, sonst Minuten.
pub fn choose(ui: &AppWindow, choice: i32) {
    if choice == 0 {
        cancel(ui);
        return;
    }
    SLEEP.with_borrow_mut(|s| {
        s.confirm_left = None;
        s.after_episode = choice < 0;
        s.deadline = (choice > 0).then(|| Instant::now() + Duration::from_secs(choice as u64 * 60));
    });
    ui.global::<SleepState>().set_choice(choice);
    start_ticker(ui);
    refresh(ui);
}

pub fn cancel(ui: &AppWindow) {
    SLEEP.with_borrow_mut(|s| *s = Sleep::default());
    let s = ui.global::<SleepState>();
    s.set_choice(0);
    s.set_label("".into());
    s.set_short_label("".into());
    s.set_confirm_open(false);
}

/// Läuft „nach dieser Folge“ (und die Rückfrage ist noch nicht offen)?
pub fn after_episode_pending() -> bool {
    SLEEP.with_borrow(|s| s.after_episode && s.confirm_left.is_none())
}

/// Die Folge ist zu Ende. `true`, wenn der Timer „nach dieser Folge“ jetzt
/// übernimmt (dann keine nächste Folge starten).
pub fn episode_ended(ui: &AppWindow) -> bool {
    let after = after_episode_pending();
    if after {
        begin_confirm(ui);
    }
    after
}

fn start_ticker(ui: &AppWindow) {
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(1),
        move || {
            if let Some(ui) = weak.upgrade() {
                tick(&ui);
            }
        },
    );
    SLEEP.with_borrow_mut(|s| s.ticker = Some(timer));
}

fn tick(ui: &AppWindow) {
    enum Step {
        Wait,
        Confirm,
        Countdown(i32),
        Shutdown,
    }
    let step = SLEEP.with_borrow_mut(|s| match (s.confirm_left, s.deadline) {
        (Some(left), _) if left <= 1 => Step::Shutdown,
        (Some(left), _) => {
            s.confirm_left = Some(left - 1);
            Step::Countdown(left - 1)
        }
        (None, Some(at)) if Instant::now() >= at => Step::Confirm,
        _ => Step::Wait,
    });
    match step {
        Step::Wait => refresh(ui),
        Step::Confirm => begin_confirm(ui),
        Step::Countdown(left) => ui.global::<SleepState>().set_confirm_seconds(left),
        Step::Shutdown => shutdown_now(&crate::state::state(), ui),
    }
}

/// Timer abgelaufen: Wiedergabe anhalten und eine Minute lang nachfragen.
fn begin_confirm(ui: &AppWindow) {
    SLEEP.with_borrow_mut(|s| {
        s.deadline = None;
        s.after_episode = false;
        s.confirm_left = Some(CONFIRM_SECONDS);
    });
    if let Some(player) = &crate::state::state().player {
        let _ = player.set_pause(true);
    }
    let s = ui.global::<SleepState>();
    s.set_confirm_seconds(CONFIRM_SECONDS);
    s.set_confirm_open(true);
    s.set_label("Gleich wird ausgeschaltet".into());
    s.set_short_label("".into());
    if SLEEP.with_borrow(|s| s.ticker.is_none()) {
        start_ticker(ui);
    }
}

/// Text in Seitenleiste und Player-Knopf.
fn refresh(ui: &AppWindow) {
    let (label, short) = SLEEP.with_borrow(|s| labels(s.deadline, s.after_episode, Instant::now()));
    let s = ui.global::<SleepState>();
    if s.get_label() != label.as_str() {
        s.set_label(label.into());
        s.set_short_label(short.into());
    }
}

fn labels(deadline: Option<Instant>, after_episode: bool, now: Instant) -> (String, String) {
    if after_episode {
        return ("PC aus am Titelende".into(), "Ende".into());
    }
    match deadline {
        Some(at) => {
            let secs = at.saturating_duration_since(now).as_secs();
            let minutes = secs.div_ceil(60).max(1);
            (
                format!("PC aus in {minutes} Min."),
                format!("{minutes} Min."),
            )
        }
        None => (String::new(), String::new()),
    }
}

/// Wiedergabe sauber beenden (Fortschritt melden) und herunterfahren.
pub fn shutdown_now(state: &Rc<AppState>, ui: &AppWindow) {
    cancel(ui);
    crate::playback::close(state, ui);
    tracing::info!("Ausschalt-Timer: Rechner wird heruntergefahren");
    // Kurz warten, damit die Abmeldung der Wiedergabe beim Server ankommt.
    slint::Timer::single_shot(Duration::from_millis(1500), || {
        if let Err(e) = power_off() {
            tracing::warn!("Herunterfahren fehlgeschlagen: {e}");
            if let Some(ui) = crate::state::state().ui.upgrade() {
                ui.global::<SleepState>()
                    .set_label(format!("Herunterfahren fehlgeschlagen: {e}").into());
            }
        }
    });
}

fn power_off() -> std::io::Result<()> {
    use std::process::Command;
    // Zum Testen: eigener Befehl statt echtem Herunterfahren.
    if let Some(cmd) = std::env::var_os("JELLYRUST_SHUTDOWN_CMD") {
        return Command::new(cmd).spawn().map(|_| ());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("shutdown")
            .args(["/s", "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    {
        // systemd (fast alle Distributionen, auch CachyOS); sonst logind direkt.
        let ok = |mut c: Command| c.status().map(|s| s.success()).unwrap_or(false);
        let mut systemctl = Command::new("systemctl");
        systemctl.arg("poweroff");
        if ok(systemctl) {
            return Ok(());
        }
        let mut loginctl = Command::new("loginctl");
        loginctl.arg("poweroff");
        if ok(loginctl) {
            return Ok(());
        }
        Err(std::io::Error::other(
            "weder „systemctl poweroff“ noch „loginctl poweroff“ hat geklappt",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_up_minutes() {
        let now = Instant::now();
        let at = |s: u64| Some(now + Duration::from_secs(s));
        assert_eq!(labels(at(23 * 60), false, now).0, "PC aus in 23 Min.");
        assert_eq!(labels(at(22 * 60 + 1), false, now).1, "23 Min.");
        assert_eq!(labels(at(5), false, now).1, "1 Min.");
        assert_eq!(labels(None, true, now).0, "PC aus am Titelende");
        assert_eq!(labels(None, false, now).0, "");
    }
}
