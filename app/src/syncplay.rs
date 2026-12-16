//! Gemeinsam schauen (Jellyfin SyncPlay).
//!
//! In einer Gruppe steuert niemand den eigenen Player direkt: Pause, Weiter,
//! Spulen und neue Titel gehen als Anfrage an den Server. Der schickt allen
//! denselben Befehl mit Ausführungszeit, die hier über den Zeitabgleich mit
//! dem Server in lokale Zeit umgerechnet wird.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use jf_api::models::BaseItemDto;
use jf_api::syncplay::{Command, GroupInfo, PlayQueue, ServerMessage};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, SyncGroup, SyncPlayState};

/// Gruppenzustand dieser App.
#[derive(Default)]
pub struct SyncState {
    pub group: Option<GroupInfo>,
    /// Serverzeit minus lokale Zeit, in Millisekunden.
    pub offset_ms: i64,
    /// Aktueller Eintrag der Gruppen-Warteschlange.
    pub playlist_item_id: Option<String>,
    /// Läuft die Gruppe gerade (nicht pausiert)?
    pub playing: bool,
    /// Nach Laden/Spulen „bereit“ melden, sobald mpv so weit ist.
    pub ready_pending: bool,
    /// Nach „Neue Gruppe“ den laufenden Titel für alle übernehmen.
    pub share_current: bool,
    /// Gruppen in der Liste des Dialogs.
    pub listed: Vec<GroupInfo>,
    /// Socket-Task, wird beim Abmelden beendet.
    pub socket: Option<tokio::task::AbortHandle>,
}

thread_local! {
    /// Gesetzt, während ein Befehl der Gruppe ausgeführt wird (dann nicht
    /// wieder als Anfrage an den Server schicken).
    static APPLYING: Cell<bool> = const { Cell::new(false) };
}

pub fn applying() -> bool {
    APPLYING.with(Cell::get)
}

fn with_applying(f: impl FnOnce()) {
    APPLYING.with(|a| a.set(true));
    f();
    APPLYING.with(|a| a.set(false));
}

pub fn in_group(state: &AppState) -> bool {
    state.syncplay.borrow().group.is_some()
}

fn ticks(seconds: f64) -> i64 {
    jf_api::seconds_to_ticks(seconds)
}

fn local_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn server_now(state: &AppState) -> String {
    let ms = local_ms() + state.syncplay.borrow().offset_ms;
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(Utc::now)
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn parse_ms(text: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|d| d.timestamp_millis())
}

// --- Verbindung -----------------------------------------------------------

/// Öffnet nach der Anmeldung den WebSocket für SyncPlay-Nachrichten.
pub fn start(state: &Rc<AppState>) {
    stop(state);
    let Some(client) = state.client() else { return };
    let handle = state.rt.clone();
    let _guard = handle.enter();
    let mut rx = match client.open_socket() {
        Ok(rx) => rx,
        Err(e) => {
            tracing::warn!("WebSocket nicht geöffnet: {e}");
            return;
        }
    };
    let task = state.rt.spawn(async move {
        while let Some(msg) = rx.recv().await {
            run_ui(move |s, ui| on_message(s, ui, msg));
        }
    });
    state.syncplay.borrow_mut().socket = Some(task.abort_handle());
}

/// Beendet den WebSocket (Abmelden).
pub fn stop(state: &Rc<AppState>) {
    let mut sp = state.syncplay.borrow_mut();
    if let Some(task) = sp.socket.take() {
        task.abort();
    }
    if sp.group.take().is_some()
        && let Some(client) = state.client()
    {
        state.rt.spawn(async move {
            let _ = client.syncplay_leave().await;
        });
    }
}

/// Zeitabgleich: mehrere Messungen, die mit der kürzesten Laufzeit zählt.
fn sync_time(state: &Rc<AppState>) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let mut best: Option<(i64, i64)> = None;
        for _ in 0..4 {
            let t0 = local_ms();
            let Ok(r) = client.utc_time().await else {
                continue;
            };
            let t3 = local_ms();
            let (Some(t1), Some(t2)) = (
                parse_ms(&r.request_reception_time),
                parse_ms(&r.response_transmission_time),
            ) else {
                continue;
            };
            let rtt = (t3 - t0) - (t2 - t1);
            let offset = ((t1 - t0) + (t2 - t3)) / 2;
            if best.is_none_or(|(b, _)| rtt < b) {
                best = Some((rtt, offset));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if let Some((rtt, offset)) = best {
            let _ = client.syncplay_ping(rtt.max(0)).await;
            run_ui(move |s, _| {
                s.syncplay.borrow_mut().offset_ms = offset;
                tracing::info!("SyncPlay: Zeitabgleich {offset} ms, Laufzeit {rtt} ms");
            });
        }
    });
}

