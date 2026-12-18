//! Seerr: Verbindung in den Einstellungen, fehlende Titel in der Suche und
//! Anfragen. Angemeldet wird mit dem Jellyfin-Benutzer, bevorzugt per Quick
//! Connect, den die App mit ihrer eigenen Jellyfin-Sitzung bestätigt; sonst
//! mit dem Jellyfin-Passwort.

use std::rc::Rc;
use std::time::Duration;

use seerr::{
    Availability, MediaType, RequestOptions, SearchResult, SeasonInfo, Server, ServerDetails,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, ItemCard, RequestChoice, SearchState, SettingsState, cards, images};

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

/// Auswahl im Anfrage-Dialog.
#[derive(Default)]
pub struct RequestForm {
    /// Zählt hoch bei jedem Öffnen bzw. Serverwechsel; späte Antworten
    /// für einen anderen Stand werden verworfen.
    generation: u64,
    user: Option<seerr::User>,
    /// Alle Radarr- bzw. Sonarr-Server.
    servers: Vec<Server>,
    /// Davon die zur gewählten Qualität (normal / 4K) passenden.
    shown_servers: Vec<Server>,
    details: Option<ServerDetails>,
    seasons: Vec<SeasonInfo>,
    season_on: Vec<bool>,
    tag_on: Vec<bool>,
}

impl RequestForm {
    fn advanced(&self) -> bool {
        self.user.as_ref().is_some_and(|u| u.can_choose_options())
    }
}

fn open_dialog(state: &Rc<AppState>, ui: &AppWindow, item: SearchResult, card: ItemCard) {
    let s = ui.global::<SearchState>();
    s.set_request_card(card);
    s.set_request_busy(false);
    show_availability(ui, &item);
    let possible = item.availability.requestable();
    state.search.borrow_mut().request_item = Some(item.clone());
    reset_options(state, ui);
    s.set_request_open(true);
    if possible {
        load_options(state, ui, item);
    }
}

fn reset_options(state: &Rc<AppState>, ui: &AppWindow) {
    let generation = {
        let mut search = state.search.borrow_mut();
        let generation = search.request.generation + 1;
        search.request = RequestForm {
            generation,
            ..Default::default()
        };
        generation
    };
    let _ = generation;
    let s = ui.global::<SearchState>();
    s.set_request_options_loading(false);
    s.set_request_seasons(ModelRc::new(VecModel::from(Vec::<RequestChoice>::new())));
    s.set_request_can_4k(false);
    s.set_request_4k(false);
    s.set_request_advanced(false);
    let empty = || ModelRc::new(VecModel::from(Vec::<SharedString>::new()));
    s.set_request_servers(empty());
    s.set_request_profiles(empty());
    s.set_request_folders(empty());
    s.set_request_languages(empty());
    s.set_request_tags(ModelRc::new(VecModel::from(Vec::<RequestChoice>::new())));
}

/// Lädt, was der Benutzer bei der Anfrage wählen kann: Staffeln (Serien),
/// 4K und, mit der Berechtigung dazu, Server, Profil, Zielordner und Tags.
fn load_options(state: &Rc<AppState>, ui: &AppWindow, item: SearchResult) {
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    let generation = state.search.borrow().request.generation;
    ui.global::<SearchState>().set_request_options_loading(true);
    state.rt.spawn(async move {
        let user = client.me().await.ok();
        let servers = client.servers(item.media_type).await.unwrap_or_else(|e| {
            tracing::info!("Seerr-Server nicht abrufbar: {e}");
            Vec::new()
        });
        let seasons = match item.media_type {
            MediaType::Tv => client
                .tv_seasons(item.tmdb_id, LANGUAGE)
                .await
                .unwrap_or_else(|e| {
                    tracing::info!("Staffeln aus Seerr nicht geladen: {e}");
                    Vec::new()
                }),
            MediaType::Movie => Vec::new(),
        };
        run_ui(move |st, ui| {
            if st.search.borrow().request.generation != generation {
                return;
            }
            let s = ui.global::<SearchState>();
            s.set_request_options_loading(false);
            let can_4k = user
                .as_ref()
                .is_some_and(|u| u.can_request_4k(item.media_type))
                && servers.iter().any(|sv| sv.is4k);
            {
                let mut search = st.search.borrow_mut();
                let form = &mut search.request;
                form.user = user;
                form.servers = servers;
                form.season_on = seasons
                    .iter()
                    .map(|x| x.number > 0 && x.requestable(false))
                    .collect();
                form.seasons = seasons;
            }
            s.set_request_can_4k(can_4k);
            s.set_request_advanced(st.search.borrow().request.advanced());
            show_seasons(st, ui);
            choose_quality(st, ui, item.media_type);
        });
    });
}

