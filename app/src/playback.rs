//! Wiedergabe: Stream-URL holen, mpv steuern, Fortschritt an den Server melden.

use std::rc::Rc;
use std::time::Duration;

use jf_api::models::{
    BaseItemDto, BaseItemKind, MediaSegment, MediaSegmentType, PlayMethod, PlaybackReport,
};
use jr_player::{PlayerEvent, TrackKind};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::{AppState, PlaybackSession, run_ui};
use crate::{AppWindow, Page, PlayerState, TrackItem, cards, nav, util};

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

fn next_title(item: &BaseItemDto) -> String {
    let code = cards::episode_code(item);
    if code.is_empty() {
        item.name.clone()
    } else {
        format!("{code} · {}", item.name)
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

fn update_next(state: &AppState, ui: &AppWindow) {
    let p = ui.global::<PlayerState>();
    let next = state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| pb.queue.first().map(next_title));
    p.set_has_next(next.is_some());
    p.set_next_title(next.unwrap_or_default().into());
}

/// Spielt eine Serie ab der nächsten ungesehenen (oder angefangenen) Folge.
pub fn play_series(state: &Rc<AppState>, _ui: &AppWindow, series_id: &str) {
    let Some(client) = state.client() else { return };
    let series_id = series_id.to_owned();
    state.rt.spawn(async move {
        let result = client.episodes(&series_id).await;
        run_ui(move |s, ui| match result {
            Ok(r) => {
                let episodes = r.items;
                let start = episodes
                    .iter()
                    .position(|e| !e.user_data.as_ref().is_some_and(|d| d.played))
                    .unwrap_or(0);
                if let Some(first) = episodes.get(start).cloned() {
                    let queue = episodes[start + 1..].to_vec();
                    play(s, ui, first, Some(queue), false);
                }
            }
            Err(e) => tracing::warn!("Folgen der Serie nicht geladen: {e}"),
        });
    });
}

/// Ergebnis von PlaybackInfo: alles, was zum Starten nötig ist.
#[derive(Clone)]
pub struct Prepared {
    pub item_id: String,
    pub resume: Option<i64>,
    pub url: String,
    pub method: PlayMethod,
    pub source_id: String,
    pub play_session_id: Option<String>,
    /// Externe Untertitel: (URL, Titel, Sprache).
    pub subtitles: Vec<(String, String, String)>,
    pub at: std::time::Instant,
}

/// Wie lange eine vorbereitete Wiedergabe gültig bleibt.
const PREFETCH_MAX_AGE: Duration = Duration::from_secs(15 * 60);
/// Wann nach dem Start die nächste Folge vorbereitet wird.
const PREFETCH_DELAY: Duration = Duration::from_secs(15);
/// So viel vom Anfang der nächsten Folge wird vorab gelesen.
const WARM_UP_BYTES: u64 = 16 * 1024 * 1024;

fn resume_ticks(item: &BaseItemDto, from_start: bool) -> Option<i64> {
    if from_start {
        return None;
    }
    item.user_data
        .as_ref()
        .filter(|d| !d.played && d.playback_position_ticks > 0)
        .map(|d| d.playback_position_ticks)
}

/// Fragt den Server nach Quelle, Stream-URL und Untertiteln.
async fn prepare(
    client: &jf_api::Client,
    item_id: &str,
    resume: Option<i64>,
) -> Result<Prepared, jf_api::Error> {
    let t = std::time::Instant::now();
    let info = client.playback_info(item_id, resume).await?;
    tracing::info!("PlaybackInfo nach {} ms", t.elapsed().as_millis());
    let source = info
        .media_sources
        .first()
        .cloned()
        .ok_or_else(|| jf_api::Error::Decode("Keine Medienquelle".into()))?;
    let (url, method) = client.stream_url(item_id, &source, info.play_session_id.as_deref())?;
    let subtitles = source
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
    Ok(Prepared {
        item_id: item_id.to_string(),
        resume,
        url: url.to_string(),
        method,
        source_id: source.id,
        play_session_id: info.play_session_id,
        subtitles,
        at: std::time::Instant::now(),
    })
}

/// Bereitet kurz nach dem Start die nächste Folge vor: PlaybackInfo holen und
/// bei Direct Play den Anfang der Datei lesen (weckt z. B. schlafende
/// Festplatten im NAS). „Nächste Folge“ startet dann ohne Wartezeit.
fn schedule_prefetch(state: &Rc<AppState>) {
    state
        .prefetch_timer
        .start(slint::TimerMode::SingleShot, PREFETCH_DELAY, || {
            prefetch_next(&crate::state::state());
        });
}

fn prefetch_next(state: &Rc<AppState>) {
    let Some(next) = state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| pb.queue.first().cloned())
    else {
        return;
    };
    if state
        .prefetched
        .borrow()
        .as_ref()
        .is_some_and(|p| p.item_id == next.id)
    {
        return;
    }
    let Some(client) = state.client() else { return };
    let resume = resume_ticks(&next, false);
    state.rt.spawn(async move {
        let t = std::time::Instant::now();
        let prepared = match prepare(&client, &next.id, resume).await {
            Ok(p) => p,
            Err(e) => {
                tracing::debug!("Nächste Folge nicht vorbereitet: {e}");
                return;
            }
        };
        if prepared.method != PlayMethod::Transcode
            && let Ok(url) = prepared.url.parse()
        {
            match client.warm_up(url, WARM_UP_BYTES).await {
                Ok(n) => tracing::info!(
                    "Nächste Folge vorbereitet: {:.1} MB in {} ms gelesen",
                    n as f64 / 1_000_000.0,
                    t.elapsed().as_millis()
                ),
                Err(e) => tracing::debug!("Vorab-Lesen fehlgeschlagen: {e}"),
            }
        }
        run_ui(move |s, _ui| {
            let still_next = s
                .playback
                .borrow()
                .as_ref()
                .and_then(|pb| pb.queue.first().map(|n| n.id == prepared.item_id))
                .unwrap_or(false);
            if still_next {
                *s.prefetched.borrow_mut() = Some(prepared);
            }
        });
    });
}

