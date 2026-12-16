//! Wiedergabe: Stream-URL holen, mpv steuern, Fortschritt an den Server melden.

use std::rc::Rc;
use std::time::Duration;

use jf_api::models::{BaseItemDto, BaseItemKind, PlaybackReport};
use jr_player::{PlayerEvent, TrackKind};
use slint::ComponentHandle;

use crate::state::{AppState, PlaybackSession, run_ui};
use crate::{AppWindow, Page, browse, util};

/// Wie lange die Bedienelemente ohne Mausbewegung sichtbar bleiben.
const CONTROLS_TIMEOUT: Duration = Duration::from_secs(3);
/// Abstand der Fortschrittsmeldungen an den Server.
const PROGRESS_INTERVAL: Duration = Duration::from_secs(10);

fn titles(item: &BaseItemDto) -> (String, String) {
    match item.kind {
        BaseItemKind::Episode => {
            let code = match (item.parent_index_number, item.index_number) {
                (Some(s), Some(e)) => format!("Staffel {s}, Folge {e} · "),
                _ => String::new(),
            };
            (
                item.series_name
                    .clone()
                    .unwrap_or_else(|| item.name.clone()),
                format!("{code}{}", item.name),
            )
        }
        _ => (
            item.name.clone(),
            item.production_year
                .map(|y| y.to_string())
                .unwrap_or_default(),
        ),
    }
}

fn report(session: &PlaybackSession) -> PlaybackReport {
    PlaybackReport {
        item_id: session.item.id.clone(),
        media_source_id: session.media_source_id.clone(),
        play_session_id: session.play_session_id.clone(),
        position_ticks: Some(jf_api::seconds_to_ticks(session.position)),
        is_paused: session.paused,
        can_seek: true,
        play_method: session.method,
        ..Default::default()
    }
}

/// Startet die Wiedergabe eines Eintrags.
pub fn play(state: &Rc<AppState>, ui: &AppWindow, item: BaseItemDto, queue: Vec<BaseItemDto>) {
    let Some(client) = state.client() else { return };
    let Some(player) = state.player.clone() else {
        ui.set_player_error("libmpv konnte nicht geladen werden.".into());
        return;
    };

    let resume = item
        .user_data
        .as_ref()
        .filter(|d| !d.played && d.playback_position_ticks > 0)
        .map(|d| d.playback_position_ticks);

    let (title, subtitle) = titles(&item);
    ui.set_player_title(title.into());
    ui.set_player_subtitle(subtitle.into());
    ui.set_player_error("".into());
    ui.set_player_position(0.0);
    ui.set_player_position_text("0:00".into());
    let duration = item
        .run_time_ticks
        .map(jf_api::ticks_to_seconds)
        .unwrap_or(0.0);
    ui.set_player_duration(duration as f32);
    ui.set_player_duration_text(util::format_time(duration).into());
    ui.set_player_buffering(true);
    ui.set_player_paused(false);
    ui.set_player_audio_label("".into());
    ui.set_player_subtitle_label("".into());
    ui.set_page(Page::Player);
    state.video_active.set(true);
    show_controls(state, ui);
    ui.window().request_redraw();

    *state.playback.borrow_mut() = Some(PlaybackSession {
        item: item.clone(),
        media_source_id: None,
        play_session_id: None,
        method: None,
        position: resume.map(jf_api::ticks_to_seconds).unwrap_or(0.0),
        duration,
        paused: false,
        started: false,
        queue,
    });

    let item_id = item.id.clone();
    state.rt.spawn(async move {
        let result = async {
            let info = client.playback_info(&item_id, resume).await?;
            let source = info
                .media_sources
                .first()
                .cloned()
                .ok_or_else(|| jf_api::Error::Decode("Keine Medienquelle".into()))?;
            let (url, method) =
                client.stream_url(&item_id, &source, info.play_session_id.as_deref())?;
            let subtitles: Vec<(String, String, String)> = source
                .media_streams
                .iter()
                .filter(|s| s.stream_type == "Subtitle" && s.is_external)
                .filter_map(|s| {
                    let url = client.subtitle_url(s)?;
                    Some((
                        url.to_string(),
                        s.display_title.clone().unwrap_or_default(),
                        s.language.clone().unwrap_or_default(),
                    ))
                })
                .collect();
            Ok::<_, jf_api::Error>((url, method, source.id, info.play_session_id, subtitles))
        }
        .await;
        let auth = client.authorization_header();

        run_ui(move |s, ui| {
            // Wurde inzwischen etwas anderes gestartet oder geschlossen?
            let current = s.playback.borrow().as_ref().map(|p| p.item.id.clone());
            if current.as_deref() != Some(item_id.as_str()) {
                return;
            }
            match result {
                Ok((url, method, source_id, play_session_id, subtitles)) => {
                    tracing::info!("Spiele {item_id} ({method:?})");
                    let start = {
                        let mut pb = s.playback.borrow_mut();
                        let pb = pb.as_mut().unwrap();
                        pb.media_source_id = Some(source_id);
                        pb.play_session_id = play_session_id;
                        pb.method = Some(method);
                        pb.position
                    };
                    let headers = [format!("Authorization: {auth}")];
                    if let Err(e) = player.load(url.as_str(), &headers, start) {
                        ui.set_player_error(e.to_string().into());
                        return;
                    }
                    for (url, title, lang) in subtitles {
                        let _ = player.add_subtitle(&url, &title, &lang);
                    }
                }
                Err(e) => {
                    ui.set_player_buffering(false);
                    ui.set_player_error(e.to_string().into());
                }
            }
        });
    });

    let weak = ui.as_weak();
    state
        .progress_timer
        .start(slint::TimerMode::Repeated, PROGRESS_INTERVAL, move || {
            if weak.upgrade().is_some() {
                report_progress(&crate::state::state());
            }
        });
}

