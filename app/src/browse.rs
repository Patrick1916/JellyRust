//! Bibliotheken, Raster der Einträge, Navigation.

use std::rc::Rc;

use jf_api::ItemsQuery;
use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{Model, ModelRc, SharedString, VecModel};

use crate::state::{AppState, View, ViewKind, run_ui};
use crate::{AppWindow, ItemCard, LibraryEntry, images, playback, util};

/// Einträge pro Seite beim Nachladen großer Bibliotheken.
const FIRST_PAGE: u32 = 120;
const PAGE: u32 = 400;

/// Sammlungstypen, die ein reiner Video-Player anzeigt.
fn is_video_library(item: &BaseItemDto) -> bool {
    !matches!(
        item.collection_type.as_deref(),
        Some("music" | "books" | "livetv" | "photos" | "playlists" | "audiobooks" | "trailers")
    )
}

pub fn card_for(item: &BaseItemDto) -> ItemCard {
    let runtime = item
        .run_time_ticks
        .map(jf_api::ticks_to_seconds)
        .filter(|s| *s > 0.0);
    let (title, subtitle) = match item.kind {
        BaseItemKind::Episode => {
            let code = match (item.parent_index_number, item.index_number) {
                (Some(s), Some(e)) => format!("S{s}:F{e}"),
                (None, Some(e)) => format!("Folge {e}"),
                _ => String::new(),
            };
            let mut parts = vec![];
            if !code.is_empty() {
                parts.push(code);
            }
            if let Some(r) = runtime {
                parts.push(util::format_runtime(r));
            }
            (item.name.clone(), parts.join(" · "))
        }
        BaseItemKind::Series => {
            let mut parts = vec![];
            if let Some(y) = item.production_year {
                parts.push(y.to_string());
            }
            parts.push("Serie".into());
            (item.name.clone(), parts.join(" · "))
        }
        BaseItemKind::Season => (
            item.name.clone(),
            item.series_name.clone().unwrap_or_default(),
        ),
        _ => {
            let mut parts = vec![];
            if let Some(y) = item.production_year {
                parts.push(y.to_string());
            }
            if let Some(r) = runtime {
                parts.push(util::format_runtime(r));
            }
            (item.name.clone(), parts.join(" · "))
        }
    };
    let data = item.user_data.as_ref();
    let played = data.is_some_and(|d| d.played);
    let progress = data
        .filter(|d| !d.played && d.playback_position_ticks > 0)
        .and_then(|d| d.played_percentage)
        .map(|p| (p / 100.0).clamp(0.0, 1.0) as f32)
        .unwrap_or(0.0);
    ItemCard {
        id: item.id.clone().into(),
        title: title.into(),
        subtitle: subtitle.into(),
        kind: item.kind.as_str().into(),
        poster: Default::default(),
        has_poster: false,
        played,
        progress,
    }
}

/// Setzt alles zurück (z. B. nach dem Abmelden).
pub fn clear(state: &Rc<AppState>) {
    let mut b = state.browse.borrow_mut();
    b.generation += 1;
    b.libraries.clear();
    b.selected_library = None;
    b.stack.clear();
    b.items.clear();
    drop(b);
    state.items_model.set_vec(Vec::new());
    images::reset(state);
    if let Some(ui) = state.ui.upgrade() {
        ui.set_libraries(ModelRc::new(VecModel::from(Vec::<LibraryEntry>::new())));
        ui.set_selected_library(-1);
        ui.set_heading("".into());
        ui.set_total_count(0);
    }
}

pub fn load_libraries(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    ui.set_loading(true);
    ui.set_browse_status("".into());
    state.rt.spawn(async move {
        let result = client.user_views().await;
        run_ui(move |s, ui| {
            ui.set_loading(false);
            match result {
                Ok(views) => {
                    let libs: Vec<BaseItemDto> =
                        views.items.into_iter().filter(is_video_library).collect();
                    let entries: Vec<LibraryEntry> = libs
                        .iter()
                        .map(|l| LibraryEntry {
                            id: l.id.clone().into(),
                            name: l.name.clone().into(),
                            kind: l.collection_type.clone().unwrap_or_default().into(),
                        })
                        .collect();
                    ui.set_libraries(ModelRc::new(VecModel::from(entries)));
                    let empty = libs.is_empty();
                    s.browse.borrow_mut().libraries = libs;
                    if empty {
                        ui.set_browse_status("Keine Film- oder Serienbibliothek gefunden.".into());
                    } else {
                        let keep = s.browse.borrow().selected_library.unwrap_or(0);
                        select_library(s, ui, keep);
                    }
                }
                Err(e) => ui.set_browse_status(
                    format!("Bibliotheken konnten nicht geladen werden: {e}").into(),
                ),
            }
        });
    });
}