/// Staffel-Chips nach dem Stand in der gewählten Qualität.
fn show_seasons(state: &Rc<AppState>, ui: &AppWindow) {
    let is4k = ui.global::<SearchState>().get_request_4k();
    let search = state.search.borrow();
    let form = &search.request;
    let chips: Vec<RequestChoice> = form
        .seasons
        .iter()
        .zip(&form.season_on)
        .map(|(x, on)| {
            let (status, requested) = if is4k {
                (x.status_4k, x.requested_4k)
            } else {
                (x.status, x.requested)
            };
            let enabled = x.requestable(is4k);
            let note = if requested && enabled {
                ""
            } else if requested {
                "angefragt"
            } else {
                match status {
                    Availability::Available => "da",
                    Availability::PartiallyAvailable => "teils da",
                    Availability::Pending => "angefragt",
                    Availability::Processing => "wird geladen",
                    _ => "",
                }
            };
            // Kurz halten, damit viele Staffeln in eine Zeile passen.
            let label = if x.number == 0 {
                "Specials".to_string()
            } else {
                x.number.to_string()
            };
            RequestChoice {
                label: label.into(),
                on: *on && enabled,
                enabled,
                note: note.into(),
            }
        })
        .collect();
    ui.global::<SearchState>()
        .set_request_seasons(ModelRc::new(VecModel::from(chips)));
}

/// Server zur gewählten Qualität (normal / 4K) anbieten, Standard vorwählen.
fn choose_quality(state: &Rc<AppState>, ui: &AppWindow, media_type: MediaType) {
    let s = ui.global::<SearchState>();
    let is4k = s.get_request_4k();
    let (names, selected, advanced) = {
        let mut search = state.search.borrow_mut();
        let form = &mut search.request;
        form.shown_servers = form
            .servers
            .iter()
            .filter(|sv| sv.is4k == is4k)
            .cloned()
            .collect();
        let selected = form
            .shown_servers
            .iter()
            .position(|sv| sv.is_default)
            .unwrap_or(0);
        let names: Vec<SharedString> = form
            .shown_servers
            .iter()
            .map(|sv| {
                if sv.is_default {
                    format!("{} (Standard)", sv.name)
                } else {
                    sv.name.clone()
                }
                .into()
            })
            .collect();
        (names, selected, form.advanced())
    };
    s.set_request_servers(ModelRc::new(VecModel::from(names)));
    s.set_request_server(selected as i32);
    if advanced {
        load_server(state, ui, media_type);
    }
}

/// Profile, Zielordner, Sprachprofile und Tags des gewählten Servers.
fn load_server(state: &Rc<AppState>, ui: &AppWindow, media_type: MediaType) {
    let s = ui.global::<SearchState>();
    let index = s.get_request_server().max(0) as usize;
    let (server, generation) = {
        let mut search = state.search.borrow_mut();
        let form = &mut search.request;
        form.generation += 1;
        form.details = None;
        (form.shown_servers.get(index).cloned(), form.generation)
    };
    let empty = || ModelRc::new(VecModel::from(Vec::<SharedString>::new()));
    s.set_request_profiles(empty());
    s.set_request_folders(empty());
    s.set_request_languages(empty());
    s.set_request_tags(ModelRc::new(VecModel::from(Vec::<RequestChoice>::new())));
    let Some(server) = server else { return };
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    s.set_request_options_loading(true);
    state.rt.spawn(async move {
        let result = client.server_details(media_type, server.id).await;
        run_ui(move |st, ui| {
            if st.search.borrow().request.generation != generation {
                return;
            }
            let s = ui.global::<SearchState>();
            s.set_request_options_loading(false);
            let details = match result {
                Ok(d) => d,
                Err(e) => {
                    tracing::info!("Seerr-Serverdetails nicht geladen: {e}");
                    return;
                }
            };
            show_server(st, ui, details);
        });
    });
}