/// Startet die Wiedergabe. `queue` sind die danach folgenden Einträge; bei
/// `None` werden für Folgen die nächsten Folgen der Serie geladen.
pub fn play(
    state: &Rc<AppState>,
    ui: &AppWindow,
    item: BaseItemDto,
    queue: Option<Vec<BaseItemDto>>,
    from_start: bool,
) {
    let Some(client) = state.client() else { return };
    // In einer SyncPlay-Gruppe startet der Server die Wiedergabe für alle.
    if !crate::syncplay::applying() && crate::syncplay::in_group(state) {
        let start = resume_ticks(&item, from_start)
            .map(jf_api::ticks_to_seconds)
            .unwrap_or(0.0);
        crate::syncplay::request_play(state, ui, &item, queue.as_deref().unwrap_or(&[]), start);
        return;
    }
    crate::trailer::stop(state, ui);
    let p = ui.global::<PlayerState>();
    let Some(player) = state.player.clone() else {
        p.set_error("libmpv konnte nicht geladen werden.".into());
        ui.set_page(Page::Player);
        return;
    };

    let resume = match state.sync_start.take() {
        Some(s) if s > 0.5 => Some(jf_api::seconds_to_ticks(s)),
        Some(_) => None,
        None => resume_ticks(&item, from_start),
    };

    let (title, subtitle) = titles(&item);
    p.set_title(title.into());
    p.set_subtitle(subtitle.into());
    p.set_error("".into());
    p.set_position(0.0);
    p.set_position_text("0:00".into());
    let duration = cards::runtime_seconds(&item).unwrap_or(0.0);
    p.set_duration(duration as f32);
    p.set_duration_text(util::format_time(duration).into());
    p.set_buffering(true);
    p.set_paused(false);
    p.set_audio_tracks(ModelRc::new(VecModel::from(Vec::<TrackItem>::new())));
    p.set_subtitle_tracks(ModelRc::new(VecModel::from(Vec::<TrackItem>::new())));
    p.set_mini(false);
    state.video_texture.set(None);
    ui.set_page(Page::Player);
    state.video_active.set(true);
    show_controls(state, ui);
    ui.window().request_redraw();

    let auto_queue = queue.is_none() && item.kind == BaseItemKind::Episode;
    *state.playback.borrow_mut() = Some(PlaybackSession {
        item: item.clone(),
        requested: std::time::Instant::now(),
        pending_subtitles: Vec::new(),
        started_logged: false,
        media_source_id: None,
        play_session_id: None,
        method: None,
        position: resume.map(jf_api::ticks_to_seconds).unwrap_or(0.0),
        duration,
        paused: false,
        started: false,
        queue: queue.unwrap_or_default(),
        segments: Vec::new(),
        trickplay: None,
        chapters: Vec::new(),
        up_next_from: None,
        up_next_dismissed: false,
        speed: 1.0,
    });
    crate::episode_panel::reset(state, ui, &item);
    p.set_up_next(false);
    p.set_end_time_text("".into());
    p.set_skip_label("".into());
    p.set_has_preview(false);
    crate::chapters::clear(ui);
    update_next(state, ui);

    if auto_queue && let Some(series_id) = item.series_id.clone() {
        let client = client.clone();
        let item_id = item.id.clone();
        state.rt.spawn(async move {
            let Ok(r) = client.episodes(&series_id).await else {
                return;
            };
            run_ui(move |s, ui| {
                let following: Vec<BaseItemDto> = r
                    .items
                    .iter()
                    .skip_while(|e| e.id != item_id)
                    .skip(1)
                    .cloned()
                    .collect();
                if let Some(pb) = s.playback.borrow_mut().as_mut()
                    && pb.item.id == item_id
                {
                    pb.queue = following;
                }
                update_next(s, ui);
            });
        });
    }

    let item_id = item.id.clone();
    // Schon vorbereitet (nächste Folge)? Dann entfällt die Rückfrage beim Server.
    let prefetched = state.prefetched.borrow_mut().take().filter(|p| {
        p.item_id == item_id && p.resume == resume && p.at.elapsed() < PREFETCH_MAX_AGE
    });
    state.prefetch_timer.stop();
    state.rt.spawn(async move {
        let result = match prefetched {
            Some(p) => {
                tracing::info!("Nutze vorbereitete Wiedergabe für {item_id}");
                Ok(p)
            }
            None => prepare(&client, &item_id, resume).await,
        };
        let auth = client.authorization_header();

        run_ui(move |s, ui| {
            // Wurde inzwischen etwas anderes gestartet oder geschlossen?
            let current = s.playback.borrow().as_ref().map(|p| p.item.id.clone());
            if current.as_deref() != Some(item_id.as_str()) {
                return;
            }
            let p = ui.global::<PlayerState>();
            match result {
                Ok(Prepared {
                    url,
                    method,
                    source_id,
                    play_session_id,
                    subtitles,
                    ..
                }) => {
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
                    if let Err(e) = player.load(&url, &headers, start) {
                        p.set_error(e.to_string().into());
                        return;
                    }
                    // Gruppe: pausiert laden, der Server startet für alle.
                    if crate::syncplay::in_group(s) {
                        let _ = player.set_pause(true);
                    }
                    // Externe Untertitel erst nach dem Laden anhängen: mpv lädt
                    // sie sofort herunter, das soll den Start nicht bremsen.
                    if let Some(pb) = s.playback.borrow_mut().as_mut() {
                        pb.pending_subtitles = subtitles;
                    }
                    let source_id = s
                        .playback
                        .borrow()
                        .as_ref()
                        .and_then(|pb| pb.media_source_id.clone())
                        .unwrap_or_else(|| item_id.clone());
                    load_segments(s, item_id.clone());
                    crate::chapters::load_details(s, item_id.clone(), source_id);
                }
                Err(e) => {
                    p.set_buffering(false);
                    p.set_error(e.to_string().into());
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

/// Lädt Intro, Abspann usw. für den Überspringen-Knopf.
fn load_segments(state: &Rc<AppState>, item_id: String) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let result = client.media_segments(&item_id).await;
        run_ui(move |s, ui| {
            let segments = match result {
                Ok(list) => list,
                Err(e) => {
                    tracing::debug!("Keine Mediensegmente: {e}");
                    return;
                }
            };
            let position = {
                let mut pb = s.playback.borrow_mut();
                let Some(pb) = pb.as_mut().filter(|pb| pb.item.id == item_id) else {
                    return;
                };
                pb.segments = segments
                    .into_iter()
                    .filter(|seg| seg.end_seconds() - seg.start_seconds() >= 1.0)
                    .filter(|seg| skip_label(seg.kind, false).is_some())
                    .collect();
                pb.position
            };
            update_skip(s, ui, position);
        });
    });
}

/// Beschriftung des Überspringen-Knopfes; `None` für Segmente, die nicht
/// übersprungen werden.
fn skip_label(kind: MediaSegmentType, up_next: bool) -> Option<&'static str> {
    Some(match kind {
        MediaSegmentType::Intro => "Intro überspringen",
        MediaSegmentType::Recap => "Rückblick überspringen",
        MediaSegmentType::Preview => "Vorschau überspringen",
        MediaSegmentType::Commercial => "Werbung überspringen",
        // Mit folgender Folge übernimmt die Karte „Nächste Folge“.
        MediaSegmentType::Outro if up_next => return None,
        MediaSegmentType::Outro => "Abspann überspringen",
        MediaSegmentType::Unknown => return None,
    })
}

/// Das Segment, in dem `position` liegt (kurz vor dessen Ende nicht mehr).
fn current_segment(pb: &PlaybackSession, position: f64) -> Option<&MediaSegment> {
    pb.segments
        .iter()
        .find(|seg| position >= seg.start_seconds() && position < seg.end_seconds() - 0.5)
}

fn update_skip(state: &AppState, ui: &AppWindow, position: f64) {
    let label = state.playback.borrow().as_ref().and_then(|pb| {
        let seg = current_segment(pb, position)?;
        skip_label(seg.kind, !pb.queue.is_empty() && !pb.up_next_dismissed)
    });
    let p = ui.global::<PlayerState>();
    let label = label.unwrap_or_default();
    if p.get_skip_label() != label {
        p.set_skip_label(label.into());
    }
}

/// Überspringt das aktuelle Segment. Beim Abspann mit folgender Folge geht
/// es direkt zur nächsten Folge.
pub fn skip_segment(state: &Rc<AppState>, ui: &AppWindow) {
    let target = {
        let pb = state.playback.borrow();
        let Some(pb) = pb.as_ref() else { return };
        let Some(seg) = current_segment(pb, pb.position) else {
            return;
        };
        let to_end = pb.duration > 0.0 && seg.end_seconds() >= pb.duration - 2.0;
        let next_episode = seg.kind == MediaSegmentType::Outro || to_end;
        if next_episode && !pb.queue.is_empty() {
            None
        } else {
            Some(seg.end_seconds())
        }
    };
    // Den Knopf nicht hier ausblenden: verschwindet er noch im Klick,
    // bekommt die Fläche darunter den Klick (Pause). Die nächste
    // Positionsmeldung blendet ihn aus.
    match target {
        Some(seconds) => seek(state, seconds),
        None => {
            advance(state, ui);
        }
    }
}

/// So lange läuft der Countdown, wenn der Abspann beginnt.
const UP_NEXT_SECONDS: f64 = 10.0;
/// Ohne Abspann-Segment erscheint die Karte so viele Sekunden vor dem Ende.
const UP_NEXT_BEFORE_END: f64 = 20.0;

fn speed_text(speed: f64) -> String {
    if (speed - 1.0).abs() < 0.01 {
        String::new()
    } else {
        format!(
            "{}×",
            format!("{speed:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
        .replace('.', ",")
    }
}

/// „Endet um 21:43“: jetzt plus Restzeit (bei 1,5× entsprechend früher).
fn update_end_time(state: &AppState, ui: &AppWindow) {
    let text = state
        .playback
        .borrow()
        .as_ref()
        .filter(|pb| pb.duration > 0.0)
        .map(|pb| {
            let remaining = (pb.duration - pb.position).max(0.0) / pb.speed.max(0.25);
            let end = chrono::Local::now() + chrono::Duration::seconds(remaining.round() as i64);
            format!("Endet um {}", end.format("%H:%M"))
        })
        .unwrap_or_default();
    let p = ui.global::<PlayerState>();
    if p.get_end_time_text() != text {
        p.set_end_time_text(text.into());
    }
}

/// Karte „Nächste Folge in …“: beim Abspann (Segment vom Server) oder kurz
/// vor dem Ende. Läuft der Countdown ab, startet die nächste Folge.
fn update_up_next(state: &Rc<AppState>, ui: &AppWindow, pos: f64) {
    enum Next {
        Hide,
        Show(i32, Box<BaseItemDto>),
        Advance,
        /// Ausschalt-Timer „nach dieser Folge“: Abspann erreicht.
        Sleep,
    }
    let autoplay = crate::autoplay::enabled(ui);
    let sleep_after = crate::sleep::after_episode_pending();
    let decision = {
        let mut pb = state.playback.borrow_mut();
        let Some(pb) = pb.as_mut() else { return };
        let next = pb.queue.first().cloned();
        match next {
            None => Next::Hide,
            Some(_) if pb.up_next_dismissed => Next::Hide,
            Some(next) => {
                let outro = pb
                    .segments
                    .iter()
                    .find(|seg| seg.kind == MediaSegmentType::Outro)
                    .map(|seg| seg.start_seconds());
                let near_end = pb.duration > 0.0 && pb.duration - pos <= UP_NEXT_BEFORE_END;
                let in_outro = outro.is_some_and(|start| pos >= start);
                // Zurückgespult: Countdown verwerfen.
                if let Some(from) = pb.up_next_from
                    && pos < from - 1.0
                {
                    pb.up_next_from = None;
                }
                if sleep_after {
                    if in_outro { Next::Sleep } else { Next::Hide }
                } else if in_outro || (outro.is_none() && near_end) {
                    let from = *pb.up_next_from.get_or_insert(pos);
                    let left = if in_outro {
                        let by_timer = UP_NEXT_SECONDS - (pos - from);
                        by_timer.min(pb.duration - pos)
                    } else {
                        pb.duration - pos
                    };
                    if left <= 0.0 && autoplay {
                        Next::Advance
                    } else if !autoplay {
                        // Ohne Autoplay: Karte zeigen, aber nicht weiterspringen.
                        Next::Show(0, Box::new(next))
                    } else {
                        Next::Show(left.ceil() as i32, Box::new(next))
                    }
                } else {
                    pb.up_next_from = None;
                    Next::Hide
                }
            }
        }
    };
    let p = ui.global::<PlayerState>();
    match decision {
        Next::Hide => {
            if p.get_up_next() {
                p.set_up_next(false);
            }
        }
        Next::Show(seconds, next) => {
            p.set_up_next_seconds(seconds);
            if !p.get_up_next() || p.get_up_next_title() != next_title(&next).as_str() {
                p.set_up_next_title(next_title(&next).into());
                p.set_up_next_episode(next.kind == BaseItemKind::Episode);
                p.set_up_next_has_image(false);
                if let Some(spec) = crate::images::ImageSpec::wide(&next) {
                    if let Some(blur) = crate::images::placeholder(&next, &spec) {
                        p.set_up_next_image(blur);
                        p.set_up_next_has_image(true);
                    }
                    let id = next.id.clone();
                    crate::images::load(state, spec, None, move |s, image| {
                        let still = s
                            .playback
                            .borrow()
                            .as_ref()
                            .and_then(|pb| pb.queue.first().map(|n| n.id == id))
                            .unwrap_or(false);
                        if let (true, Some(image), Some(ui)) = (still, image, s.ui.upgrade()) {
                            let p = ui.global::<PlayerState>();
                            p.set_up_next_image(image);
                            p.set_up_next_has_image(true);
                        }
                    });
                }
                p.set_up_next(true);
            }
        }
        Next::Sleep => {
            if p.get_up_next() {
                p.set_up_next(false);
            }
            crate::sleep::episode_ended(ui);
        }
        Next::Advance => {
            p.set_up_next(false);
            advance(state, ui);
        }
    }
}

pub fn up_next_play(state: &Rc<AppState>, ui: &AppWindow) {
    ui.global::<PlayerState>().set_up_next(false);
    play_next(state, ui);
}

/// Ist die Datei der aktuellen Sitzung schon geladen?
fn current_loaded(state: &AppState) -> bool {
    state
        .playback
        .borrow()
        .as_ref()
        .is_some_and(|pb| pb.started)
}

pub fn up_next_cancel(state: &Rc<AppState>, ui: &AppWindow) {
    if let Some(pb) = state.playback.borrow_mut().as_mut() {
        pb.up_next_dismissed = true;
    }
    ui.global::<PlayerState>().set_up_next(false);
}

/// Wechselt direkt zu einer anderen Folge (aus der Folgenliste).
pub fn switch_to(state: &Rc<AppState>, ui: &AppWindow, item: BaseItemDto) {
    stop_session(state);
    play(state, ui, item, None, false);
}

pub fn change_speed(state: &Rc<AppState>, delta: f64) {
    let current = state
        .playback
        .borrow()
        .as_ref()
        .map(|pb| pb.speed)
        .unwrap_or(1.0);
    if let Some(p) = &state.player {
        let _ = p.set_speed(((current + delta) * 4.0).round() / 4.0);
    }
}

pub fn set_speed(state: &Rc<AppState>, speed: f64) {
    if let Some(p) = &state.player {
        let _ = p.set_speed(speed);
    }
}

pub fn reset_speed(state: &Rc<AppState>) {
    if let Some(p) = &state.player {
        let _ = p.set_speed(1.0);
    }
}

/// Serie der laufenden Folge (für die gemerkten Spuren).
fn current_series(state: &AppState) -> Option<String> {
    state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| pb.item.series_id.clone())
}

/// Wählt die für diese Serie gemerkten Spuren aus, sofern vorhanden.
fn apply_track_prefs(state: &AppState) {
    let (Some(series), Some(player)) = (current_series(state), &state.player) else {
        return;
    };
    let Some(pref) = state.track_prefs.borrow().get(&series).cloned() else {
        return;
    };
    let tracks = player.tracks();
    if let Some(key) = &pref.audio
        && let Some(id) = crate::track_prefs::find(&tracks, TrackKind::Audio, key)
        && !tracks
            .iter()
            .any(|t| t.kind == TrackKind::Audio && t.id == id && t.selected)
    {
        let _ = player.select_audio(id);
    }
    match &pref.subtitle {
        Some(None) => {
            let _ = player.select_subtitle(None);
        }
        Some(Some(key)) => {
            if let Some(id) = crate::track_prefs::find(&tracks, TrackKind::Subtitle, key)
                && !tracks
                    .iter()
                    .any(|t| t.kind == TrackKind::Subtitle && t.id == id && t.selected)
            {
                let _ = player.select_subtitle(Some(id));
            }
        }
        None => {}
    }
}

/// Merkt sich die gerade gewählte Spur für die Serie.
fn remember_track(state: &AppState, kind: TrackKind, id: Option<i64>) {
    let (Some(series), Some(player)) = (current_series(state), &state.player) else {
        return;
    };
    let tracks = player.tracks();
    let key = id.and_then(|id| {
        tracks
            .iter()
            .find(|t| t.kind == kind && t.id == id)
            .map(crate::track_prefs::TrackKey::of)
    });
    let mut prefs = state.track_prefs.borrow_mut();
    match kind {
        TrackKind::Audio => {
            if let Some(key) = key {
                prefs.set_audio(&series, key);
            }
        }
        TrackKind::Subtitle => prefs.set_subtitle(&series, key),
        TrackKind::Video => {}
    }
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

/// Beendet die Wiedergabe und kehrt zur vorherigen Seite zurück.
pub fn close(state: &Rc<AppState>, ui: &AppWindow) {
    let was_playing = state.playback.borrow().is_some();
    stop_session(state);
    if let Some(player) = &state.player {
        let _ = player.stop();
    }
    if was_playing || ui.get_page() == Page::Player {
        leave_player(state, ui);
    }
}

/// Merkt sich den Fortschritt lokal, damit Karten sofort stimmen.
fn remember_progress(state: &AppState, item_id: &str, position: f64, duration: f64) {
    let fraction = if duration > 0.0 {
        position / duration
    } else {
        0.0
    };
    if fraction <= 0.01 {
        return;
    }
    let played = fraction > 0.9;
    cards::update_user_data(state, item_id, |d| {
        if played {
            d.played = true;
            d.playback_position_ticks = 0;
            d.played_percentage = None;
        } else {
            d.playback_position_ticks = jf_api::seconds_to_ticks(position);
            d.played_percentage = Some(fraction * 100.0);
        }
    });
    for model in cards::all_models(state) {
        cards::update_cards(&model, item_id, |c| {
            if played {
                c.played = true;
                c.progress = 0.0;
            } else {
                c.progress = fraction as f32;
            }
        });
    }
}

/// Aktualisiert den Discord-Status aus der laufenden Wiedergabe.
fn update_discord(state: &AppState) {
    let presence = state.playback.borrow().as_ref().map(|pb| {
        let item = &pb.item;
        let (details, sub) = match item.kind {
            BaseItemKind::Episode => (
                item.series_name
                    .clone()
                    .unwrap_or_else(|| item.name.clone()),
                {
                    let code = cards::episode_code(item);
                    if code.is_empty() {
                        item.name.clone()
                    } else {
                        format!("{code} · {}", item.name)
                    }
                },
            ),
            _ => (
                item.name.clone(),
                item.production_year
                    .map(|y| y.to_string())
                    .unwrap_or_else(|| "Film".into()),
            ),
        };
        crate::discord::Presence {
            details,
            state: sub,
            position: pb.position,
            duration: pb.duration,
            paused: pb.paused,
        }
    });
    match presence {
        Some(p) => state.discord.set(p),
        None => state.discord.clear(),
    }
}

/// Bildschirmschoner und Standby sperren, solange ein Video läuft und nicht
/// pausiert ist.
fn update_awake(state: &AppState) {
    let playing = state
        .playback
        .borrow()
        .as_ref()
        .is_some_and(|pb| pb.started && !pb.paused);
    crate::awake::set(playing);
}

fn stop_session(state: &Rc<AppState>) {
    state.progress_timer.stop();
    crate::awake::set(false);
    state.discord.clear();
    let Some(session) = state.playback.borrow_mut().take() else {
        return;
    };
    remember_progress(state, &session.item.id, session.position, session.duration);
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

/// Größe des Mini-Players in logischen Pixeln (wie in app.slint).
const MINI_SIZE: (f32, f32) = (400.0, 225.0);

/// Verkleinert den Player in die Ecke; die Wiedergabe läuft weiter.
pub fn minimize(state: &Rc<AppState>, ui: &AppWindow) {
    if state.playback.borrow().is_none() {
        return;
    }
    let p = ui.global::<PlayerState>();
    if p.get_fullscreen() {
        ui.window().set_fullscreen(false);
        p.set_fullscreen(false);
    }
    let scale = ui.window().scale_factor();
    state.video_active.set(false);
    state.video_texture.set(Some((
        (MINI_SIZE.0 * scale).round() as u32,
        (MINI_SIZE.1 * scale).round() as u32,
    )));
    state.hide_controls_timer.stop();
    p.set_up_next(false);
    p.set_mini(true);
    ui.set_page(Page::Main);
    ui.window().request_redraw();
}

/// Holt den Mini-Player zurück ins volle Fenster.
pub fn expand(state: &Rc<AppState>, ui: &AppWindow) {
    state.video_texture.set(None);
    ui.global::<PlayerState>().set_mini(false);
    ui.set_page(Page::Player);
    state.video_active.set(true);
    show_controls(state, ui);
    ui.window().request_redraw();
}

fn leave_player(state: &Rc<AppState>, ui: &AppWindow) {
    state.video_active.set(false);
    state.video_texture.set(None);
    ui.global::<PlayerState>().set_mini(false);
    state.hide_controls_timer.stop();
    let p = ui.global::<PlayerState>();
    if p.get_fullscreen() {
        ui.window().set_fullscreen(false);
        p.set_fullscreen(false);
    }
    ui.set_page(Page::Main);
    state.save_config();
    // Der Server braucht einen Moment, bis der Stopp verbucht ist.
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(600), move || {
        if let Some(ui) = weak.upgrade() {
            let s = crate::state::state();
            if ui.get_page() == Page::Main {
                nav::refresh_current(&s, &ui);
            }
        }
    });
}

/// Zeigt die Bedienelemente und blendet sie nach kurzer Zeit wieder aus.
pub fn show_controls(state: &Rc<AppState>, ui: &AppWindow) {
    ui.global::<PlayerState>().set_controls_visible(true);
    let weak = ui.as_weak();
    state
        .hide_controls_timer
        .start(slint::TimerMode::SingleShot, CONTROLS_TIMEOUT, move || {
            if let Some(ui) = weak.upgrade() {
                let p = ui.global::<PlayerState>();
                if !p.get_paused() && p.get_error().is_empty() {
                    p.set_controls_visible(false);
                }
            }
        });
}

fn track_items(tracks: &[jr_player::Track], kind: TrackKind) -> Vec<TrackItem> {
    tracks
        .iter()
        .filter(|t| t.kind == kind)
        .map(|t| TrackItem {
            id: t.id as i32,
            label: t.label().into(),
            selected: t.selected,
        })
        .collect()
}

fn update_tracks(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(player) = &state.player else { return };
    let tracks = player.tracks();
    let p = ui.global::<PlayerState>();
    p.set_audio_tracks(ModelRc::new(VecModel::from(track_items(
        &tracks,
        TrackKind::Audio,
    ))));
    let subtitles = track_items(&tracks, TrackKind::Subtitle);
    p.set_subtitles_off(!subtitles.iter().any(|t| t.selected));
    p.set_subtitle_tracks(ModelRc::new(VecModel::from(subtitles)));
}

/// Markiert die gewählte Spur sofort (mpv meldet die Änderung erst später).
fn mark_selected(ui: &AppWindow, kind: TrackKind, id: Option<i32>) {
    let p = ui.global::<PlayerState>();
    let model = match kind {
        TrackKind::Audio => p.get_audio_tracks(),
        _ => p.get_subtitle_tracks(),
    };
    let items: Vec<TrackItem> = slint::Model::iter(&model)
        .map(|mut t| {
            t.selected = Some(t.id) == id;
            t
        })
        .collect();
    if kind == TrackKind::Subtitle {
        p.set_subtitles_off(id.is_none());
    }
    let model = ModelRc::new(VecModel::from(items));
    match kind {
        TrackKind::Audio => p.set_audio_tracks(model),
        _ => p.set_subtitle_tracks(model),
    }
}

/// Verarbeitet Ereignisse aus mpv (im UI-Thread).
pub fn on_player_event(state: &Rc<AppState>, ui: &AppWindow, event: PlayerEvent) {
    if crate::trailer::active(state) {
        crate::trailer::on_player_event(state, ui, event);
        return;
    }
    let p = ui.global::<PlayerState>();
    match event {
        PlayerEvent::Position(pos) => {
            // Bis die neue Datei geladen ist, kommen noch Positionen der
            // vorigen. Die würden sonst z. B. den Countdown der neuen Folge
            // sofort ablaufen lassen und eine Folge überspringen.
            if !current_loaded(state) {
                return;
            }
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.position = pos;
            }
            p.set_position(pos as f32);
            p.set_position_text(util::format_time(pos).into());
            update_skip(state, ui, pos);
            crate::chapters::update_current(state, ui, pos);
            update_end_time(state, ui);
            update_up_next(state, ui, pos);
            update_awake(state);
        }
        PlayerEvent::Speed(speed) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.speed = speed;
            }
            p.set_speed(speed as f32);
            p.set_speed_text(speed_text(speed).into());
            update_end_time(state, ui);
        }
        PlayerEvent::Restarted => {
            p.set_buffering(false);
            // Nach Start und jedem Spulen: Fortschritt in Discord neu setzen.
            update_discord(state);
            crate::syncplay::on_restarted(state);
            if let Some(pb) = state.playback.borrow_mut().as_mut()
                && !pb.started_logged
            {
                pb.started_logged = true;
                tracing::info!("Erstes Bild nach {} ms", pb.requested.elapsed().as_millis());
            }
        }
        PlayerEvent::Duration(d) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.duration = d;
            }
            p.set_duration(d as f32);
            p.set_duration_text(util::format_time(d).into());
        }
        PlayerEvent::Paused(paused) => {
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.paused = paused;
            }
            p.set_paused(paused);
            update_awake(state);
            update_discord(state);
            show_controls(state, ui);
            report_progress(state);
        }
        PlayerEvent::Buffering(b) => p.set_buffering(b),
        PlayerEvent::Volume(v) => {
            p.set_volume(v as f32);
            state.config.borrow_mut().volume = Some(v);
        }
        PlayerEvent::Muted(m) => p.set_muted(m),
        PlayerEvent::FileLoaded => {
            p.set_buffering(false);
            if state.playback.borrow().is_some() {
                schedule_prefetch(state);
            }
            apply_track_prefs(state);
            update_tracks(state, ui);
            let pending = state.playback.borrow_mut().as_mut().map(|pb| {
                tracing::info!(
                    "Datei geladen nach {} ms",
                    pb.requested.elapsed().as_millis()
                );
                std::mem::take(&mut pb.pending_subtitles)
            });
            if let (Some(subs), Some(player)) = (pending, state.player.clone())
                && !subs.is_empty()
            {
                // sub-add wartet auf den Download, also nicht im UI-Thread.
                std::thread::spawn(move || {
                    for (url, title, lang) in subs {
                        let _ = player.add_subtitle(&url, &title, &lang);
                    }
                    run_ui(|s, ui| {
                        apply_track_prefs(s);
                        update_tracks(s, ui);
                    });
                });
            }
            let report = {
                let mut pb = state.playback.borrow_mut();
                pb.as_mut().map(|pb| {
                    pb.started = true;
                    report(pb)
                })
            };
            update_awake(state);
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
            // Ende der vorigen Datei nach einem Wechsel: nicht weiterspringen.
            if !current_loaded(state) && error.is_none() {
                return;
            }
            if let Some(err) = error {
                crate::awake::set(false);
                p.set_buffering(false);
                p.set_error(format!("mpv konnte den Stream nicht abspielen ({err}).").into());
                p.set_controls_visible(true);
                return;
            }
            if !eof {
                return;
            }
            // Ende erreicht: als gesehen melden und ggf. nächste Folge starten.
            if let Some(pb) = state.playback.borrow_mut().as_mut() {
                pb.position = pb.duration.max(pb.position);
            }
            // Ausschalt-Timer „nach dieser Folge“ oder Autoplay aus: hier Schluss.
            let sleep = crate::sleep::episode_ended(ui);
            if sleep || !crate::autoplay::enabled(ui) || !advance(state, ui) {
                stop_session(state);
                leave_player(state, ui);
            }
        }
    }
}

