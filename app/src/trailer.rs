//! Trailer im Hintergrund des Titelbilds auf der Startseite.
//!
//! Ein paar Sekunden nach dem Öffnen der Startseite läuft der Trailer des
//! Titelbilds stumm über dem Hintergrundbild. Quellen: Trailer-Dateien auf
//! dem Server (z. B. vom Plugin „Trailers“ oder `*-trailer.mkv`) und, wenn
//! yt-dlp installiert ist, die YouTube-Trailer aus den Metadaten.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use jf_api::models::BaseItemDto;
use jr_player::PlayerEvent;
use slint::ComponentHandle;

use crate::state::{AppState, Route, run_ui};
use crate::{AppWindow, HomeState, Page, PlayerState};

/// Wartezeit, bevor der Trailer startet.
const DELAY: Duration = Duration::from_secs(4);
/// Größe der Video-Textur.
const SIZE: (u32, u32) = (960, 540);

/// Laufender Trailer.
pub struct Trailer {
    item_id: String,
    /// Stummschaltung vor dem Trailer, wird danach wiederhergestellt.
    was_muted: bool,
}

/// Ist yt-dlp verfügbar (im PATH oder neben der App)? Nur dann gehen
/// YouTube-Trailer.
fn ytdl_available() -> bool {
    ytdl_path().is_some()
}

/// Pfad zu yt-dlp (im PATH oder von den Installern neben die App gelegt).
fn ytdl_path() -> Option<&'static PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let names: &[&str] = if cfg!(windows) {
                &["yt-dlp.exe"]
            } else {
                &["yt-dlp"]
            };
            let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default();
            if let Some(dir) = std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(PathBuf::from))
            {
                dirs.push(dir);
            }
            let found = dirs
                .iter()
                .flat_map(|d| names.iter().map(move |n| d.join(n)))
                .find(|p| p.is_file());
            match &found {
                Some(p) => {
                    tracing::info!("yt-dlp gefunden ({}): YouTube-Trailer möglich", p.display())
                }
                None => tracing::info!("yt-dlp nicht gefunden: nur Trailer-Dateien vom Server"),
            }
            found
        })
        .as_ref()
}

fn is_youtube(url: &str) -> bool {
    url.contains("youtube.com/") || url.contains("youtu.be/")
}

/// Plant den Trailer für das aktuelle Titelbild.
pub fn schedule(state: &Rc<AppState>, ui: &AppWindow, item: &BaseItemDto) {
    let same = state
        .trailer
        .borrow()
        .as_ref()
        .is_some_and(|t| t.item_id == item.id);
    if same {
        return;
    }
    stop(state, ui);
    // Jeder Trailer läuft pro Sitzung nur einmal von selbst.
    if state.player.is_none()
        || state.playback.borrow().is_some()
        || state.trailer_seen.borrow().contains(&item.id)
    {
        return;
    }
    let hero_id = item.id.clone();
    // Bei Folgen den Trailer der Serie nehmen.
    let source_id = item.series_id.clone().unwrap_or_else(|| item.id.clone());
    state
        .trailer_timer
        .start(slint::TimerMode::SingleShot, DELAY, move || {
            let s = crate::state::state();
            if let Some(ui) = s.ui.upgrade() {
                find_and_play(&s, &ui, hero_id.clone(), source_id.clone());
            }
        });
}

fn on_home(state: &AppState, ui: &AppWindow) -> bool {
    ui.get_page() == Page::Main
        && state.current_route() == Some(Route::Home)
        && state.playback.borrow().is_none()
}

fn find_and_play(state: &Rc<AppState>, ui: &AppWindow, item_id: String, source_id: String) {
    if !on_home(state, ui) {
        return;
    }
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let source = async {
            let item = client.item(&source_id).await.ok()?;
            if item.local_trailer_count.unwrap_or(0) > 0
                && let Ok(trailers) = client.local_trailers(&source_id).await
                && let Some(t) = trailers.first()
            {
                return Some((client.static_stream_url(&t.id).to_string(), false));
            }
            if ytdl_available() {
                return item
                    .remote_trailers
                    .iter()
                    .find(|t| is_youtube(&t.url))
                    .map(|t| (t.url.clone(), true));
            }
            None
        }
        .await;
        let auth = client.authorization_header();
        run_ui(move |s, ui| {
            let Some((url, remote)) = source else {
                return;
            };
            let hero_now = s.home.borrow().hero.as_ref().map(|h| h.id.clone());
            if !on_home(s, ui) || hero_now.as_deref() != Some(item_id.as_str()) {
                return;
            }
            let Some(player) = s.player.clone() else {
                return;
            };
            let was_muted = player.is_muted();
            let _ = player.set_mute(true);
            let _ = player.set_ytdl(remote);
            if remote && let Some(path) = ytdl_path() {
                let _ = player.set_ytdl_path(&path.to_string_lossy());
            }
            // Für YouTube keinen Jellyfin-Zugang mitschicken.
            let headers = if remote {
                Vec::new()
            } else {
                vec![format!("Authorization: {auth}")]
            };
            if let Err(e) = player.load(&url, &headers, 0.0) {
                tracing::debug!("Trailer nicht gestartet: {e}");
                let _ = player.set_mute(was_muted);
                return;
            }
            tracing::info!("Trailer für {source_id}");
            s.trailer_seen.borrow_mut().insert(item_id.clone());
            *s.trailer.borrow_mut() = Some(Trailer { item_id, was_muted });
            s.video_texture.set(Some(SIZE));
            let h = ui.global::<HomeState>();
            h.set_trailer_muted(true);
            h.set_trailer_visible(false);
        });
    });
}

/// Ist gerade ein Trailer aktiv (statt einer normalen Wiedergabe)?
pub fn active(state: &AppState) -> bool {
    state.trailer.borrow().is_some() && state.playback.borrow().is_none()
}

/// mpv-Ereignisse während des Trailers.
pub fn on_player_event(state: &Rc<AppState>, ui: &AppWindow, event: PlayerEvent) {
    let h = ui.global::<HomeState>();
    match event {
        PlayerEvent::Restarted => h.set_trailer_visible(true),
        PlayerEvent::Muted(m) => h.set_trailer_muted(m),
        PlayerEvent::Ended { .. } => {
            // Trailer zu Ende (oder Fehler): wieder das Standbild.
            finish(state, ui, false);
        }
        _ => {}
    }
}

pub fn toggle_sound(state: &Rc<AppState>) {
    if active(state)
        && let Some(p) = &state.player
    {
        let _ = p.toggle_mute();
    }
}

/// Beendet den Trailer, z. B. beim Verlassen der Startseite oder vor einer
/// Wiedergabe.
pub fn stop(state: &Rc<AppState>, ui: &AppWindow) {
    state.trailer_timer.stop();
    finish(state, ui, true);
}

fn finish(state: &Rc<AppState>, ui: &AppWindow, stop_player: bool) {
    let Some(trailer) = state.trailer.borrow_mut().take() else {
        return;
    };
    if let Some(p) = &state.player {
        if stop_player && state.playback.borrow().is_none() {
            let _ = p.stop();
        }
        let _ = p.set_mute(trailer.was_muted);
        let _ = p.set_ytdl(false);
    }
    if !ui.global::<PlayerState>().get_mini() {
        state.video_texture.set(None);
    }
    ui.global::<HomeState>().set_trailer_visible(false);
}
