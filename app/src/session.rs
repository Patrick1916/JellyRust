//! Anmeldung (Passwort oder Quick Connect), automatische Anmeldung beim
//! Start und Abmeldung.

use std::rc::Rc;
use std::time::Duration;

use jf_api::models::{AuthenticationResult, PublicSystemInfo};
use jf_api::{Client, Error, Session};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::config::SavedServer;
use crate::state::{AppState, QuickConnect, run_ui};
use crate::{AppWindow, LoginState, NavState, Page, ServerEntry, nav, util};

/// Abstand, in dem der Quick-Connect-Status abgefragt wird.
const QUICK_CONNECT_POLL: Duration = Duration::from_secs(2);

/// Verständliche Fehlermeldung für die Anmeldemaske.
fn login_error_text(e: &Error) -> String {
    match e {
        Error::Unauthorized => "Benutzername oder Passwort ist falsch.".into(),
        Error::InvalidUrl(_) => {
            "Die Serveradresse ist ungültig. Beispiel: http://192.168.1.10:8096".into()
        }
        Error::Http(err) if err.is_connect() || err.is_timeout() => {
            "Server nicht erreichbar. Stimmen Adresse und Port?".into()
        }
        Error::NotFound => "Unter dieser Adresse läuft kein Jellyfin-Server.".into(),
        Error::Decode(_) => "Unter dieser Adresse läuft kein Jellyfin-Server.".into(),
        other => other.to_string(),
    }
}

/// Startzustand: mit gespeicherter Sitzung direkt zur Startseite, sonst Anmeldemaske.
pub fn restore(state: &Rc<AppState>, ui: &AppWindow) {
    update_server_lists(state, ui);
    let config = state.config.borrow().clone();
    let l = ui.global::<LoginState>();
    l.set_server(
        config
            .server_url
            .clone()
            .unwrap_or_default()
            .trim_end_matches('/')
            .into(),
    );
    l.set_username(config.user_name.clone().unwrap_or_default().into());

    let (Some(server), Some(user_id)) = (config.server_url.clone(), config.user_id.clone()) else {
        ui.set_page(Page::Login);
        return;
    };
    let Some(token) = state.tokens.load(&server, &user_id) else {
        ui.set_page(Page::Login);
        return;
    };
    let client = match Client::new(&server, state.client_info()) {
        Ok(c) => c.with_session(Session {
            access_token: token,
            user_id,
        }),
        Err(_) => {
            ui.set_page(Page::Login);
            return;
        }
    };

    enter_main(state, ui, client.clone());

    // Token im Hintergrund prüfen; abgelaufene Sitzungen führen zur
    // Anmeldung. Nebenbei das Profilbild laden.
    state.rt.spawn(async move {
        match client.current_user().await {
            Err(Error::Unauthorized) => run_ui(|s, ui| {
                forget_session(s, ui);
                ui.global::<LoginState>()
                    .set_error("Die Sitzung ist abgelaufen. Bitte neu anmelden.".into());
                ui.set_page(Page::Login);
            }),
            Ok(user) => load_avatar(&client, user).await,
            Err(_) => {}
        }
    });
}

/// Lädt das Profilbild des Benutzers in die Seitenleiste.
async fn load_avatar(client: &Client, user: jf_api::models::UserDto) {
    let Some(tag) = user.primary_image_tag else {
        return;
    };
    let url = client.user_image_url(&user.id, &tag, 96);
    let Ok(bytes) = client.fetch_image(url).await else {
        return;
    };
    let Ok(Some(pixels)) =
        tokio::task::spawn_blocking(move || crate::images::decode(&bytes, 96)).await
    else {
        return;
    };
    run_ui(move |_, ui| {
        let nav = ui.global::<NavState>();
        nav.set_user_image(slint::Image::from_rgba8(pixels));
        nav.set_has_user_image(true);
    });
}

