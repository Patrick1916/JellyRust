//! Bibliotheksraster: Laden in Seiten, Sortieren, Filtern, Bilder für den
//! sichtbaren Bereich.

use std::rc::Rc;
use std::sync::Arc;

use jf_api::ItemsQuery;
use jf_api::SortOrder;
use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, Image, Model, ModelRc};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, LibView, VisibleWindow, run_ui};
use crate::{AppWindow, LibraryState, cards};

/// Einträge pro Seite beim Nachladen großer Bibliotheken.
const FIRST_PAGE: u32 = 120;
const PAGE: u32 = 400;
/// Zusätzlich geladene Bilder vor und hinter dem sichtbaren Bereich.
const PREFETCH: usize = 24;
/// Höchstens so viele Kartenbilder bleiben im Raster.
const MAX_LOADED: usize = 240;

fn query_for(view: &LibView, sort_index: i32, unplayed_only: bool) -> ItemsQuery {
    let mut q = ItemsQuery::library(view.id.clone());
    if view.folder {
        q.include_item_types.clear();
        q.recursive = false;
    } else {
        match view.collection_type.as_deref() {
            Some("movies") => q.include_item_types = vec![BaseItemKind::Movie],
            Some("tvshows") => q.include_item_types = vec![BaseItemKind::Series],
            Some("boxsets") => {
                // Nur die Sammlungen selbst, nie die Bibliotheksordner.
                q.include_item_types = vec![BaseItemKind::BoxSet];
                q.recursive = true;
            }
            Some("movies,tvshows") | None => {}
            // Heimvideos und gemischte Ordner: Ordnerstruktur zeigen
            _ => {
                q.include_item_types.clear();
                q.recursive = false;
            }
        }
    }
    let (sort, order) = match sort_index {
        1 => ("DateCreated,SortName", SortOrder::Descending),
        2 => (
            "ProductionYear,PremiereDate,SortName",
            SortOrder::Descending,
        ),
        3 => ("CommunityRating,SortName", SortOrder::Descending),
        _ => ("SortName", SortOrder::Ascending),
    };
    q.sort_by = sort.split(',').map(String::from).collect();
    q.sort_order = order;
    if unplayed_only {
        q.filters = vec!["IsUnplayed".into()];
    }
    q
}

/// Zeigt eine Bibliothek. Ist sie schon geladen (Zurück-Navigation) und
/// `fresh` nicht gesetzt, bleibt alles samt Scrollposition stehen.
pub fn show(state: &Rc<AppState>, ui: &AppWindow, view: LibView, fresh: bool) {
    let l = ui.global::<LibraryState>();
    l.set_items(ModelRc::from(state.library_model.clone()));
    let already = state.library.borrow().view.as_ref() == Some(&view);
    if already && !fresh {
        l.set_title(view.title.clone().into());
        refresh_images(state);
        return;
    }
    if !already {
        l.set_sort_index(0);
        l.set_unplayed_only(false);
    }
    load(state, ui, view);
}

/// Lädt die aktuelle Ansicht neu (Sortierung geändert, Aktualisieren).
pub fn reload(state: &Rc<AppState>, ui: &AppWindow) {
    let view = state.library.borrow().view.clone();
    if let Some(view) = view {
        load(state, ui, view);
    }
}

fn load(state: &Rc<AppState>, ui: &AppWindow, view: LibView) {
    let Some(client) = state.client() else { return };
    let generation = state.next_generation();
    {
        let mut lib = state.library.borrow_mut();
        lib.generation = generation;
        lib.view = Some(view.clone());
        lib.items.clear();
        lib.loaded.clear();
        lib.pending.clear();
        lib.first = 0;
        lib.last = 0;
        lib.wide = false;
    }
    *state.visible.lock().unwrap() = VisibleWindow {
        generation,
        first: 0,
        last: 0,
    };
    state.library_model.set_vec(Vec::new());

    let l = ui.global::<LibraryState>();
    l.set_title(view.title.clone().into());
    l.set_total_count(0);
    l.set_status("".into());
    l.set_loading(true);
    l.set_aspect(1.5);
    l.set_scroll_y(0.0);
    l.set_show_filters(true);
    let query = query_for(&view, l.get_sort_index(), l.get_unplayed_only());
    let filtered = l.get_unplayed_only();

    state.rt.spawn(async move {
        let mut start = 0u32;
        let mut page = FIRST_PAGE;
        loop {
            match client.items(&query.clone().page(start, page)).await {
                Ok(r) => {
                    let n = r.items.len() as u32;
                    let total = r.total_record_count;
                    let done = n == 0 || start + n >= total;
                    run_ui(move |s, ui| append(s, ui, generation, r.items, total, filtered));
                    if done {
                        break;
                    }
                    start += n;
                    page = PAGE;
                }
                Err(e) => {
                    run_ui(move |s, ui| {
                        if s.library.borrow().generation != generation {
                            return;
                        }
                        let l = ui.global::<LibraryState>();
                        l.set_loading(false);
                        l.set_status(format!("Laden fehlgeschlagen: {e}").into());
                    });
                    return;
                }
            }
        }
        run_ui(move |s, ui| {
            if s.library.borrow().generation == generation {
                ui.global::<LibraryState>().set_loading(false);
            }
        });
    });
}

