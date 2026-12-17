//! Seerr: Verbindung in den Einstellungen, fehlende Titel in der Suche und
//! Anfragen. Angemeldet wird mit dem Jellyfin-Benutzer, bevorzugt per Quick
//! Connect, den die App mit ihrer eigenen Jellyfin-Sitzung bestätigt; sonst
//! mit dem Jellyfin-Passwort.

use std::rc::Rc;
use std::time::Duration;

use seerr::{Availability, MediaType, SearchResult};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, ItemCard, SearchState, SettingsState, cards, images};

/// Sprache der Titel und Beschreibungen.
const LANGUAGE: &str = "de";

fn error_text(e: &seerr::Error) -> String {
    match e {
        seerr::Error::Http(_) => {
            "Seerr ist nicht erreichbar. Stimmt die Adresse (z. B. http://192.168.1.10:5055)?"
                .into()
        }
        other => other.to_string(),
    }
}

fn user_id(state: &AppState) -> String {
    state.config.borrow().user_id.clone().unwrap_or_default()
}

/// Stellt nach der Jellyfin-Anmeldung eine gespeicherte Seerr-Sitzung wieder her.
pub fn restore(state: &Rc<AppState>, ui: &AppWindow) {
    let url = state.config.borrow().seerr_url.clone();
    let settings = ui.global::<SettingsState>();
    settings.set_seerr_url(url.clone().unwrap_or_default().into());
    let Some(url) = url else {
        set_connected(state, ui, None, "Nicht verbunden.");
        return;
    };
    let session = state.seerr_tokens.load(&url, &user_id(state));
    let client = session.and_then(|s| seerr::Client::new(&url).ok().map(|c| c.with_session(s)));
    let Some(client) = client else {
        set_connected(state, ui, None, "Nicht verbunden. Bitte neu verbinden.");
        return;
    };
    set_connected(state, ui, Some(client.clone()), "Verbunden.");
    state.rt.spawn(async move {
        let result = client.me().await;
        run_ui(move |s, ui| match result {
            Ok(user) => {
                let text = format!("Verbunden als {}.", user.name());
                ui.global::<SettingsState>().set_seerr_status(text.into());
            }
            Err(seerr::Error::Unauthorized) => {
                set_connected(
                    s,
                    ui,
                    None,
                    "Die Seerr-Sitzung ist abgelaufen. Bitte neu verbinden.",
                );
            }
            // Nicht erreichbar: Sitzung behalten, vielleicht ist Seerr gleich wieder da.
            Err(e) => tracing::warn!("Seerr-Sitzung nicht geprüft: {e}"),
        });
    });
}

fn set_connected(
    state: &Rc<AppState>,
    ui: &AppWindow,
    client: Option<seerr::Client>,
    status: &str,
) {
    let connected = client.is_some();
    *state.seerr.borrow_mut() = client;
    let settings = ui.global::<SettingsState>();
    settings.set_seerr_connected(connected);
    settings.set_seerr_busy(false);
    settings.set_seerr_status(status.into());
    if connected {
        settings.set_seerr_need_password(false);
        settings.set_seerr_password("".into());
    }
    let search = ui.global::<SearchState>();
    search.set_seerr_enabled(connected);
    if !connected {
        state.search.borrow_mut().seerr_items.clear();
        state.seerr_model.set_vec(Vec::new());
        search.set_seerr_loading(false);
        search.set_seerr_status("".into());
        search.set_request_open(false);
    }
}

/// Vergisst die Seerr-Sitzung im Speicher (bei der Jellyfin-Abmeldung).
pub fn clear(state: &Rc<AppState>, ui: &AppWindow) {
    set_connected(state, ui, None, "Nicht verbunden.");
}

fn finish_connect(state: &Rc<AppState>, ui: &AppWindow, client: seerr::Client, user: seerr::User) {
    let address = client.address();
    if let Some(session) = client.session() {
        state.seerr_tokens.save(&address, &user_id(state), session);
    }
    state.config.borrow_mut().seerr_url = Some(address.clone());
    state.save_config();
    ui.global::<SettingsState>()
        .set_seerr_url(address.trim_end_matches('/').into());
    tracing::info!("Mit Seerr verbunden ({address})");
    set_connected(
        state,
        ui,
        Some(client),
        &format!("Verbunden als {}.", user.name()),
    );
    // Laufende Suche gleich um fehlende Titel ergänzen.
    crate::search::query_changed(state, ui);
}

