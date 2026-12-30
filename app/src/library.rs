//! Bibliotheksraster: Laden in Seiten, Sortieren, Filtern, Bilder für den
//! sichtbaren Bereich.

use std::rc::Rc;
use std::sync::Arc;

use jf_api::ItemsQuery;
use jf_api::SortOrder;
use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, LibKind, LibView, Route, VisibleWindow, run_ui};
use crate::{AppWindow, LibraryState, cards};

/// Einträge pro Seite beim Nachladen großer Bibliotheken.
const FIRST_PAGE: u32 = 120;
const PAGE: u32 = 400;
/// Zusätzlich geladene Bilder vor und hinter dem sichtbaren Bereich.
const PREFETCH: usize = 24;
/// Höchstens so viele Kartenbilder bleiben im Raster.
const MAX_LOADED: usize = 240;

const NOTHING_MATCHES: &str =
    "Keine Titel passen zu den Filtern. „Filter zurücksetzen“ zeigt wieder alle.";

/// Was in der Kopfzeile ausgewählt ist.
#[derive(Debug, Clone, Default)]
struct Selection {
    sort_index: i32,
    unplayed_only: bool,
    genre: Option<String>,
    years: Vec<i32>,
    min_rating: Option<f64>,
    studio: Option<String>,
}

/// Mindestbewertungen der Auswahl „Bewertung“ (Eintrag 0 = alle).
const RATINGS: [f64; 4] = [5.0, 6.0, 7.0, 8.0];

fn selection(state: &AppState, l: &LibraryState) -> Selection {
    let filters = state.filters.borrow();
    let genre = usize::try_from(l.get_genre_index() - 1)
        .ok()
        .and_then(|i| filters.genres.get(i).cloned());
    let years = usize::try_from(l.get_decade_index() - 1)
        .ok()
        .and_then(|i| filters.decades.get(i).copied())
        .map(|decade| {
            filters
                .years
                .iter()
                .copied()
                .filter(|y| *y / 10 * 10 == decade)
                .collect()
        })
        .unwrap_or_default();
    let min_rating = usize::try_from(l.get_rating_index() - 1)
        .ok()
        .and_then(|i| RATINGS.get(i).copied());
    let studio = usize::try_from(l.get_studio_index() - 1)
        .ok()
        .and_then(|i| filters.studios.get(i).map(|(id, _)| id.clone()));
    Selection {
        studio,
        sort_index: l.get_sort_index(),
        unplayed_only: l.get_unplayed_only(),
        genre,
        years,
        min_rating,
    }
}

fn query_for(view: &LibView, sel: &Selection) -> ItemsQuery {
    let mut q = ItemsQuery::library(view.id.clone());
    let mut sort_index = sel.sort_index;
    if view.kind == LibKind::Favorites {
        q.parent_id = None;
        q.filters.push("IsFavorite".into());
        // Eintrag 0 ist „Nach Bibliothek“ (siehe `load`).
        sort_index -= 1;
    } else if view.kind == LibKind::Studio {
        q.parent_id = None;
        q.studio_ids = vec![view.id.clone()];
    } else if view.kind == LibKind::Playlist {
        q.include_item_types.clear();
        q.recursive = false;
        // Eintrag 0 ist die Reihenfolge der Liste.
        sort_index -= 1;
    } else if view.folder {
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
        -1 => ("", SortOrder::Ascending),
        1 => ("DateCreated,SortName", SortOrder::Descending),
        2 => (
            "ProductionYear,PremiereDate,SortName",
            SortOrder::Descending,
        ),
        3 => ("CommunityRating,SortName", SortOrder::Descending),
        _ => ("SortName", SortOrder::Ascending),
    };
    q.sort_by = sort
        .split(',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    q.sort_order = order;
    if sel.unplayed_only {
        q.filters.push("IsUnplayed".into());
    }
    q.genres = sel.genre.iter().cloned().collect();
    q.years = sel.years.clone();
    q.min_community_rating = sel.min_rating;
    if let Some(studio) = &sel.studio {
        q.studio_ids = vec![studio.clone()];
    }
    q
}

fn sort_options(kind: LibKind) -> Vec<SharedString> {
    let mut options = vec![];
    if kind == LibKind::Playlist {
        options.push("Listenreihenfolge".into());
    }
    if kind == LibKind::Favorites {
        options.push("Nach Bibliothek".into());
    }
    options.extend(
        [
            "Name A–Z",
            "Zuletzt hinzugefügt",
            "Erscheinungsjahr",
            "Bewertung",
        ]
        .map(SharedString::from),
    );
    options
}

fn kind_name(kind: LibKind) -> &'static str {
    match kind {
        LibKind::Library => "library",
        LibKind::Favorites => "favorites",
        LibKind::Playlist => "playlist",
        LibKind::Studio => "studio",
    }
}

