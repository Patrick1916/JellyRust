//! Navigation: Seitenleiste, Verlauf, Wechsel zwischen den Ansichten.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::{AppState, LibKind, LibView, Route, run_ui};
use crate::{AppWindow, LibraryEntry, MainView, NavState, detail, home, library, search};

/// Sammlungstypen, die ein reiner Video-Player anzeigt.
fn is_video_library(item: &BaseItemDto) -> bool {
    !matches!(
        item.collection_type.as_deref(),
        Some("music" | "books" | "livetv" | "photos" | "playlists" | "audiobooks" | "trailers")
    )
}

/// Lädt die Bibliotheken für die Seitenleiste und zeigt danach die Startseite.
///
/// Gibt es einen Stand vom letzten Start, erscheinen Seitenleiste und
/// Startseite sofort daraus; die frischen Daten ersetzen ihn danach.
pub fn load_libraries(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    crate::lists::load(state);
    let cached = crate::cache::load(state);
    let from_cache = cached.is_some();
    if let Some(cache) = cached {
        set_libraries(state, ui, cache.libraries);
        show_home(state, ui);
        home::show_cached(state, ui, cache.rows);
    }
    state.rt.spawn(async move {
        let result = client.user_views().await;
        run_ui(move |s, ui| match result {
            Ok(views) => {
                let mut libs: Vec<BaseItemDto> =
                    views.items.into_iter().filter(is_video_library).collect();
                // Sammlungen ans Ende: sie fassen nur Filme und Serien zusammen.
                libs.sort_by_key(|l| l.collection_type.as_deref() == Some("boxsets"));
                let changed = !same_libraries(&s.libraries.borrow(), &libs);
                if changed {
                    set_libraries(s, ui, libs);
                }
                if !from_cache {
                    show_home(s, ui);
                } else if changed && s.current_route() == Some(Route::Home) {
                    // Die Startseite lief noch mit den alten Bibliotheken.
                    home::load(s, ui);
                }
            }
            Err(e) => {
                tracing::warn!("Bibliotheken nicht geladen: {e}");
                if !from_cache {
                    show_home(s, ui);
                }
            }
        });
    });
}

fn same_libraries(a: &[BaseItemDto], b: &[BaseItemDto]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.id == y.id && x.name == y.name && x.collection_type == y.collection_type
        })
}

fn set_libraries(state: &Rc<AppState>, ui: &AppWindow, libs: Vec<BaseItemDto>) {
    let entries: Vec<LibraryEntry> = libs
        .iter()
        .map(|l| LibraryEntry {
            id: l.id.clone().into(),
            name: l.name.clone().into(),
            kind: l.collection_type.clone().unwrap_or_default().into(),
        })
        .collect();
    ui.global::<NavState>()
        .set_libraries(ModelRc::new(VecModel::from(entries)));
    *state.libraries.borrow_mut() = libs;
    mark_sidebar(state, ui);
}

/// Die Seitenleiste markiert den Eintrag, aus dem man gekommen ist
/// (Bibliothek, Favoriten oder eigene Liste).
pub fn mark_sidebar(state: &Rc<AppState>, ui: &AppWindow) {
    let nav = ui.global::<NavState>();
    let root = state.stack.borrow().first().cloned();
    let history = root == Some(Route::History);
    let (library, favorites, list) = match root {
        Some(Route::Library(lv)) => match lv.kind {
            LibKind::Library => (library_index(state, &lv.id), false, -1),
            LibKind::Favorites => (-1, true, -1),
            LibKind::Studio => (-1, false, -1),
            LibKind::Playlist => (-1, false, crate::lists::index_of(state, &lv.id)),
        },
        _ => (-1, false, -1),
    };
    nav.set_selected_library(library);
    nav.set_favorites_selected(favorites);
    nav.set_history_selected(history);
    nav.set_selected_list(list);
}

/// Setzt alles zurück (z. B. nach dem Abmelden).
pub fn clear(state: &Rc<AppState>, ui: &AppWindow) {
    state.libraries.borrow_mut().clear();
    state.stack.borrow_mut().clear();
    state.forward.borrow_mut().clear();
    *state.lists.borrow_mut() = Default::default();
    nav_clear_lists(ui);
    *state.home.borrow_mut() = Default::default();
    *state.library.borrow_mut() = Default::default();
    *state.detail.borrow_mut() = Default::default();
    *state.search.borrow_mut() = Default::default();
    state.library_model.set_vec(Vec::new());
    state.episodes_model.set_vec(Vec::new());
    state.search_model.set_vec(Vec::new());
    state.images.borrow_mut().clear();
    let nav = ui.global::<NavState>();
    nav.set_libraries(ModelRc::new(VecModel::from(Vec::<LibraryEntry>::new())));
    nav.set_selected_library(-1);
    nav.set_has_user_image(false);
    nav.set_view(MainView::Home);
    home::clear_ui(ui);
    crate::history::clear(state, ui);
}