pub fn select_library(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let lib = {
        let b = state.browse.borrow();
        match b.libraries.get(index) {
            Some(l) => l.clone(),
            None => return,
        }
    };
    {
        let mut b = state.browse.borrow_mut();
        b.selected_library = Some(index);
        b.stack.clear();
    }
    ui.set_selected_library(index as i32);
    push_view(
        state,
        ui,
        View {
            kind: ViewKind::Library {
                id: lib.id.clone(),
                collection_type: lib.collection_type.clone(),
            },
            title: lib.name.clone(),
        },
    );
}

fn push_view(state: &Rc<AppState>, ui: &AppWindow, view: View) {
    state.browse.borrow_mut().stack.push(view);
    show_current(state, ui);
}

pub fn go_back(state: &Rc<AppState>, ui: &AppWindow) {
    {
        let mut b = state.browse.borrow_mut();
        if b.stack.len() <= 1 {
            return;
        }
        b.stack.pop();
    }
    show_current(state, ui);
}

pub fn reload(state: &Rc<AppState>, ui: &AppWindow) {
    if state.browse.borrow().libraries.is_empty() {
        load_libraries(state, ui);
    } else {
        show_current(state, ui);
    }
}

fn query_for(kind: &ViewKind) -> ItemsQuery {
    match kind {
        ViewKind::Library {
            id,
            collection_type,
        } => {
            let mut q = ItemsQuery::library(id.clone());
            match collection_type.as_deref() {
                Some("movies") => q.include_item_types = vec![BaseItemKind::Movie],
                Some("tvshows") => q.include_item_types = vec![BaseItemKind::Series],
                Some("boxsets") => {
                    q.include_item_types = vec![BaseItemKind::BoxSet];
                    q.recursive = false;
                }
                Some("movies,tvshows") | None => {}
                // Heimvideos und gemischte Ordner: Ordnerstruktur zeigen
                _ => {
                    q.include_item_types.clear();
                    q.recursive = false;
                }
            }
            q
        }
        ViewKind::Folder { id } => ItemsQuery {
            parent_id: Some(id.clone()),
            recursive: false,
            sort_by: vec!["SortName".into()],
            fields: vec!["PrimaryImageAspectRatio".into()],
            ..Default::default()
        },
        ViewKind::Series { .. } => unreachable!("Serien werden über /Shows geladen"),
    }
}

/// Lädt die oberste Ansicht des Stapels neu.
fn show_current(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    let (view, depth) = {
        let b = state.browse.borrow();
        match b.stack.last() {
            Some(v) => (v.clone(), b.stack.len()),
            None => return,
        }
    };
    let generation = {
        let mut b = state.browse.borrow_mut();
        b.generation += 1;
        b.items.clear();
        b.generation
    };
    state.items_model.set_vec(Vec::new());
    images::reset(state);
    ui.set_heading(view.title.clone().into());
    ui.set_can_go_back(depth > 1);
    ui.set_total_count(0);
    ui.set_browse_status("".into());
    ui.set_loading(true);
    ui.set_poster_aspect(if matches!(view.kind, ViewKind::Series { .. }) {
        0.5625
    } else {
        1.5
    });

    state.rt.spawn(async move {
        if let ViewKind::Series { id } = &view.kind {
            let result = client.episodes(id).await;
            run_ui(move |s, ui| {
                ui.set_loading(false);
                match result {
                    Ok(r) => append_items(s, ui, generation, r.items, r.total_record_count),
                    Err(e) => show_error(s, ui, generation, e),
                }
            });
            return;
        }

        let query = query_for(&view.kind);
        let mut start = 0u32;
        let mut page = FIRST_PAGE;
        loop {
            let result = client.items(&query.clone().page(start, page)).await;
            match result {
                Ok(r) => {
                    let n = r.items.len() as u32;
                    let total = r.total_record_count;
                    let done = n == 0 || start + n >= total;
                    run_ui(move |s, ui| append_items(s, ui, generation, r.items, total));
                    if done {
                        break;
                    }
                    start += n;
                    page = PAGE;
                }
                Err(e) => {
                    run_ui(move |s, ui| show_error(s, ui, generation, e));
                    break;
                }
            }
        }
        run_ui(move |s, ui| {
            if s.browse.borrow().generation == generation {
                ui.set_loading(false);
            }
        });
    });
}