fn report_progress(state: &Rc<AppState>) {
    let (Some(client), Some(report)) = (
        state.client(),
        state
            .playback
            .borrow()
            .as_ref()
            .filter(|p| p.started)
            .map(report),
    ) else {
        return;
    };
    state.rt.spawn(async move {
        if let Err(e) = client.report_playback_progress(&report).await {
            tracing::debug!("Fortschritt nicht gemeldet: {e}");
        }
    });
}

/// Beendet die Wiedergabe und kehrt zur Bibliothek zurück.
pub fn close(state: &Rc<AppState>, ui: &AppWindow) {
    stop_session(state);
    if let Some(player) = &state.player {
        let _ = player.stop();
    }
    leave_player(state, ui);
}

fn stop_session(state: &Rc<AppState>) {
    state.progress_timer.stop();
    let Some(session) = state.playback.borrow_mut().take() else {
        return;
    };
    browse::update_progress(state, &session.item.id, session.position, session.duration);
    if session.started
        && let Some(client) = state.client()
    {
        let report = report(&session);
        state.rt.spawn(async move {
            if let Err(e) = client.report_playback_stopped(&report).await {
                tracing::debug!("Stopp nicht gemeldet: {e}");
            }
        });
    }
}

fn leave_player(state: &Rc<AppState>, ui: &AppWindow) {
    state.video_active.set(false);
    state.hide_controls_timer.stop();
    if ui.get_player_fullscreen() {
        ui.window().set_fullscreen(false);
        ui.set_player_fullscreen(false);
    }
    ui.set_page(Page::Browse);
    state.save_config();
}

/// Zeigt die Bedienelemente und blendet sie nach kurzer Zeit wieder aus.
pub fn show_controls(state: &Rc<AppState>, ui: &AppWindow) {
    ui.set_player_controls_visible(true);
    let weak = ui.as_weak();
    state
        .hide_controls_timer
        .start(slint::TimerMode::SingleShot, CONTROLS_TIMEOUT, move || {
            if let Some(ui) = weak.upgrade()
                && !ui.get_player_paused()
                && ui.get_player_error().is_empty()
            {
                ui.set_player_controls_visible(false);
            }
        });
}

fn update_track_labels(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(player) = &state.player else { return };
    let tracks = player.tracks();
    let label = |kind: TrackKind, none: &str| {
        let of_kind: Vec<_> = tracks.iter().filter(|t| t.kind == kind).collect();
        match of_kind.iter().find(|t| t.selected) {
            Some(t) if of_kind.len() > 1 || kind == TrackKind::Subtitle => t.label(),
            Some(_) => String::new(),
            None if of_kind.is_empty() => String::new(),
            None => none.to_owned(),
        }
    };
    ui.set_player_audio_label(label(TrackKind::Audio, "").into());
    ui.set_player_subtitle_label(label(TrackKind::Subtitle, "Untertitel aus").into());
}