// --- Dialog ---------------------------------------------------------------

pub fn show(state: &Rc<AppState>, ui: &AppWindow) {
    let s = ui.global::<SyncPlayState>();
    s.set_open(true);
    s.set_status("".into());
    refresh(state, ui);
}

pub fn close_dialog(ui: &AppWindow) {
    ui.global::<SyncPlayState>().set_open(false);
}

pub fn refresh(state: &Rc<AppState>, ui: &AppWindow) {
    update_ui(state, ui);
    let Some(client) = state.client() else { return };
    ui.global::<SyncPlayState>().set_busy(true);
    state.rt.spawn(async move {
        let result = client.syncplay_groups().await;
        run_ui(move |s, ui| {
            let sp = ui.global::<SyncPlayState>();
            sp.set_busy(false);
            match result {
                Ok(groups) => {
                    s.syncplay.borrow_mut().listed = groups;
                    update_ui(s, ui);
                }
                Err(jf_api::Error::Forbidden) => sp.set_status(
                    "Dein Benutzer darf SyncPlay nicht nutzen (Einstellung im Jellyfin-Dashboard)."
                        .into(),
                ),
                Err(e) => sp.set_status(format!("Gruppen nicht geladen: {e}").into()),
            }
        });
    });
}

fn state_text(state: &str) -> &'static str {
    match state {
        "Playing" => "läuft",
        "Paused" => "pausiert",
        "Waiting" => "wartet",
        _ => "bereit",
    }
}

fn update_ui(state: &AppState, ui: &AppWindow) {
    let sp = state.syncplay.borrow();
    let s = ui.global::<SyncPlayState>();
    s.set_in_group(sp.group.is_some());
    if let Some(g) = &sp.group {
        s.set_group_name(g.group_name.clone().into());
        s.set_members(g.participants.join(", ").into());
    }
    let groups: Vec<SyncGroup> = sp
        .listed
        .iter()
        .map(|g| SyncGroup {
            name: g.group_name.clone().into(),
            info: format!("{} · {}", g.participants.join(", "), state_text(&g.state)).into(),
        })
        .collect();
    s.set_groups(ModelRc::new(VecModel::from(groups)));
}

fn request(state: &Rc<AppState>, ui: &AppWindow, label: &'static str, f: impl AsyncRequest) {
    let _ = ui;
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        if let Err(e) = f.call(client).await {
            tracing::warn!("SyncPlay {label}: {e}");
            run_ui(move |_, ui| {
                ui.global::<SyncPlayState>()
                    .set_status(format!("{label} fehlgeschlagen: {e}").into());
            });
        }
    });
}

/// Eine Anfrage an den Server, die im Hintergrund läuft.
trait AsyncRequest: Send + 'static {
    fn call(
        self,
        client: jf_api::Client,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = jf_api::Result<()>> + Send>>;
}