fn show_error(state: &Rc<AppState>, ui: &AppWindow, generation: u64, e: jf_api::Error) {
    if state.browse.borrow().generation != generation {
        return;
    }
    ui.set_loading(false);
    ui.set_browse_status(format!("Laden fehlgeschlagen: {e}").into());
}

fn append_items(
    state: &Rc<AppState>,
    ui: &AppWindow,
    generation: u64,
    items: Vec<BaseItemDto>,
    total: u32,
) {
    if state.browse.borrow().generation != generation {
        return;
    }
    let first_new = state.items_model.row_count();
    for item in &items {
        state.items_model.push(card_for(item));
    }
    let empty = {
        let mut b = state.browse.borrow_mut();
        b.items.extend(items);
        b.items.is_empty()
    };
    ui.set_total_count(total.max(state.items_model.row_count() as u32) as i32);
    if empty {
        ui.set_browse_status("Hier gibt es noch nichts.".into());
    }
    // Erste Seite: die ersten Bilder sofort laden, ohne auf das Scrollen zu warten.
    if first_new == 0 {
        images::visible_range(state, 0, 40);
    } else {
        images::refresh(state);
    }
}

pub fn open_item(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let item = match state.browse.borrow().items.get(index) {
        Some(i) => i.clone(),
        None => return,
    };
    match item.kind {
        k if k.is_playable() => {
            // Bei Folgen werden die nachfolgenden Folgen der Liste zur Warteschlange.
            let queue = if k == BaseItemKind::Episode {
                state
                    .browse
                    .borrow()
                    .items
                    .iter()
                    .skip(index + 1)
                    .filter(|i| i.kind.is_playable())
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };
            playback::play(state, ui, item, queue);
        }
        BaseItemKind::Series => push_view(
            state,
            ui,
            View {
                kind: ViewKind::Series {
                    id: item.id.clone(),
                },
                title: item.name.clone(),
            },
        ),
        _ if item.is_folder.unwrap_or(true) => push_view(
            state,
            ui,
            View {
                kind: ViewKind::Folder {
                    id: item.id.clone(),
                },
                title: item.name.clone(),
            },
        ),
        _ => {}
    }
}

/// Aktualisiert nach der Wiedergabe den Fortschrittsbalken einer Karte und die
/// gespeicherte Position (für das nächste Fortsetzen).
pub fn update_progress(state: &Rc<AppState>, item_id: &str, position: f64, duration: f64) {
    let fraction = if duration > 0.0 {
        position / duration
    } else {
        0.0
    };
    if let Some(item) = state
        .browse
        .borrow_mut()
        .items
        .iter_mut()
        .find(|i| i.id == item_id)
    {
        let data = item.user_data.get_or_insert_with(Default::default);
        if fraction > 0.9 {
            data.played = true;
            data.playback_position_ticks = 0;
        } else if fraction > 0.01 {
            data.playback_position_ticks = jf_api::seconds_to_ticks(position);
            data.played_percentage = Some(fraction * 100.0);
        }
    }
    let model = &state.items_model;
    let id = SharedString::from(item_id);
    for i in 0..model.row_count() {
        if let Some(mut card) = model.row_data(i)
            && card.id == id
        {
            let fraction = if duration > 0.0 {
                (position / duration) as f32
            } else {
                0.0
            };
            if fraction > 0.9 {
                card.played = true;
                card.progress = 0.0;
            } else if fraction > 0.01 {
                card.progress = fraction;
            }
            model.set_row_data(i, card);
            break;
        }
    }
}