fn append(
    state: &Rc<AppState>,
    ui: &AppWindow,
    generation: u64,
    items: Vec<BaseItemDto>,
    total: u32,
    filtered: bool,
) {
    if state.library.borrow().generation != generation {
        return;
    }
    let first_page = state.library_model.row_count() == 0;
    for item in &items {
        state.library_model.push(cards::card_for(item));
    }
    let empty = {
        let mut lib = state.library.borrow_mut();
        lib.items.extend(items);
        lib.items.is_empty()
    };
    let l = ui.global::<LibraryState>();
    l.set_total_count(total.max(state.library_model.row_count() as u32) as i32);
    if empty {
        l.set_status(if filtered {
            "Alles gesehen. Schalte „Nur ungesehene“ aus, um alle Titel zu sehen.".into()
        } else {
            "Hier gibt es noch nichts.".into()
        });
    }
    // Erste Seite: die ersten Bilder sofort laden, ohne auf das Scrollen zu warten.
    if first_page {
        visible_range(state, 0, 40);
    } else {
        refresh_images(state);
    }
}

/// Die Oberfläche meldet, welche Einträge gerade sichtbar sind.
pub fn visible_range(state: &Rc<AppState>, first: usize, last: usize) {
    {
        let mut lib = state.library.borrow_mut();
        lib.first = first;
        lib.last = last.max(first);
    }
    refresh_images(state);
}

/// Lädt fehlende Bilder im (erweiterten) sichtbaren Bereich und gibt weit
/// entfernte wieder frei.
pub fn refresh_images(state: &Rc<AppState>) {
    let len = state.library_model.row_count();
    let (generation, from, to, wide) = {
        let lib = state.library.borrow();
        (
            lib.generation,
            lib.first.saturating_sub(PREFETCH),
            (lib.last + PREFETCH).min(len),
            lib.wide,
        )
    };
    *state.visible.lock().unwrap() = VisibleWindow {
        generation,
        first: from,
        last: to,
    };

    let wanted: Vec<(usize, BaseItemDto, ImageSpec)> = {
        let mut lib = state.library.borrow_mut();
        let list: Vec<_> = (from..to)
            .filter(|i| !lib.loaded.contains(i) && !lib.pending.contains(i))
            .filter_map(|i| {
                let item = lib.items.get(i)?;
                let spec = ImageSpec::card(item, wide)?;
                Some((i, item.clone(), spec))
            })
            .collect();
        for (i, _, _) in &list {
            lib.pending.insert(*i);
        }
        list
    };

    for (index, item, spec) in wanted {
        cards::show_placeholder(state, &state.library_model, index, &item, &spec);
        let item_id = item.id;
        let visible = state.visible.clone();
        let still_wanted: images::StillWanted = Arc::new(move || {
            let v = visible.lock().unwrap();
            v.generation == generation && index >= v.first && index < v.last
        });
        images::load(state, spec, Some(still_wanted), move |s, image| {
            apply(s, generation, index, &item_id, image)
        });
    }

    evict(state, from, to);
}

fn apply(state: &Rc<AppState>, generation: u64, index: usize, item_id: &str, image: Option<Image>) {
    {
        let mut lib = state.library.borrow_mut();
        if lib.generation != generation {
            return;
        }
        lib.pending.remove(&index);
        if image.is_some() {
            lib.loaded.insert(index);
        }
    }
    if let Some(image) = image {
        cards::set_image(&state.library_model, index, item_id, image);
    }
}

fn evict(state: &Rc<AppState>, from: usize, to: usize) {
    let victims: Vec<usize> = {
        let lib = state.library.borrow();
        if lib.loaded.len() <= MAX_LOADED {
            return;
        }
        let keep_from = from.saturating_sub(PREFETCH * 2);
        let keep_to = to + PREFETCH * 2;
        lib.loaded
            .iter()
            .copied()
            .filter(|i| *i < keep_from || *i >= keep_to)
            .collect()
    };
    for index in victims {
        state.library.borrow_mut().loaded.remove(&index);
        if let Some(mut card) = state.library_model.row_data(index) {
            card.image = Image::default();
            card.has_image = false;
            state.library_model.set_row_data(index, card);
        }
    }
}

fn item_at(state: &AppState, index: i32) -> Option<BaseItemDto> {
    state
        .library
        .borrow()
        .items
        .get(index.max(0) as usize)
        .cloned()
}

pub fn open_item(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play_item(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::play_item(state, ui, &item);
    }
}