/// Setzt die Filter zurück und lädt die möglichen Werte (Genres, Jahre).
fn reset_filters(state: &Rc<AppState>, ui: &AppWindow, view: &LibView) {
    *state.filters.borrow_mut() = Default::default();
    let l = ui.global::<LibraryState>();
    l.set_genre_index(0);
    l.set_decade_index(0);
    l.set_studio_index(0);
    l.set_rating_index(0);
    l.set_unplayed_only(false);
    l.set_studio_options(ModelRc::new(VecModel::from(vec![SharedString::from(
        "Alle Studios",
    )])));
    l.set_genre_options(ModelRc::new(VecModel::from(vec![SharedString::from(
        "Alle Genres",
    )])));
    l.set_decade_options(ModelRc::new(VecModel::from(vec![SharedString::from(
        "Alle Jahre",
    )])));
    let Some(client) = state.client() else { return };
    let (parent, types) = match view.kind {
        LibKind::Favorites | LibKind::Studio => {
            (None, vec![BaseItemKind::Movie, BaseItemKind::Series])
        }
        LibKind::Playlist => (Some(view.id.clone()), vec![]),
        LibKind::Library => (
            Some(view.id.clone()),
            query_for(view, &Selection::default()).include_item_types,
        ),
    };
    let view_id = view.id.clone();
    // Studios zum Filtern (nicht in einer Studio-Ansicht selbst)
    if matches!(view.kind, LibKind::Library | LibKind::Favorites) {
        let client = client.clone();
        let parent = parent.clone();
        let view_id = view_id.clone();
        state.rt.spawn(async move {
            let Ok(result) = client.studios(parent.as_deref()).await else {
                return;
            };
            run_ui(move |s, ui| {
                let current = s.library.borrow().view.as_ref().map(|v| v.id.clone());
                if current.as_deref() != Some(view_id.as_str()) {
                    return;
                }
                let studios: Vec<(String, String)> =
                    result.items.into_iter().map(|i| (i.id, i.name)).collect();
                let mut options = vec![SharedString::from("Alle Studios")];
                options.extend(studios.iter().map(|(_, n)| SharedString::from(n.as_str())));
                ui.global::<LibraryState>()
                    .set_studio_options(ModelRc::new(VecModel::from(options)));
                s.filters.borrow_mut().studios = studios;
            });
        });
    }
    state.rt.spawn(async move {
        let Ok(values) = client.filter_values(parent.as_deref(), &types).await else {
            return;
        };
        run_ui(move |s, ui| {
            let current = s.library.borrow().view.as_ref().map(|v| v.id.clone());
            if current.as_deref() != Some(view_id.as_str()) {
                return;
            }
            let mut genres = values.genres;
            genres.sort_by_key(|g| g.to_lowercase());
            let mut decades: Vec<i32> = values.years.iter().map(|y| y / 10 * 10).collect();
            decades.sort_unstable_by(|a, b| b.cmp(a));
            decades.dedup();
            let l = ui.global::<LibraryState>();
            let mut genre_options = vec![SharedString::from("Alle Genres")];
            genre_options.extend(genres.iter().map(SharedString::from));
            let mut decade_options = vec![SharedString::from("Alle Jahre")];
            decade_options.extend(decades.iter().map(|d| SharedString::from(format!("{d}er"))));
            l.set_genre_options(ModelRc::new(VecModel::from(genre_options)));
            l.set_decade_options(ModelRc::new(VecModel::from(decade_options)));
            let mut filters = s.filters.borrow_mut();
            filters.genres = genres;
            filters.decades = decades;
            filters.years = values.years;
        });
    });
}