fn new_client(ui: &AppWindow) -> Option<seerr::Client> {
    let settings = ui.global::<SettingsState>();
    let url = settings.get_seerr_url().trim().to_string();
    match seerr::Client::new(&url) {
        Ok(c) => Some(c),
        Err(e) => {
            settings.set_seerr_status(e.to_string().into());
            None
        }
    }
}

/// Verbinden per Quick Connect: Seerr erzeugt einen Code, die App bestätigt
/// ihn mit ihrer Jellyfin-Sitzung, Seerr meldet sich damit an.
pub fn connect(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = new_client(ui) else { return };
    let Some(jellyfin) = state.client() else {
        return;
    };
    let settings = ui.global::<SettingsState>();
    settings.set_seerr_busy(true);
    settings.set_seerr_need_password(false);
    settings.set_seerr_status("Verbinde mit Seerr …".into());
    state.rt.spawn(async move {
        let result = async {
            let qc = client.quick_connect_initiate().await?;
            if let Err(e) = jellyfin.quick_connect_authorize(&qc.code).await {
                tracing::info!("Quick Connect für Seerr nicht bestätigt: {e}");
                return Err(seerr::Error::Unauthorized);
            }
            for _ in 0..20 {
                if client.quick_connect_check(&qc.secret).await? {
                    return client.quick_connect_authenticate(&qc.secret).await;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            Err(seerr::Error::Unauthorized)
        }
        .await;
        run_ui(move |s, ui| match result {
            Ok((client, user)) => finish_connect(s, ui, client, user),
            Err(e @ (seerr::Error::Http(_) | seerr::Error::Url(_))) => {
                let settings = ui.global::<SettingsState>();
                settings.set_seerr_busy(false);
                settings.set_seerr_status(error_text(&e).into());
            }
            Err(e) => {
                tracing::info!("Seerr-Anmeldung per Quick Connect nicht möglich: {e}");
                let settings = ui.global::<SettingsState>();
                settings.set_seerr_busy(false);
                settings.set_seerr_need_password(true);
                settings.set_seerr_status(
                    "Automatische Anmeldung nicht möglich (Quick Connect ist auf dem Server vermutlich aus). Bitte das Passwort deines Jellyfin-Benutzers eingeben."
                        .into(),
                );
            }
        });
    });
}

/// Verbinden mit Jellyfin-Benutzername und -Passwort.
pub fn connect_password(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = new_client(ui) else { return };
    let settings = ui.global::<SettingsState>();
    let password = settings.get_seerr_password().to_string();
    let username = state.config.borrow().user_name.clone().unwrap_or_default();
    settings.set_seerr_busy(true);
    settings.set_seerr_status("Melde an …".into());
    state.rt.spawn(async move {
        let result = client.login_jellyfin(&username, &password).await;
        run_ui(move |s, ui| match result {
            Ok((client, user)) => finish_connect(s, ui, client, user),
            Err(e) => {
                let settings = ui.global::<SettingsState>();
                settings.set_seerr_busy(false);
                settings.set_seerr_status(
                    match e {
                        seerr::Error::Unauthorized | seerr::Error::Forbidden => {
                            "Anmeldung abgelehnt. Stimmt das Passwort, und darf dein Benutzer Seerr nutzen?".into()
                        }
                        other => error_text(&other),
                    }
                    .into(),
                );
            }
        });
    });
}

pub fn disconnect(state: &Rc<AppState>, ui: &AppWindow) {
    if let Some(client) = state.seerr.borrow().clone() {
        state
            .seerr_tokens
            .delete(&client.address(), &user_id(state));
        state.rt.spawn(async move {
            let _ = client.logout().await;
        });
    }
    state.config.borrow_mut().seerr_url = None;
    state.save_config();
    set_connected(state, ui, None, "Nicht verbunden.");
}

/// Füllt die Einstellungsseite.
pub fn settings_entered(state: &Rc<AppState>, ui: &AppWindow) {
    let settings = ui.global::<SettingsState>();
    settings.set_version(env!("CARGO_PKG_VERSION").into());
    settings.set_discord_enabled(state.config.borrow().discord_presence.unwrap_or(true));
    settings.set_normalize_audio(state.config.borrow().normalize_audio.unwrap_or(false));
    settings.set_cache_images(state.config.borrow().cache_all_images.unwrap_or(false));
    settings.set_log_path(state.paths.log_file().to_string_lossy().into_owned().into());
    crate::prefetch::update_size(state, ui);
}

fn card_for(r: &SearchResult) -> ItemCard {
    let kind = match r.media_type {
        MediaType::Movie => "Film",
        MediaType::Tv => "Serie",
    };
    let subtitle = match r.year {
        Some(y) => format!("{y} · {kind}"),
        None => kind.to_string(),
    };
    let badge = match r.availability.label() {
        "" => "Fehlt",
        l => l,
    };
    ItemCard {
        id: card_id(r).into(),
        title: r.title.clone().into(),
        subtitle: subtitle.into(),
        overview: r.overview.clone().into(),
        kind: match r.media_type {
            MediaType::Movie => "SeerrMovie",
            MediaType::Tv => "SeerrTv",
        }
        .into(),
        badge: badge.into(),
        ..Default::default()
    }
}

fn card_id(r: &SearchResult) -> String {
    format!("seerr-{}-{}", r.media_type.as_str(), r.tmdb_id)
}

/// Sucht parallel zur Jellyfin-Suche bei Seerr nach fehlenden Titeln.
pub fn search(state: &Rc<AppState>, ui: &AppWindow, term: &str, generation: u64) {
    let s = ui.global::<SearchState>();
    let client = state.seerr.borrow().clone();
    let Some(client) = client.filter(|_| term.chars().count() >= 2) else {
        state.search.borrow_mut().seerr_items.clear();
        state.seerr_model.set_vec(Vec::new());
        s.set_seerr_loading(false);
        s.set_seerr_status("".into());
        return;
    };
    s.set_seerr_loading(true);
    let term = term.to_string();
    state.rt.spawn(async move {
        let result = client.search(&term, LANGUAGE).await;
        run_ui(move |st, ui| {
            if st.search.borrow().generation != generation {
                return;
            }
            let s = ui.global::<SearchState>();
            s.set_seerr_loading(false);
            match result {
                Ok(results) => {
                    let missing: Vec<SearchResult> = results
                        .into_iter()
                        .filter(|r| r.availability != Availability::Available)
                        .collect();
                    s.set_seerr_status(if missing.is_empty() {
                        "Seerr kennt keine weiteren passenden Titel.".into()
                    } else {
                        "".into()
                    });
                    st.seerr_model
                        .set_vec(missing.iter().map(card_for).collect::<Vec<_>>());
                    load_posters(st, PosterTarget::Search(generation), &missing);
                    st.search.borrow_mut().seerr_items = missing;
                }
                Err(seerr::Error::Unauthorized) => {
                    set_connected(
                        st,
                        ui,
                        None,
                        "Die Seerr-Sitzung ist abgelaufen. Bitte in den Einstellungen neu verbinden.",
                    );
                    ui.global::<SearchState>().set_seerr_enabled(false);
                }
                Err(e) => {
                    st.seerr_model.set_vec(Vec::new());
                    s.set_seerr_status(format!("Seerr-Suche fehlgeschlagen: {}", error_text(&e)).into());
                }
            }
        });
    });
}

/// Wohin geladene Poster gehören; im UI-Thread wird geprüft, ob die
/// Ergebnisse noch angezeigt werden.
#[derive(Clone, Copy)]
enum PosterTarget {
    Search(u64),
    Person(u64),
}

impl PosterTarget {
    fn model(self, state: &AppState) -> Option<Rc<VecModel<ItemCard>>> {
        match self {
            Self::Search(g) if state.search.borrow().generation == g => {
                Some(state.seerr_model.clone())
            }
            Self::Person(g) if state.person.borrow().generation == g => {
                Some(state.person_missing_model.clone())
            }
            _ => None,
        }
    }
}

/// Lädt die Poster von TMDB (über die Adresse, die Seerr liefert; ohne
/// Jellyfin- oder Seerr-Zugangsdaten) in die Karten eines Modells.
fn load_posters(state: &Rc<AppState>, target: PosterTarget, results: &[SearchResult]) {
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    for (index, r) in results.iter().enumerate() {
        let Some(url) = r.poster_url() else { continue };
        let id = card_id(r);
        let client = client.clone();
        let limit = state.image_limit.clone();
        let cache_file = state.paths.image_cache_dir().join(format!(
            "tmdb_{}",
            url.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        ));
        state.rt.spawn(async move {
            let _permit = limit.acquire_owned().await;
            let bytes = match tokio::fs::read(&cache_file).await {
                Ok(b) => Some(b),
                Err(_) => match client.fetch_poster(&url).await {
                    Ok(b) => {
                        let _ = tokio::fs::write(&cache_file, &b).await;
                        Some(b)
                    }
                    Err(e) => {
                        tracing::debug!("Poster nicht geladen ({url}): {e}");
                        None
                    }
                },
            };
            let Some(bytes) = bytes else { return };
            let pixels =
                tokio::task::spawn_blocking(move || images::decode(&bytes, images::CARD_HEIGHT))
                    .await
                    .ok()
                    .flatten();
            let Some(pixels) = pixels else { return };
            run_ui(move |s, ui| {
                let Some(model) = target.model(s) else {
                    return;
                };
                let image = slint::Image::from_rgba8(pixels);
                cards::set_image(&model, index, &id, image.clone());
                let search = ui.global::<SearchState>();
                if search.get_request_open() && search.get_request_card().id.as_str() == id {
                    let mut card = search.get_request_card();
                    card.image = image;
                    card.has_image = true;
                    search.set_request_card(card);
                }
            });
        });
    }
}

/// Öffnet den Anfrage-Dialog für einen fehlenden Titel aus der Suche.
pub fn open(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let index = index.max(0) as usize;
    let item = state.search.borrow().seerr_items.get(index).cloned();
    if let (Some(item), Some(card)) = (item, state.seerr_model.row_data(index)) {
        open_dialog(state, ui, item, card);
    }
}

/// Öffnet den Anfrage-Dialog für einen fehlenden Titel einer Person.
pub fn open_person_missing(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let index = index.max(0) as usize;
    let item = state.person.borrow().missing.get(index).cloned();
    if let (Some(item), Some(card)) = (item, state.person_missing_model.row_data(index)) {
        open_dialog(state, ui, item, card);
    }
}

fn open_dialog(state: &Rc<AppState>, ui: &AppWindow, item: SearchResult, card: ItemCard) {
    let s = ui.global::<SearchState>();
    s.set_request_card(card);
    s.set_request_busy(false);
    show_availability(ui, &item);
    state.search.borrow_mut().request_item = Some(item);
    s.set_request_open(true);
}

fn show_availability(ui: &AppWindow, item: &SearchResult) {
    let s = ui.global::<SearchState>();
    let a = item.availability;
    s.set_request_possible(a.requestable());
    s.set_request_state(a.label().into());
    s.set_request_info(
        match a {
            Availability::PartiallyAvailable => {
                "Einige Staffeln sind schon da. Angefragt werden die fehlenden."
            }
            Availability::Pending => "Schon angefragt, wartet auf Freigabe.",
            Availability::Processing => "Freigegeben, wird gerade geladen.",
            _ if item.media_type == MediaType::Tv => "Angefragt werden alle Staffeln.",
            _ => "",
        }
        .into(),
    );
}

pub fn send_request(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(item) = state.search.borrow().request_item.clone() else {
        return;
    };
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    let s = ui.global::<SearchState>();
    s.set_request_busy(true);
    let id = card_id(&item);
    state.rt.spawn(async move {
        let result = client.request_media(item.media_type, item.tmdb_id).await;
        run_ui(move |st, ui| {
            let s = ui.global::<SearchState>();
            s.set_request_busy(false);
            match result {
                Ok(()) => {
                    tracing::info!("Bei Seerr angefragt: {}", item.title);
                    let mut updated = item.clone();
                    updated.availability = Availability::Pending;
                    let mark = |entry: &mut SearchResult| {
                        if card_id(entry) == id {
                            entry.availability = Availability::Pending;
                        }
                    };
                    st.search.borrow_mut().seerr_items.iter_mut().for_each(mark);
                    st.person.borrow_mut().missing.iter_mut().for_each(mark);
                    if let Some(entry) = st.search.borrow_mut().request_item.as_mut() {
                        mark(entry);
                    }
                    cards::update_cards(&st.seerr_model, &id, |c| c.badge = "Angefragt".into());
                    cards::update_cards(&st.person_missing_model, &id, |c| {
                        c.badge = "Angefragt".into()
                    });
                    if s.get_request_card().id.as_str() == id {
                        show_availability(ui, &updated);
                        s.set_request_state("Angefragt".into());
                        s.set_request_info(
                            "Erledigt. Sobald der Titel da ist, erscheint er in deiner Bibliothek."
                                .into(),
                        );
                    }
                }
                Err(e) => {
                    let text = match e {
                        seerr::Error::Forbidden => {
                            "Dein Benutzer darf bei Seerr nichts anfragen.".to_string()
                        }
                        seerr::Error::Status { status: 409, .. } => {
                            "Dieser Titel ist schon angefragt.".to_string()
                        }
                        other => format!("Anfrage fehlgeschlagen: {}", error_text(&other)),
                    };
                    s.set_request_info(text.into());
                }
            }
        });
    });
}

pub fn close_request(state: &Rc<AppState>, ui: &AppWindow) {
    state.search.borrow_mut().request_item = None;
    ui.global::<SearchState>().set_request_open(false);
}

/// Für das Suchfeld: Seerr-Modell an die Oberfläche hängen.
pub fn attach(state: &Rc<AppState>, ui: &AppWindow) {
    ui.global::<SearchState>()
        .set_seerr_results(ModelRc::from(state.seerr_model.clone()));
}

/// Personenseite: fehlende Filme und Serien der Person bei Seerr suchen.
pub fn person_missing(
    state: &Rc<AppState>,
    ui: &AppWindow,
    person: &jf_api::models::BaseItemDto,
    generation: u64,
) {
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    let p = ui.global::<crate::PersonState>();
    p.set_seerr_enabled(true);
    p.set_seerr_loading(true);
    let tmdb = person
        .provider_ids
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("tmdb"))
        .and_then(|(_, v)| v.parse::<i64>().ok());
    let name = person.name.clone();
    state.rt.spawn(async move {
        let result: seerr::Result<Option<Vec<SearchResult>>> = async {
            let id = match tmdb {
                Some(id) => Some(id),
                // Ohne TMDB-Kennung in Jellyfin: über den Namen suchen.
                None => client
                    .search_people(&name, LANGUAGE)
                    .await?
                    .into_iter()
                    .find(|p| p.name.eq_ignore_ascii_case(&name))
                    .map(|p| p.tmdb_id),
            };
            match id {
                Some(id) => Ok(Some(client.person_credits(id, LANGUAGE).await?)),
                None => Ok(None),
            }
        }
        .await;
        run_ui(move |st, ui| {
            if st.person.borrow().generation != generation {
                return;
            }
            let p = ui.global::<crate::PersonState>();
            p.set_seerr_loading(false);
            match result {
                Ok(Some(credits)) => {
                    let missing: Vec<SearchResult> = credits
                        .into_iter()
                        .filter(|r| r.availability != Availability::Available)
                        .collect();
                    p.set_seerr_status(if missing.is_empty() {
                        "Alles von dieser Person ist schon da oder Seerr kennt nichts weiter.".into()
                    } else {
                        "".into()
                    });
                    st.person_missing_model
                        .set_vec(missing.iter().map(card_for).collect::<Vec<_>>());
                    load_posters(st, PosterTarget::Person(generation), &missing);
                    st.person.borrow_mut().missing = missing;
                }
                Ok(None) => p.set_seerr_status("Seerr kennt diese Person nicht.".into()),
                Err(seerr::Error::Unauthorized) => {
                    set_connected(
                        st,
                        ui,
                        None,
                        "Die Seerr-Sitzung ist abgelaufen. Bitte in den Einstellungen neu verbinden.",
                    );
                    p.set_seerr_enabled(false);
                }
                Err(e) => p.set_seerr_status(
                    format!("Seerr-Abfrage fehlgeschlagen: {}", error_text(&e)).into(),
                ),
            }
        });
    });
}