fn show_server(state: &Rc<AppState>, ui: &AppWindow, details: ServerDetails) {
    let s = ui.global::<SearchState>();
    let sv = &details.server;
    let profiles: Vec<SharedString> = details
        .profiles
        .iter()
        .map(|p| SharedString::from(p.name.as_str()))
        .collect();
    let profile = sv
        .active_profile_id
        .and_then(|id| details.profiles.iter().position(|p| p.id == id))
        .unwrap_or(0);
    let folders: Vec<SharedString> = details
        .root_folders
        .iter()
        .map(|f| match f.free_space {
            Some(b) if b > 0 => format!("{} ({} frei)", f.path, format_bytes(b)).into(),
            _ => f.path.clone().into(),
        })
        .collect();
    let folder = sv
        .active_directory
        .as_ref()
        .and_then(|dir| details.root_folders.iter().position(|f| &f.path == dir))
        .unwrap_or(0);
    let languages: Vec<SharedString> = details
        .language_profiles
        .iter()
        .flatten()
        .map(|p| SharedString::from(p.name.as_str()))
        .collect();
    let language = sv
        .active_language_profile_id
        .and_then(|id| {
            details
                .language_profiles
                .iter()
                .flatten()
                .position(|p| p.id == id)
        })
        .unwrap_or(0);
    let tag_on: Vec<bool> = details
        .tags
        .iter()
        .map(|t| sv.active_tags.contains(&t.id))
        .collect();
    s.set_request_profiles(ModelRc::new(VecModel::from(profiles)));
    s.set_request_profile(profile as i32);
    s.set_request_folders(ModelRc::new(VecModel::from(folders)));
    s.set_request_folder(folder as i32);
    s.set_request_languages(ModelRc::new(VecModel::from(languages)));
    s.set_request_language(language as i32);
    let mut search = state.search.borrow_mut();
    search.request.tag_on = tag_on;
    search.request.details = Some(details);
    drop(search);
    show_tags(state, ui);
}

fn show_tags(state: &Rc<AppState>, ui: &AppWindow) {
    let search = state.search.borrow();
    let form = &search.request;
    let chips: Vec<RequestChoice> = form
        .details
        .iter()
        .flat_map(|d| d.tags.iter())
        .zip(&form.tag_on)
        .map(|(t, on)| RequestChoice {
            label: t.label.clone().into(),
            on: *on,
            enabled: true,
            note: "".into(),
        })
        .collect();
    ui.global::<SearchState>()
        .set_request_tags(ModelRc::new(VecModel::from(chips)));
}

fn format_bytes(bytes: i64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1000.0).replace('.', ",")
    } else {
        format!("{gb:.0} GB")
    }
}

pub fn toggle_season(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(on) = state
        .search
        .borrow_mut()
        .request
        .season_on
        .get_mut(index.max(0) as usize)
    {
        *on = !*on;
    }
    show_seasons(state, ui);
}

pub fn toggle_tag(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(on) = state
        .search
        .borrow_mut()
        .request
        .tag_on
        .get_mut(index.max(0) as usize)
    {
        *on = !*on;
    }
    show_tags(state, ui);
}

/// 4K an/aus: andere Server, anderer Stand der Staffeln.
pub fn quality_changed(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(media_type) = state
        .search
        .borrow()
        .request_item
        .as_ref()
        .map(|i| i.media_type)
    else {
        return;
    };
    {
        let is4k = ui.global::<SearchState>().get_request_4k();
        let mut search = state.search.borrow_mut();
        let form = &mut search.request;
        form.season_on = form
            .seasons
            .iter()
            .map(|x| x.number > 0 && x.requestable(is4k))
            .collect();
    }
    show_seasons(state, ui);
    choose_quality(state, ui, media_type);
}