/// „Filter zurücksetzen“: alle Filter aus, Sortierung bleibt.
pub fn clear_filters(state: &Rc<AppState>, ui: &AppWindow) {
    let l = ui.global::<LibraryState>();
    l.set_genre_index(0);
    l.set_decade_index(0);
    l.set_studio_index(0);
    l.set_rating_index(0);
    l.set_unplayed_only(false);
    reload(state, ui);
}

/// Erzwingt beim nächsten Anzeigen ein frisches Laden der Ansicht, z. B.
/// nachdem sich Favoriten oder eine Liste geändert haben.
pub fn invalidate(state: &AppState, kind: LibKind, id: Option<&str>) {
    let mut lib = state.library.borrow_mut();
    let stale = lib
        .view
        .as_ref()
        .is_some_and(|v| v.kind == kind && id.is_none_or(|id| v.id == id));
    if stale {
        lib.view = None;
    }
}

/// Zeigt eine Bibliothek. Ist sie schon geladen (Zurück-Navigation) und
/// `fresh` nicht gesetzt, bleibt alles samt Scrollposition stehen.
pub fn show(state: &Rc<AppState>, ui: &AppWindow, view: LibView, fresh: bool) {
    let l = ui.global::<LibraryState>();
    l.set_items(ModelRc::from(state.library_model.clone()));
    l.set_groups(ModelRc::from(state.library.borrow().groups.clone()));
    let already = state.library.borrow().view.as_ref() == Some(&view);
    if already && !fresh {
        l.set_title(view.title.clone().into());
        refresh_images(state);
        returned(state, ui);
        return;
    }
    let same_view = state
        .library
        .borrow()
        .view
        .as_ref()
        .is_some_and(|v| v.id == view.id && v.kind == view.kind);
    if !already && !same_view {
        l.set_sort_index(0);
        l.set_kind(kind_name(view.kind).into());
        l.set_sort_options(ModelRc::new(VecModel::from(sort_options(view.kind))));
        let unplayed = keep_unplayed(state, l.get_unplayed_only(), &view, fresh);
        reset_filters(state, ui, &view);
        l.set_unplayed_only(unplayed);
    }
    load(state, ui, view);
}

/// Zurück im Raster, nachdem etwas geöffnet oder abgespielt wurde: Bei „Nur
/// ungesehene“ verschwindet, was inzwischen gesehen ist. Ob das für den
/// zuletzt geöffneten Titel gilt, weiß bei Serien nur der Server.
pub fn returned(state: &Rc<AppState>, ui: &AppWindow) {
    if !ui.global::<LibraryState>().get_unplayed_only() {
        return;
    }
    drop_played(state, ui);
    let (opened, generation) = {
        let mut lib = state.library.borrow_mut();
        (lib.opened.take(), lib.generation)
    };
    let (Some(id), Some(client)) = (opened, state.client()) else {
        return;
    };
    state.rt.spawn(async move {
        let Ok(item) = client.item(&id).await else {
            return;
        };
        if !item.user_data.as_ref().is_some_and(|d| d.played) {
            return;
        }
        run_ui(move |s, ui| {
            if s.library.borrow().generation == generation {
                cards::update_user_data(s, &id, |d| d.played = true);
                drop_played(s, ui);
            }
        });
    });
}