/// Springt zum nächsten Eintrag der Warteschlange. `false`, wenn es keinen gibt.
fn advance(state: &Rc<AppState>, ui: &AppWindow) -> bool {
    let next = {
        let mut pb = state.playback.borrow_mut();
        pb.as_mut().and_then(|pb| {
            (!pb.queue.is_empty()).then(|| {
                let next = pb.queue.remove(0);
                (next, std::mem::take(&mut pb.queue))
            })
        })
    };
    match next {
        Some(_) if crate::syncplay::in_group(state) && !crate::syncplay::applying() => {
            crate::syncplay::request_next(state, ui)
        }
        Some((item, queue)) => {
            let mini = ui.global::<PlayerState>().get_mini();
            stop_session(state);
            play(state, ui, item, Some(queue), false);
            // Im Mini-Player bleibt es beim kleinen Fenster.
            if mini {
                minimize(state, ui);
            }
            true
        }
        None => false,
    }
}

// --- Bedienung aus der Oberfläche ---

pub fn play_next(state: &Rc<AppState>, ui: &AppWindow) {
    // Doppelklick bzw. Klick während die nächste Folge noch lädt: ignorieren,
    // sonst wird eine Folge übersprungen.
    if !current_loaded(state) {
        return;
    }
    advance(state, ui);
}