/// Wechselt mit einem angemeldeten Client in die Hauptansicht.
fn enter_main(state: &Rc<AppState>, ui: &AppWindow, client: Client) {
    let config = state.config.borrow().clone();
    *state.client.borrow_mut() = Some(client);
    let name = config.user_name.unwrap_or_default();
    let nav_state = ui.global::<NavState>();
    nav_state.set_user_initial(util::initial(&name).into());
    nav_state.set_user_name(name.into());
    nav_state.set_server_name(config.server_name.unwrap_or_default().into());
    let l = ui.global::<LoginState>();
    l.set_password("".into());
    l.set_error("".into());
    l.set_busy(false);
    l.set_quick_code("".into());
    l.set_can_cancel(false);
    ui.set_page(Page::Main);
    update_server_lists(state, ui);
    crate::seerr_ui::restore(state, ui);
    crate::syncplay::start(state);
    nav::load_libraries(state, ui);
    crate::autoplay::load(state);
    if state.config.borrow().cache_all_images.unwrap_or(false) {
        crate::prefetch::set_enabled(state, ui, true);
    }
}

/// Nach einer frischen Anmeldung: Profilbild laden.
fn load_avatar_after_login(state: &Rc<AppState>, client: Client) {
    state.rt.spawn(async move {
        if let Ok(user) = client.current_user().await {
            load_avatar(&client, user).await;
        }
    });
}

/// Gemeinsamer Abschluss beider Anmeldewege.
fn finish_login(
    state: &Rc<AppState>,
    ui: &AppWindow,
    info: PublicSystemInfo,
    client: Client,
    auth: AuthenticationResult,
) {
    let server = client.base_url().to_string();
    // Weiterer Server: die bisherige Sitzung endet erst jetzt.
    if state.client.borrow().is_some() {
        leave_session(state, ui);
    }
    {
        let mut c = state.config.borrow_mut();
        // Schon bekannt? Dann bleibt dessen Seerr-Adresse.
        c.seerr_url = c
            .servers
            .iter()
            .find(|s| s.url == server && s.user_id == auth.user.id)
            .and_then(|s| s.seerr_url.clone());
        c.server_url = Some(server.clone());
        c.server_name = Some(info.server_name.clone());
        c.user_id = Some(auth.user.id.clone());
        c.user_name = Some(auth.user.name.clone());
    }
    state.save_config();
    state
        .tokens
        .save(&server, &auth.user.id, &auth.access_token);
    tracing::info!(
        "Angemeldet bei {} (Jellyfin {})",
        info.server_name,
        info.version
    );
    load_avatar_after_login(state, client.clone());
    enter_main(state, ui, client);
}

fn new_client(state: &Rc<AppState>, ui: &AppWindow) -> Option<Client> {
    let l = ui.global::<LoginState>();
    l.set_error("".into());
    match Client::new(&l.get_server(), state.client_info()) {
        Ok(c) => Some(c),
        Err(e) => {
            l.set_error(login_error_text(&e).into());
            None
        }
    }
}

pub fn login(state: &Rc<AppState>, ui: &AppWindow) {
    cancel_quick_connect(state, ui);
    let l = ui.global::<LoginState>();
    let user = l.get_username().trim().to_string();
    let password = l.get_password().to_string();
    let Some(client) = new_client(state, ui) else {
        return;
    };
    if user.is_empty() {
        l.set_error("Bitte einen Benutzernamen eingeben.".into());
        return;
    }
    l.set_busy(true);

    state.rt.spawn(async move {
        let result = async {
            let info = client.public_info().await?;
            let (client, auth) = client.authenticate_by_name(&user, &password).await?;
            Ok::<_, Error>((info, client, auth))
        }
        .await;

        run_ui(move |s, ui| {
            ui.global::<LoginState>().set_busy(false);
            match result {
                Ok((info, client, auth)) => finish_login(s, ui, info, client, auth),
                Err(e) => ui
                    .global::<LoginState>()
                    .set_error(login_error_text(&e).into()),
            }
        });
    });
}