/// Nimmt gesehene Titel aus dem Raster; Bilder und Scrollposition bleiben.
fn drop_played(state: &Rc<AppState>, ui: &AppWindow) {
    let l = ui.global::<LibraryState>();
    if !l.get_unplayed_only() || l.get_loading() {
        return;
    }
    let played = |i: &BaseItemDto| i.user_data.as_ref().is_some_and(|d| d.played);
    let keep: Vec<bool> = {
        let lib = state.library.borrow();
        lib.items.iter().map(|i| !played(i)).collect()
    };
    if keep.iter().all(|k| *k) {
        return;
    }
    // Abschnitte (Favoriten nach Bibliothek) neu aufbauen lassen.
    if state.library.borrow().groups.row_count() > 0 {
        reload(state, ui);
        return;
    }
    let rows: Vec<_> = state
        .library_model
        .iter()
        .zip(&keep)
        .filter_map(|(card, keep)| keep.then_some(card))
        .collect();
    {
        let mut lib = state.library.borrow_mut();
        // Laufende Bilder gehören zu den alten Plätzen.
        lib.generation = state.next_generation();
        lib.items.retain(|i| !played(i));
        lib.pending.clear();
        // Alle Bilder neu zuweisen (liegen schon im Zwischenspeicher).
        lib.loaded.clear();
        lib.last = lib.last.min(rows.len());
        lib.first = lib.first.min(lib.last);
    }
    l.set_total_count(rows.len() as i32);
    if rows.is_empty() {
        l.set_status(NOTHING_MATCHES.into());
    }
    state.library_model.set_vec(rows);
    refresh_images(state);
}

/// Merkt sich „Nur ungesehene“ (`current`) der bisherigen Ansicht und sagt, ob
/// der Filter in der neuen gilt: Eine von dort geöffnete Sammlung oder ein
/// Ordner übernimmt ihn, beim Zurückgehen gilt der gemerkte Stand.
fn keep_unplayed(state: &AppState, current: bool, view: &LibView, fresh: bool) -> bool {
    let mut lib = state.library.borrow_mut();
    let old = lib.view.as_ref().map(|v| v.id.clone());
    if let Some(old) = &old {
        if current {
            lib.unplayed_views.insert(old.clone());
        } else {
            lib.unplayed_views.remove(old);
        }
    }
    if !fresh {
        return lib.unplayed_views.contains(&view.id);
    }
    // Nur, wenn direkt aus der bisherigen Ansicht geöffnet (nicht über die Suche).
    let stack = state.stack.borrow();
    let parent = stack.iter().rev().nth(1);
    let from_old = matches!(parent, Some(Route::Library(p)) if Some(&p.id) == old.as_ref());
    current && view.folder && from_old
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
        lib.groups.set_vec(Vec::new());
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
    l.set_overview("".into());
    // Sammlungen und Ordner: Beschreibung oben zeigen
    if view.folder {
        let client = client.clone();
        let id = view.id.clone();
        state.rt.spawn(async move {
            let Ok(item) = client.item(&id).await else {
                return;
            };
            let overview = item.overview.unwrap_or_default();
            run_ui(move |s, ui| {
                if s.library.borrow().generation == generation {
                    ui.global::<LibraryState>()
                        .set_overview(overview.trim().into());
                }
            });
        });
    }
    let sel = selection(state, &l);
    let filtered = sel.unplayed_only
        || sel.genre.is_some()
        || !sel.years.is_empty()
        || sel.min_rating.is_some()
        || sel.studio.is_some();
    let query = query_for(&view, &sel);
    // Favoriten „Nach Bibliothek“: je Bibliothek eine Abfrage, nacheinander.
    // Jede Bibliothek bekommt einen eigenen Abschnitt mit Überschrift.
    let queries: Vec<(ItemsQuery, Option<String>)> =
        if view.kind == LibKind::Favorites && sel.sort_index == 0 {
            state
                .libraries
                .borrow()
                .iter()
                .map(|lib| {
                    let mut q = query.clone();
                    q.parent_id = Some(lib.id.clone());
                    q.sort_by = vec!["SortName".into()];
                    q.sort_order = SortOrder::Ascending;
                    (q, Some(lib.name.clone()))
                })
                .collect()
        } else {
            vec![(query, None)]
        };

    state.rt.spawn(async move {
        for (query, group) in queries {
            if !load_all(&client, &query, generation, filtered, group).await {
                return;
            }
        }
        run_ui(move |s, ui| {
            if s.library.borrow().generation == generation {
                ui.global::<LibraryState>().set_loading(false);
            }
        });
    });
}

