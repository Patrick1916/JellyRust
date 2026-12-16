//! Anmeldung, automatische Anmeldung beim Start und Abmeldung.

use std::rc::Rc;

use jf_api::{Client, Error, Session};
use slint::ComponentHandle;

use crate::state::{AppState, run_ui};
use crate::{AppWindow, Page, browse, util};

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

/// Startzustand: mit gespeicherter Sitzung direkt zur Bibliothek, sonst Anmeldemaske.
pub fn restore(state: &Rc<AppState>, ui: &AppWindow) {
    let config = state.config.borrow().clone();
    ui.set_login_server(
        config
            .server_url
            .clone()
            .unwrap_or_default()
            .trim_end_matches('/')
            .into(),
    );
    ui.set_login_user(config.user_name.clone().unwrap_or_default().into());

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

    enter_browse(state, ui, client.clone());

    // Token im Hintergrund prüfen; abgelaufene Sitzungen führen zur Anmeldung.
    state.rt.spawn(async move {
        if let Err(Error::Unauthorized) = client.current_user().await {
            run_ui(|s, ui| {
                forget_session(s);
                ui.set_login_error("Die Sitzung ist abgelaufen. Bitte neu anmelden.".into());
                ui.set_page(Page::Login);
            });
        }
    });
}

/// Wechselt mit einem angemeldeten Client in die Bibliotheksansicht.
fn enter_browse(state: &Rc<AppState>, ui: &AppWindow, client: Client) {
    let config = state.config.borrow().clone();
    *state.client.borrow_mut() = Some(client);
    let name = config.user_name.unwrap_or_default();
    ui.set_user_initial(util::initial(&name).into());
    ui.set_user_name(name.into());
    ui.set_server_name(config.server_name.unwrap_or_default().into());
    ui.set_login_password("".into());
    ui.set_login_error("".into());
    ui.set_page(Page::Browse);
    browse::load_libraries(state, ui);
}

pub fn login(state: &Rc<AppState>, ui: &AppWindow) {
    let server = ui.get_login_server().to_string();
    let user = ui.get_login_user().trim().to_string();
    let password = ui.get_login_password().to_string();
    ui.set_login_error("".into());

    let client = match Client::new(&server, state.client_info()) {
        Ok(c) => c,
        Err(e) => {
            ui.set_login_error(login_error_text(&e).into());
            return;
        }
    };
    ui.set_login_busy(true);

    state.rt.spawn(async move {
        let result = async {
            let info = client.public_info().await?;
            let (client, auth) = client.authenticate_by_name(&user, &password).await?;
            Ok::<_, Error>((info, client, auth))
        }
        .await;

        run_ui(move |s, ui| {
            ui.set_login_busy(false);
            match result {
                Ok((info, client, auth)) => {
                    let server = client.base_url().to_string();
                    {
                        let mut c = s.config.borrow_mut();
                        c.server_url = Some(server.clone());
                        c.server_name = Some(info.server_name.clone());
                        c.user_id = Some(auth.user.id.clone());
                        c.user_name = Some(auth.user.name.clone());
                    }
                    s.save_config();
                    s.tokens.save(&server, &auth.user.id, &auth.access_token);
                    tracing::info!(
                        "Angemeldet bei {} (Jellyfin {})",
                        info.server_name,
                        info.version
                    );
                    enter_browse(s, ui, client);
                }
                Err(e) => ui.set_login_error(login_error_text(&e).into()),
            }
        });
    });
}

fn forget_session(state: &Rc<AppState>) {
    let (server, user) = {
        let c = state.config.borrow();
        (c.server_url.clone(), c.user_id.clone())
    };
    if let (Some(server), Some(user)) = (server, user) {
        state.tokens.delete(&server, &user);
    }
    state.config.borrow_mut().user_id = None;
    state.save_config();
    *state.client.borrow_mut() = None;
    browse::clear(state);
}

pub fn logout(state: &Rc<AppState>, ui: &AppWindow) {
    if let Some(client) = state.client() {
        state.rt.spawn(async move {
            let _ = client.logout().await;
        });
    }
    forget_session(state);
    ui.set_page(Page::Login);
    let _ = ui.window().show();
}