fn library_index(state: &AppState, id: &str) -> i32 {
    state
        .libraries
        .borrow()
        .iter()
        .position(|l| l.id == id)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// Bringt die Oberfläche in den Zustand der obersten Seite im Verlauf.
fn show_top(state: &Rc<AppState>, ui: &AppWindow, fresh: bool) {
    let Some(route) = state.current_route() else {
        return;
    };
    let nav = ui.global::<NavState>();
    nav.set_can_go_back(state.stack.borrow().len() > 1);
    mark_sidebar(state, ui);

    if route != Route::Home {
        crate::trailer::stop(state, ui);
    }
    match route {
        Route::Home => {
            nav.set_view(MainView::Home);
            home::load(state, ui);
        }
        Route::Search => {
            nav.set_view(MainView::Search);
        }
        Route::History => {
            nav.set_view(MainView::History);
            crate::history::show(state, ui);
        }
        Route::Settings => {
            nav.set_view(MainView::Settings);
            crate::seerr_ui::settings_entered(state, ui);
        }
        Route::Library(lv) => {
            nav.set_view(MainView::Library);
            library::show(state, ui, lv, fresh);
        }
        Route::Detail { id } => {
            nav.set_view(MainView::Detail);
            if fresh {
                detail::show(state, ui, &id);
            } else {
                detail::refresh(state, ui);
            }
        }
        Route::Person { id } => {
            nav.set_view(MainView::Person);
            crate::people::show(state, ui, &id, fresh);
        }
    }
}

pub fn reset_to(state: &Rc<AppState>, ui: &AppWindow, route: Route) {
    state.forward.borrow_mut().clear();
    *state.stack.borrow_mut() = vec![route];
    show_top(state, ui, true);
}

pub fn show_home(state: &Rc<AppState>, ui: &AppWindow) {
    reset_to(state, ui, Route::Home);
}

pub fn show_search(state: &Rc<AppState>, ui: &AppWindow) {
    if state.current_route() == Some(Route::Search) {
        return;
    }
    reset_to(state, ui, Route::Search);
    search::entered(state, ui);
}

pub fn show_settings(state: &Rc<AppState>, ui: &AppWindow) {
    if state.current_route() == Some(Route::Settings) {
        return;
    }
    reset_to(state, ui, Route::Settings);
}

pub fn show_history(state: &Rc<AppState>, ui: &AppWindow) {
    reset_to(state, ui, Route::History);
}

pub fn show_favorites(state: &Rc<AppState>, ui: &AppWindow) {
    reset_to(state, ui, Route::Library(LibView::favorites()));
}

pub fn select_library(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let Some(lib) = state.libraries.borrow().get(index).cloned() else {
        return;
    };
    reset_to(
        state,
        ui,
        Route::Library(LibView {
            id: lib.id.clone(),
            title: lib.name.clone(),
            collection_type: lib.collection_type.clone(),
            folder: false,
            kind: LibKind::Library,
        }),
    );
}

pub fn push(state: &Rc<AppState>, ui: &AppWindow, route: Route) {
    state.forward.borrow_mut().clear();
    state.stack.borrow_mut().push(route);
    show_top(state, ui, true);
}

pub fn go_back(state: &Rc<AppState>, ui: &AppWindow) {
    {
        let mut stack = state.stack.borrow_mut();
        if stack.len() <= 1 {
            return;
        }
        if let Some(route) = stack.pop() {
            state.forward.borrow_mut().push(route);
        }
    }
    show_top(state, ui, false);
}

/// Wieder vor (Maustaste „Vor“), nachdem man zurückgegangen ist.
pub fn go_forward(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(route) = state.forward.borrow_mut().pop() else {
        return;
    };
    state.stack.borrow_mut().push(route);
    show_top(state, ui, true);
}

/// Strg+F: Suche öffnen und ins Suchfeld springen.
pub fn focus_search(state: &Rc<AppState>, ui: &AppWindow) {
    show_search(state, ui);
    let s = ui.global::<crate::SearchState>();
    s.set_focus_request(s.get_focus_request() + 1);
}

/// Nach der Wiedergabe: aktuelle Seite mit neuen Fortschritten auffrischen.
pub fn refresh_current(state: &Rc<AppState>, ui: &AppWindow) {
    match state.current_route() {
        Some(Route::Home) => home::load(state, ui),
        Some(Route::Detail { .. }) => detail::refresh(state, ui),
        Some(Route::Library(_)) => library::returned(state, ui),
        _ => {}
    }
}

/// Öffnet einen Eintrag: Detailseite, oder bei Ordnern und Sammlungen deren Inhalt.
pub fn open_item(state: &Rc<AppState>, ui: &AppWindow, item: &BaseItemDto) {
    match item.kind {
        BaseItemKind::Movie
        | BaseItemKind::Series
        | BaseItemKind::Episode
        | BaseItemKind::Video
        | BaseItemKind::MusicVideo => push(
            state,
            ui,
            Route::Detail {
                id: item.id.clone(),
            },
        ),
        // Staffel: Detailseite der Serie
        BaseItemKind::Season => {
            if let Some(series) = &item.series_id {
                push(state, ui, Route::Detail { id: series.clone() });
            }
        }
        _ if item.is_folder.unwrap_or(true) => push(
            state,
            ui,
            Route::Library(LibView {
                id: item.id.clone(),
                title: item.name.clone(),
                collection_type: item.collection_type.clone(),
                folder: true,
                kind: LibKind::Library,
            }),
        ),
        _ => {}
    }
}

/// Wiedergabe von einer Karte aus: Filme/Folgen direkt, Serien ab der
/// nächsten ungesehenen Folge, sonst öffnen.
pub fn play_item(state: &Rc<AppState>, ui: &AppWindow, item: &BaseItemDto) {
    match item.kind {
        k if k.is_playable() => crate::playback::play(state, ui, item.clone(), None, false),
        BaseItemKind::Series => crate::playback::play_series(state, ui, &item.id),
        _ => open_item(state, ui, item),
    }
}

fn nav_clear_lists(ui: &AppWindow) {
    let nav = ui.global::<NavState>();
    nav.set_lists(ModelRc::new(VecModel::from(Vec::<LibraryEntry>::new())));
    nav.set_selected_list(-1);
    nav.set_favorites_selected(false);
}