/// Lädt alle Seiten einer Abfrage ins Raster. `false` bei einem Fehler.
async fn load_all(
    client: &jf_api::Client,
    query: &ItemsQuery,
    generation: u64,
    filtered: bool,
    group: Option<String>,
) -> bool {
    let mut start = 0u32;
    let mut page = FIRST_PAGE;
    loop {
        match client.items(&query.clone().page(start, page)).await {
            Ok(r) => {
                let n = r.items.len() as u32;
                let total = r.total_record_count;
                let done = n == 0 || start + n >= total;
                let group = group.clone();
                run_ui(move |s, ui| append(s, ui, generation, r.items, total, filtered, group));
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
                return false;
            }
        }
    }
    true
}

fn append(
    state: &Rc<AppState>,
    ui: &AppWindow,
    generation: u64,
    items: Vec<BaseItemDto>,
    total: u32,
    filtered: bool,
    group: Option<String>,
) {
    if state.library.borrow().generation != generation {
        return;
    }
    let first_page = state.library_model.row_count() == 0;
    if let Some(title) = group.filter(|_| !items.is_empty()) {
        add_to_group(state, title, items.len());
    }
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
    if !empty {
        l.set_status("".into());
    }
    if empty {
        let kind = state.library.borrow().view.as_ref().map(|v| v.kind);
        l.set_status(if filtered {
            NOTHING_MATCHES.into()
        } else if kind == Some(LibKind::Favorites) {
            "Noch keine Favoriten. Markiere Filme und Serien auf ihrer Seite mit dem Herz.".into()
        } else if kind == Some(LibKind::Playlist) {
            "Die Liste ist leer. Titel fügst du auf ihrer Seite mit „Zur Liste“ hinzu.".into()
        } else {
            "Hier gibt es noch nichts.".into()
        });
    }
    // Erste Seite: die ersten Bilder sofort laden, ohne auf das Scrollen zu warten.
    // Abschnitte (nur Favoriten, wenige Titel): alle Bilder laden.
    let grouped = state.library.borrow().groups.row_count() > 0;
    if grouped {
        visible_range(state, 0, state.library_model.row_count());
    } else if first_page {
        visible_range(state, 0, 40);
    } else {
        refresh_images(state);
    }
}

/// Zählt neue Einträge zum Abschnitt `title` (neuer Abschnitt, wenn er
/// noch nicht der letzte ist).
fn add_to_group(state: &AppState, title: String, added: usize) {
    let groups = state.library.borrow().groups.clone();
    let n = groups.row_count();
    if let Some(mut last) = n.checked_sub(1).and_then(|i| groups.row_data(i))
        && last.title.as_str() == title
    {
        last.count += added as i32;
        groups.set_row_data(n - 1, last);
        return;
    }
    let start = state.library_model.row_count() as i32;
    groups.push(crate::LibGroup {
        title: title.into(),
        start,
        count: added as i32,
    });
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
        state.library.borrow_mut().opened = Some(item.id.clone());
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play_item(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        state.library.borrow_mut().opened = Some(item.id.clone());
        crate::nav::play_item(state, ui, &item);
    }
}