impl<F, Fut> AsyncRequest for F
where
    F: FnOnce(jf_api::Client) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = jf_api::Result<()>> + Send + 'static,
{
    fn call(
        self,
        client: jf_api::Client,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = jf_api::Result<()>> + Send>> {
        Box::pin(self(client))
    }
}

pub fn create(state: &Rc<AppState>, ui: &AppWindow) {
    let user = state.config.borrow().user_name.clone().unwrap_or_default();
    let name = if user.is_empty() {
        "Gemeinsam schauen".to_string()
    } else {
        format!("Gruppe von {user}")
    };
    state.syncplay.borrow_mut().share_current = true;
    request(
        state,
        ui,
        "Gruppe anlegen",
        move |c: jf_api::Client| async move { c.syncplay_new(&name).await },
    );
}

pub fn join(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let Some(group) = state
        .syncplay
        .borrow()
        .listed
        .get(index.max(0) as usize)
        .cloned()
    else {
        return;
    };
    request(
        state,
        ui,
        "Beitreten",
        move |c: jf_api::Client| async move { c.syncplay_join(&group.group_id).await },
    );
}

pub fn leave(state: &Rc<AppState>, ui: &AppWindow) {
    request(state, ui, "Verlassen", |c: jf_api::Client| async move {
        c.syncplay_leave().await
    });
}

// --- Bedienung im Player während einer Gruppe -----------------------------

/// Pause/Weiter als Anfrage an die Gruppe.
pub fn request_toggle(state: &Rc<AppState>, ui: &AppWindow, paused_now: bool) {
    if paused_now {
        request(state, ui, "Weiter", |c: jf_api::Client| async move {
            c.syncplay_unpause().await
        });
    } else {
        request(state, ui, "Pause", |c: jf_api::Client| async move {
            c.syncplay_pause().await
        });
    }
}

pub fn request_seek(state: &Rc<AppState>, ui: &AppWindow, seconds: f64) {
    let t = ticks(seconds.max(0.0));
    request(state, ui, "Spulen", move |c: jf_api::Client| async move {
        c.syncplay_seek(t).await
    });
}

/// Neuer Titel in der Gruppe: Warteschlange setzen, alle laden ihn.
pub fn request_play(
    state: &Rc<AppState>,
    ui: &AppWindow,
    item: &BaseItemDto,
    queue: &[BaseItemDto],
    start_seconds: f64,
) {
    let mut ids = vec![item.id.clone()];
    ids.extend(queue.iter().map(|i| i.id.clone()));
    let t = ticks(start_seconds);
    request(
        state,
        ui,
        "Abspielen",
        move |c: jf_api::Client| async move { c.syncplay_set_queue(&ids, 0, t).await },
    );
}

/// Folge zu Ende: nächste Folge für alle.
pub fn request_next(state: &Rc<AppState>, ui: &AppWindow) -> bool {
    let Some(id) = state.syncplay.borrow().playlist_item_id.clone() else {
        return false;
    };
    request(
        state,
        ui,
        "Nächste Folge",
        move |c: jf_api::Client| async move { c.syncplay_next_item(&id).await },
    );
    true
}

/// Meldet „bereit“, sobald nach Laden oder Spulen das erste Bild da ist.
pub fn on_restarted(state: &Rc<AppState>) {
    let (pending, item, playing) = {
        let mut sp = state.syncplay.borrow_mut();
        let pending = std::mem::take(&mut sp.ready_pending);
        (pending, sp.playlist_item_id.clone(), sp.playing)
    };
    if !pending || !in_group(state) {
        return;
    }
    let (Some(item), Some(client)) = (item, state.client()) else {
        return;
    };
    let position = state
        .player
        .as_ref()
        .and_then(|p| p.position())
        .unwrap_or(0.0);
    let when = server_now(state);
    state.rt.spawn(async move {
        if let Err(e) = client
            .syncplay_ready(&when, ticks(position), playing, &item)
            .await
        {
            tracing::warn!("SyncPlay bereit nicht gemeldet: {e}");
        }
    });
}

// --- Nachrichten vom Server -----------------------------------------------

fn on_message(state: &Rc<AppState>, ui: &AppWindow, msg: ServerMessage) {
    let s = ui.global::<SyncPlayState>();
    match msg {
        ServerMessage::Connected => {}
        ServerMessage::Disconnected => {
            if in_group(state) {
                s.set_status("Verbindung zum Server unterbrochen …".into());
            }
        }
        ServerMessage::GroupJoined(info) => {
            tracing::info!("SyncPlay: Gruppe „{}“ beigetreten", info.group_name);
            state.syncplay.borrow_mut().group = Some(info);
            s.set_status("".into());
            sync_time(state);
            update_ui(state, ui);
            share_current(state, ui);
        }
        ServerMessage::GroupLeft => {
            {
                let mut sp = state.syncplay.borrow_mut();
                sp.group = None;
                sp.playlist_item_id = None;
                sp.ready_pending = false;
            }
            update_ui(state, ui);
            refresh(state, ui);
        }
        ServerMessage::UserJoined(name) => {
            if let Some(g) = state.syncplay.borrow_mut().group.as_mut()
                && !g.participants.contains(&name)
            {
                g.participants.push(name.clone());
            }
            s.set_status(format!("{name} ist dazugekommen.").into());
            update_ui(state, ui);
        }
        ServerMessage::UserLeft(name) => {
            if let Some(g) = state.syncplay.borrow_mut().group.as_mut() {
                g.participants.retain(|p| p != &name);
            }
            s.set_status(format!("{name} hat die Gruppe verlassen.").into());
            update_ui(state, ui);
        }
        ServerMessage::StateUpdate { state: st, reason } => {
            tracing::debug!("SyncPlay: Zustand {st} ({reason})");
            if let Some(g) = state.syncplay.borrow_mut().group.as_mut() {
                g.state = st.clone();
            }
            s.set_group_state(state_text(&st).into());
        }
        ServerMessage::PlayQueue(queue) => on_queue(state, ui, queue),
        ServerMessage::Command(cmd) => schedule_command(state, cmd),
        ServerMessage::Problem(p) => {
            s.set_status(
                match p.as_str() {
                    "GroupDoesNotExist" => "Die Gruppe gibt es nicht mehr.".to_string(),
                    "LibraryAccessDenied" => {
                        "Ein Mitglied hat keinen Zugriff auf diesen Titel.".to_string()
                    }
                    other => format!("SyncPlay: {other}"),
                }
                .into(),
            );
        }
    }
}

/// Wer eine Gruppe anlegt, während etwas läuft, nimmt die anderen mit.
fn share_current(state: &Rc<AppState>, ui: &AppWindow) {
    if !std::mem::take(&mut state.syncplay.borrow_mut().share_current) {
        return;
    }
    let current = state
        .playback
        .borrow()
        .as_ref()
        .map(|pb| (pb.item.clone(), pb.queue.clone(), pb.position));
    if let Some((item, queue, position)) = current {
        request_play(state, ui, &item, &queue, position);
    }
}

/// Neue Warteschlange: aktuellen Titel laden (pausiert), dann „bereit“.
fn on_queue(state: &Rc<AppState>, _ui: &AppWindow, queue: PlayQueue) {
    let Some(current) = queue.current().cloned() else {
        return;
    };
    {
        let mut sp = state.syncplay.borrow_mut();
        sp.playing = queue.is_playing;
    }
    let same = state.syncplay.borrow().playlist_item_id.as_deref()
        == Some(current.playlist_item_id.as_str())
        && state
            .playback
            .borrow()
            .as_ref()
            .is_some_and(|pb| pb.item.id == current.item_id);
    if same {
        return;
    }
    let Some(client) = state.client() else { return };
    let start = jf_api::ticks_to_seconds(queue.start_position_ticks);
    let rest: Vec<String> = queue
        .playlist
        .iter()
        .skip(queue.playing_item_index.max(0) as usize + 1)
        .map(|q| q.item_id.clone())
        .collect();
    state.rt.spawn(async move {
        let item = client.item(&current.item_id).await;
        run_ui(move |s, ui| {
            let item = match item {
                Ok(i) => i,
                Err(e) => {
                    ui.global::<SyncPlayState>()
                        .set_status(format!("Titel der Gruppe nicht geladen: {e}").into());
                    return;
                }
            };
            {
                let mut sp = s.syncplay.borrow_mut();
                sp.playlist_item_id = Some(current.playlist_item_id.clone());
                sp.ready_pending = true;
            }
            tracing::info!("SyncPlay: spiele {} ab {start:.1} s", item.name);
            // Folgende Einträge nur als Platzhalter: „Nächste Folge“ fragt
            // in der Gruppe ohnehin den Server.
            let queue = rest
                .into_iter()
                .map(|id| BaseItemDto {
                    id,
                    ..Default::default()
                })
                .collect();
            with_applying(|| {
                crate::playback::play_synced(s, ui, item, queue, start);
            });
        });
    });
}

fn schedule_command(state: &Rc<AppState>, cmd: Command) {
    let offset = state.syncplay.borrow().offset_ms;
    let delay = parse_ms(&cmd.when)
        .map(|when| when - offset - local_ms())
        .unwrap_or(0)
        .clamp(0, 5_000);
    tracing::debug!("SyncPlay: {} in {delay} ms", cmd.command);
    slint::Timer::single_shot(Duration::from_millis(delay as u64), move || {
        let s = crate::state::state();
        if let Some(ui) = s.ui.upgrade() {
            run_command(&s, &ui, &cmd);
        }
    });
}

fn run_command(state: &Rc<AppState>, ui: &AppWindow, cmd: &Command) {
    let Some(player) = state.player.clone() else {
        return;
    };
    if state.playback.borrow().is_none() && cmd.command != "Stop" {
        return;
    }
    let target = cmd.position_ticks.map(jf_api::ticks_to_seconds);
    let current = player.position().unwrap_or(0.0);
    match cmd.command.as_str() {
        "Unpause" => {
            state.syncplay.borrow_mut().playing = true;
            if let Some(t) = target {
                // Ausgleich für die Zeit seit dem Befehl.
                if (t - current).abs() > 1.0 {
                    let _ = player.seek_absolute(t);
                }
            }
            let _ = player.set_pause(false);
        }
        "Pause" => {
            state.syncplay.borrow_mut().playing = false;
            let _ = player.set_pause(true);
            if let Some(t) = target
                && (t - current).abs() > 0.5
            {
                let _ = player.seek_absolute(t);
            }
        }
        "Seek" => {
            let _ = player.set_pause(true);
            if let Some(t) = target {
                state.syncplay.borrow_mut().ready_pending = true;
                let _ = player.seek_absolute(t);
            }
        }
        "Stop" => {
            with_applying(|| crate::playback::close(state, ui));
        }
        _ => {}
    }
}