/// Spielt einen Titel der SyncPlay-Gruppe ab `start` Sekunden ab.
pub fn play_synced(
    state: &Rc<AppState>,
    ui: &AppWindow,
    item: BaseItemDto,
    queue: Vec<BaseItemDto>,
    start: f64,
) {
    state.sync_start.set(Some(start));
    play(state, ui, item, Some(queue), false);
}

fn group_ui(state: &AppState) -> Option<AppWindow> {
    crate::syncplay::in_group(state)
        .then(|| state.ui.upgrade())
        .flatten()
}

pub fn toggle_pause(state: &Rc<AppState>) {
    if let Some(ui) = group_ui(state) {
        let paused = state.player.as_ref().is_some_and(|p| p.is_paused());
        crate::syncplay::request_toggle(state, &ui, paused);
        return;
    }
    if let Some(p) = &state.player {
        let _ = p.toggle_pause();
    }
}

pub fn seek(state: &Rc<AppState>, seconds: f64) {
    if let Some(ui) = group_ui(state) {
        crate::syncplay::request_seek(state, &ui, seconds);
        return;
    }
    if let Some(p) = &state.player {
        let _ = p.seek_absolute(seconds);
    }
}

pub fn seek_relative(state: &Rc<AppState>, seconds: f64) {
    if let Some(ui) = group_ui(state) {
        let now = state
            .player
            .as_ref()
            .and_then(|p| p.position())
            .unwrap_or(0.0);
        crate::syncplay::request_seek(state, &ui, now + seconds);
        return;
    }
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
    let current = ui.global::<PlayerState>().get_volume() as f64;
    set_volume(state, (current + delta).clamp(0.0, 100.0));
}