pub fn server_changed(state: &Rc<AppState>, ui: &AppWindow) {
    let media_type = state
        .search
        .borrow()
        .request_item
        .as_ref()
        .map(|i| i.media_type);
    if let Some(media_type) = media_type {
        load_server(state, ui, media_type);
    }
}

/// Was der Dialog gerade ausgewählt hat; `Err` mit Hinweis, wenn so nicht
/// angefragt werden kann.
fn chosen_options(state: &AppState, ui: &AppWindow) -> Result<RequestOptions, &'static str> {
    let s = ui.global::<SearchState>();
    let search = state.search.borrow();
    let form = &search.request;
    let is4k = s.get_request_4k();
    let mut options = RequestOptions {
        is4k,
        ..Default::default()
    };
    if !form.seasons.is_empty() {
        let selectable: Vec<&SeasonInfo> = form
            .seasons
            .iter()
            .filter(|x| x.requestable(is4k))
            .collect();
        let chosen: Vec<i32> = form
            .seasons
            .iter()
            .zip(&form.season_on)
            .filter(|(x, on)| **on && x.requestable(is4k))
            .map(|(x, _)| x.number)
            .collect();
        if chosen.is_empty() {
            return Err(if selectable.is_empty() {
                "Alle Staffeln sind schon da oder angefragt."
            } else {
                "Bitte mindestens eine Staffel auswählen."
            });
        }
        options.seasons = Some(chosen);
    }
    if form.advanced()
        && let Some(d) = &form.details
    {
        let at = |i: i32| usize::try_from(i).ok();
        options.server_id = Some(d.server.id);
        options.profile_id = at(s.get_request_profile())
            .and_then(|i| d.profiles.get(i))
            .map(|p| p.id);
        options.root_folder = at(s.get_request_folder())
            .and_then(|i| d.root_folders.get(i))
            .map(|f| f.path.clone());
        options.language_profile_id = at(s.get_request_language()).and_then(|i| {
            d.language_profiles
                .as_ref()
                .and_then(|l| l.get(i))
                .map(|p| p.id)
        });
        options.tags = d
            .tags
            .iter()
            .zip(&form.tag_on)
            .filter(|(_, on)| **on)
            .map(|(t, _)| t.id)
            .collect();
    } else if is4k {
        // Ohne erweiterte Rechte wählt Seerr den 4K-Standardserver selbst.
        options.server_id = None;
    }
    Ok(options)
}

fn show_availability(ui: &AppWindow, item: &SearchResult) {
    let s = ui.global::<SearchState>();
    let a = item.availability;
    s.set_request_possible(a.requestable());
    s.set_request_state(a.label().into());
    s.set_request_info(
        match a {
            Availability::PartiallyAvailable => {
                "Einige Staffeln sind schon da. Angefragt werden die ausgewählten."
            }
            Availability::Pending => "Schon angefragt, wartet auf Freigabe.",
            Availability::Processing => "Freigegeben, wird gerade geladen.",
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
    let options = match chosen_options(state, ui) {
        Ok(o) => o,
        Err(text) => {
            s.set_request_info(text.into());
            return;
        }
    };
    s.set_request_busy(true);
    let id = card_id(&item);
    state.rt.spawn(async move {
        let result = client
            .request_with(item.media_type, item.tmdb_id, &options)
            .await;
        run_ui(move |st, ui| {
            let s = ui.global::<SearchState>();
            s.set_request_busy(false);
            match result {
                Ok(()) => {
                    tracing::info!("Bei Seerr angefragt: {} ({options:?})", item.title);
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
                        reset_options(st, ui);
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
                            "Dein Benutzer darf bei Seerr nichts anfragen (oder nicht in 4K)."
                                .to_string()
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
    reset_options(state, ui);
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