/// Verarbeitet Ereignisse aus mpv (im UI-Thread).
pub fn on_player_event(state: &Rc<AppState>, ui: &AppWindow, event: PlayerEvent) {
    match event {
        PlayerEvent::Position(pos) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.position = pos;
            }
            ui.set_player_position(pos as f32);
            ui.set_player_position_text(util::format_time(pos).into());
        }
        PlayerEvent::Duration(d) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.duration = d;
            }
            ui.set_player_duration(d as f32);
            ui.set_player_duration_text(util::format_time(d).into());
        }
        PlayerEvent::Paused(p) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.paused = p;
            }
            ui.set_player_paused(p);
            show_controls(state, ui);
            report_progress(state);
        }
        PlayerEvent::Buffering(b) => ui.set_player_buffering(b),
        PlayerEvent::Volume(v) => {
            ui.set_player_volume(v as f32);
            state.config.borrow_mut().volume = Some(v);
        }
        PlayerEvent::FileLoaded => {
            ui.set_player_buffering(false);
            update_track_labels(state, ui);
            let report = {
                let mut pb = state.playback.borrow_mut();
                pb.as_mut().map(|pb| {
                    pb.started = true;
                    report(pb)
                })
            };
            if let (Some(client), Some(report)) = (state.client(), report) {
                state.rt.spawn(async move {
                    if let Err(e) = client.report_playback_start(&report).await {
                        tracing::debug!("Start nicht gemeldet: {e}");
                    }
                });
            }
        }
        PlayerEvent::Ended { eof, error } => {
            if state.playback.borrow().is_none() {
                return;
            }
            if let Some(err) = error {
                ui.set_player_buffering(false);
                ui.set_player_error(
                    format!("mpv konnte den Stream nicht abspielen ({err}).").into(),
                );
                ui.set_player_controls_visible(true);
                return;
            }
            if !eof {
                return;
            }
            // Ende erreicht: als gesehen melden und ggf. nächste Folge starten.
            let next = {
                let mut pb = state.playback.borrow_mut();
                let pb = pb.as_mut().unwrap();
                pb.position = pb.duration.max(pb.position);
                (!pb.queue.is_empty()).then(|| {
                    let next = pb.queue.remove(0);
                    (next, std::mem::take(&mut pb.queue))
                })
            };
            stop_session(state);
            match next {
                Some((item, queue)) => play(state, ui, item, queue),
                None => leave_player(state, ui),
            }
        }
    }
}

// --- Bedienung aus der Oberfläche ---

pub fn toggle_pause(state: &Rc<AppState>) {
    if let Some(p) = &state.player {
        let _ = p.toggle_pause();
    }
}

pub fn seek(state: &Rc<AppState>, seconds: f64) {
    if let Some(p) = &state.player {
        let _ = p.seek_absolute(seconds);
    }
}

pub fn seek_relative(state: &Rc<AppState>, seconds: f64) {
    if let Some(p) = &state.player {
        let _ = p.seek_relative(seconds);
    }
}

pub fn set_volume(state: &Rc<AppState>, volume: f64) {
    if let Some(p) = &state.player {
        let _ = p.set_volume(volume);
    }
}

pub fn change_volume(state: &Rc<AppState>, ui: &AppWindow, delta: f64) {
    set_volume(
        state,
        (ui.get_player_volume() as f64 + delta).clamp(0.0, 100.0),
    );
}

pub fn toggle_mute(state: &Rc<AppState>) {
    if let Some(p) = &state.player {
        let _ = p.toggle_mute();
    }
}

pub fn cycle_track(state: &Rc<AppState>, ui: &AppWindow, kind: TrackKind) {
    if let Some(p) = &state.player {
        let _ = p.cycle_track(kind);
    }
    update_track_labels(state, ui);
}

pub fn toggle_fullscreen(ui: &AppWindow) {
    let fs = !ui.get_player_fullscreen();
    ui.window().set_fullscreen(fs);
    ui.set_player_fullscreen(fs);
}