/// Startet Quick Connect: zeigt einen Code, den man in der Jellyfin-Weboberfläche
/// (Benutzer-Menü, "Quick Connect") bestätigt.
pub fn quick_connect(state: &Rc<AppState>, ui: &AppWindow) {
    cancel_quick_connect(state, ui);
    let Some(client) = new_client(state, ui) else {
        return;
    };
    let l = ui.global::<LoginState>();
    l.set_busy(true);
    state.rt.spawn(async move {
        let result = async {
            let info = client.public_info().await?;
            if !client.quick_connect_enabled().await? {
                return Ok(None);
            }
            let qc = client.quick_connect_initiate().await?;
            Ok::<_, Error>(Some((info, qc)))
        }
        .await;
        run_ui(move |s, ui| {
            let l = ui.global::<LoginState>();
            l.set_busy(false);
            match result {
                Ok(Some((info, qc))) => {
                    l.set_quick_code(qc.code.clone().into());
                    *s.quick_connect.borrow_mut() = Some(QuickConnect {
                        client,
                        secret: qc.secret,
                        server_name: info.server_name,
                    });
                    let weak = ui.as_weak();
                    s.quick_connect_timer.start(
                        slint::TimerMode::Repeated,
                        QUICK_CONNECT_POLL,
                        move || {
                            if let Some(ui) = weak.upgrade() {
                                poll_quick_connect(&crate::state::state(), &ui);
                            }
                        },
                    );
                }
                Ok(None) => l.set_error(
                    "Quick Connect ist auf diesem Server ausgeschaltet. Ein Administrator kann es im Dashboard unter „Allgemein“ einschalten.".into(),
                ),
                Err(e) => l.set_error(login_error_text(&e).into()),
            }
        });
    });
}

fn poll_quick_connect(state: &Rc<AppState>, _ui: &AppWindow) {
    let Some((client, secret, server_name)) = state
        .quick_connect
        .borrow()
        .as_ref()
        .map(|q| (q.client.clone(), q.secret.clone(), q.server_name.clone()))
    else {
        state.quick_connect_timer.stop();
        return;
    };
    state.rt.spawn(async move {
        let result = async {
            let status = client.quick_connect_status(&secret).await?;
            if !status.authenticated {
                return Ok(None);
            }
            let (client, auth) = client.authenticate_with_quick_connect(&secret).await?;
            let info = client.public_info().await?;
            Ok::<_, Error>(Some((info, client, auth)))
        }
        .await;
        run_ui(move |s, ui| {
            // Inzwischen abgebrochen?
            if s.quick_connect
                .borrow()
                .as_ref()
                .is_none_or(|q| q.secret != secret)
            {
                return;
            }
            match result {
                Ok(None) => {}
                Ok(Some((mut info, client, auth))) => {
                    if info.server_name.is_empty() {
                        info.server_name = server_name;
                    }
                    cancel_quick_connect(s, ui);
                    finish_login(s, ui, info, client, auth);
                }
                Err(e) => {
                    cancel_quick_connect(s, ui);
                    ui.global::<LoginState>().set_error(
                        format!("Quick Connect abgebrochen: {}", login_error_text(&e)).into(),
                    );
                }
            }
        });
    });
}

pub fn cancel_quick_connect(state: &Rc<AppState>, ui: &AppWindow) {
    state.quick_connect_timer.stop();
    *state.quick_connect.borrow_mut() = None;
    ui.global::<LoginState>().set_quick_code("".into());
}

/// Beendet die laufende Sitzung in der App (Token bleibt gespeichert).
fn leave_session(state: &Rc<AppState>, ui: &AppWindow) {
    crate::playback::close(state, ui);
    crate::seerr_ui::clear(state, ui);
    crate::syncplay::stop(state);
    crate::syncplay::close_dialog(ui);
    crate::trailer::stop(state, ui);
    state.trailer_seen.borrow_mut().clear();
    crate::prefetch::stop();
    crate::sleep::cancel(ui);
    *state.client.borrow_mut() = None;
    nav::clear(state, ui);
}