pub fn toggle_mute(state: &Rc<AppState>) {
    if let Some(p) = &state.player {
        let _ = p.toggle_mute();
    }
}

pub fn select_audio(state: &Rc<AppState>, ui: &AppWindow, id: i32) {
    if let Some(p) = &state.player {
        let _ = p.select_audio(id as i64);
    }
    remember_track(state, TrackKind::Audio, Some(id as i64));
    mark_selected(ui, TrackKind::Audio, Some(id));
}

pub fn select_subtitle(state: &Rc<AppState>, ui: &AppWindow, id: i32) {
    let id = (id >= 0).then_some(id);
    if let Some(p) = &state.player {
        let _ = p.select_subtitle(id.map(i64::from));
    }
    remember_track(state, TrackKind::Subtitle, id.map(i64::from));
    mark_selected(ui, TrackKind::Subtitle, id);
}

pub fn cycle_track(state: &Rc<AppState>, ui: &AppWindow, kind: TrackKind) {
    if let Some(p) = &state.player {
        let _ = p.cycle_track(kind);
    }
    // mpv braucht einen Moment, bis die neue Auswahl in der Spurliste steht.
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(150), move || {
        if let Some(ui) = weak.upgrade() {
            let s = crate::state::state();
            update_tracks(&s, &ui);
            // Die neue Auswahl auch für die Serie merken.
            if let Some(player) = &s.player {
                let selected = player
                    .tracks()
                    .into_iter()
                    .find(|t| t.kind == kind && t.selected)
                    .map(|t| t.id);
                remember_track(&s, kind, selected);
            }
        }
    });
}

pub fn toggle_fullscreen(ui: &AppWindow) {
    let p = ui.global::<PlayerState>();
    let fs = !p.get_fullscreen();
    ui.window().set_fullscreen(fs);
    p.set_fullscreen(fs);
}