/// Löscht Token und Start-Cache eines gespeicherten Servers.
fn forget_credentials(state: &AppState, server: &SavedServer) {
    crate::cache::delete(&state.paths, &server.user_id);
    state.tokens.delete(&server.url, &server.user_id);
}

fn forget_session(state: &Rc<AppState>, ui: &AppWindow) {
    let active = state.config.borrow().active_server();
    if let Some(active) = &active {
        forget_credentials(state, active);
    }
    leave_session(state, ui);
    {
        let mut c = state.config.borrow_mut();
        if let Some(i) = c.active_index() {
            c.servers.remove(i);
        }
        c.user_id = None;
    }
    state.save_config();
    update_server_lists(state, ui);
}

/// Füllt die Serverlisten in Seitenleiste und Anmeldemaske.
pub fn update_server_lists(state: &AppState, ui: &AppWindow) {
    let (servers, active) = {
        let c = state.config.borrow();
        let active = if state.client.borrow().is_some() {
            c.active_index()
        } else {
            None
        };
        (c.servers.clone(), active)
    };
    let entries: Vec<ServerEntry> = servers
        .iter()
        .enumerate()
        .map(|(i, s)| ServerEntry {
            name: if s.name.is_empty() {
                s.url.clone().into()
            } else {
                s.name.clone().into()
            },
            user: s.user_name.clone().into(),
            current: Some(i) == active,
        })
        .collect();
    ui.global::<NavState>()
        .set_servers(ModelRc::new(VecModel::from(entries.clone())));
    ui.global::<LoginState>()
        .set_saved(ModelRc::new(VecModel::from(entries)));
}

/// Wechselt zu einem gespeicherten Server.
pub fn switch_server(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let Some(server) = usize::try_from(index)
        .ok()
        .and_then(|i| state.config.borrow().servers.get(i).cloned())
    else {
        return;
    };
    let active = state.config.borrow().active_index();
    if state.client.borrow().is_some() && active == Some(index as usize) {
        return;
    }
    cancel_quick_connect(state, ui);
    if state.client.borrow().is_some() {
        leave_session(state, ui);
    }
    state.config.borrow_mut().activate(&server);
    state.save_config();
    tracing::info!("Wechsle zu Server {}", server.url);
    restore(state, ui);
}

/// Anmeldemaske für einen weiteren Server; die laufende Sitzung bleibt, bis
/// die Anmeldung klappt.
pub fn add_server(state: &Rc<AppState>, ui: &AppWindow) {
    crate::playback::close(state, ui);
    let l = ui.global::<LoginState>();
    l.set_server("".into());
    l.set_username("".into());
    l.set_password("".into());
    l.set_error("".into());
    l.set_can_cancel(true);
    ui.set_page(Page::Login);
}

/// „Zurück“ in der Anmeldemaske: zur laufenden Sitzung.
pub fn cancel_add(state: &Rc<AppState>, ui: &AppWindow) {
    cancel_quick_connect(state, ui);
    ui.global::<LoginState>().set_can_cancel(false);
    if state.client.borrow().is_some() {
        ui.set_page(Page::Main);
    }
}

/// Entfernt einen gespeicherten (nicht aktiven) Server.
pub fn remove_server(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let removed = {
        let mut c = state.config.borrow_mut();
        let Ok(i) = usize::try_from(index) else {
            return;
        };
        if i >= c.servers.len() || Some(i) == c.active_index() {
            return;
        }
        c.servers.remove(i)
    };
    forget_credentials(state, &removed);
    state.save_config();
    update_server_lists(state, ui);
}

pub fn logout(state: &Rc<AppState>, ui: &AppWindow) {
    if let Some(client) = state.client() {
        state.rt.spawn(async move {
            let _ = client.logout().await;
        });
    }
    forget_session(state, ui);
    ui.set_page(Page::Login);
}
