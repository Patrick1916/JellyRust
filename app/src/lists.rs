//! Eigene Listen (Jellyfin-Wiedergabelisten): Seitenleiste, Dialog
//! „Zu Liste hinzufügen“, Anlegen, Umbenennen, Löschen, alles abspielen.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::{AppState, LibKind, LibView, Route, run_ui};
use crate::{AppWindow, LibraryEntry, ListChoice, ListsState, NavState};

/// Lädt die Listen für die Seitenleiste.
pub fn load(state: &Rc<AppState>) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        match client.playlists().await {
            Ok(r) => run_ui(move |s, ui| set_lists(s, ui, r.items)),
            Err(e) => tracing::warn!("Listen nicht geladen: {e}"),
        }
    });
}

fn set_lists(state: &Rc<AppState>, ui: &AppWindow, lists: Vec<BaseItemDto>) {
    let entries: Vec<LibraryEntry> = lists
        .iter()
        .map(|l| LibraryEntry {
            id: l.id.clone().into(),
            name: l.name.clone().into(),
            kind: "playlist".into(),
        })
        .collect();
    ui.global::<NavState>()
        .set_lists(ModelRc::new(VecModel::from(entries)));
    state.lists.borrow_mut().lists = lists;
    crate::nav::mark_sidebar(state, ui);
}

pub fn index_of(state: &AppState, id: &str) -> i32 {
    state
        .lists
        .borrow()
        .lists
        .iter()
        .position(|l| l.id == id)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// Seitenleiste: Liste öffnen.
pub fn select(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let Some(list) = state.lists.borrow().lists.get(index).cloned() else {
        return;
    };
    crate::nav::reset_to(
        state,
        ui,
        Route::Library(LibView::playlist(&list.id, &list.name)),
    );
}

/// Die gerade angezeigte Liste, falls eine offen ist.
fn current_list(state: &AppState) -> Option<LibView> {
    state
        .library
        .borrow()
        .view
        .clone()
        .filter(|v| v.kind == LibKind::Playlist)
}

fn open_dialog(ui: &AppWindow, mode: &str) {
    let l = ui.global::<ListsState>();
    l.set_mode(mode.into());
    l.set_status("".into());
    l.set_busy(false);
    l.set_open(true);
}

/// Seitenleiste „+“: neue, leere Liste anlegen.
pub fn show_create(state: &Rc<AppState>, ui: &AppWindow) {
    {
        let mut lists = state.lists.borrow_mut();
        lists.target.clear();
        lists.member.clear();
    }
    let l = ui.global::<ListsState>();
    l.set_new_name("".into());
    open_dialog(ui, "create");
}

/// Kopfzeile einer Liste: umbenennen.
pub fn show_rename(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(view) = current_list(state) else {
        return;
    };
    ui.global::<ListsState>().set_new_name(view.title.into());
    open_dialog(ui, "rename");
}

/// Detailseite „Zur Liste“: zeigt alle Listen, angehakt sind die, in denen
/// der Titel schon steht. Bei Serien zählen alle Folgen.
pub fn show_add(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(item) = state.detail.borrow().item.clone() else {
        return;
    };
    let Some(client) = state.client() else { return };
    let names: Vec<ListChoice> = state
        .lists
        .borrow()
        .lists
        .iter()
        .map(|l| ListChoice {
            name: l.name.clone().into(),
            checked: false,
        })
        .collect();
    let list_ids: Vec<String> = state
        .lists
        .borrow()
        .lists
        .iter()
        .map(|l| l.id.clone())
        .collect();
    {
        let mut lists = state.lists.borrow_mut();
        lists.target.clear();
        lists.target_name = item.name.clone();
        lists.member = vec![false; list_ids.len()];
    }
    let l = ui.global::<ListsState>();
    l.set_target_name(if item.kind == BaseItemKind::Series {
        format!("„{}“ mit allen Folgen", item.name).into()
    } else {
        format!("„{}“", item.name).into()
    });
    l.set_new_name("".into());
    l.set_choices(ModelRc::new(VecModel::from(names)));
    open_dialog(ui, "add");
    l.set_busy(true);
    l.set_status("Prüfe deine Listen …".into());

    let item_id = item.id.clone();
    let series = item.kind == BaseItemKind::Series;
    state.rt.spawn(async move {
        let target: Vec<String> = if series {
            match client.episodes(&item_id).await {
                Ok(r) => r.items.into_iter().map(|e| e.id).collect(),
                Err(e) => {
                    let msg = format!("Folgen nicht geladen: {e}");
                    run_ui(move |_, ui| fail(ui, msg));
                    return;
                }
            }
        } else {
            vec![item_id.clone()]
        };
        let mut member = Vec::with_capacity(list_ids.len());
        for id in &list_ids {
            let contained = client
                .playlist_item_ids(id)
                .await
                .map(|ids| !target.is_empty() && target.iter().all(|t| ids.contains(t)))
                .unwrap_or(false);
            member.push(contained);
        }
        run_ui(move |s, ui| {
            if s.detail.borrow().item.as_ref().map(|i| i.id.as_str()) != Some(item_id.as_str()) {
                return;
            }
            {
                let mut lists = s.lists.borrow_mut();
                lists.target = target;
                lists.member = member;
            }
            refresh_choices(s, ui);
            let l = ui.global::<ListsState>();
            l.set_busy(false);
            l.set_status("".into());
        });
    });
}

fn fail(ui: &AppWindow, message: String) {
    let l = ui.global::<ListsState>();
    l.set_busy(false);
    l.set_status(message.into());
}

fn refresh_choices(state: &AppState, ui: &AppWindow) {
    let lists = state.lists.borrow();
    let choices: Vec<ListChoice> = lists
        .lists
        .iter()
        .enumerate()
        .map(|(i, l)| ListChoice {
            name: l.name.clone().into(),
            checked: lists.member.get(i).copied().unwrap_or(false),
        })
        .collect();
    ui.global::<ListsState>()
        .set_choices(ModelRc::new(VecModel::from(choices)));
}

/// Haken im Dialog: Titel in die Liste aufnehmen bzw. herausnehmen.
pub fn toggle(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let Some(client) = state.client() else { return };
    let (list, target, add) = {
        let lists = state.lists.borrow();
        let Some(list) = lists.lists.get(index).cloned() else {
            return;
        };
        if lists.target.is_empty() {
            return;
        }
        let add = !lists.member.get(index).copied().unwrap_or(false);
        (list, lists.target.clone(), add)
    };
    let l = ui.global::<ListsState>();
    l.set_busy(true);
    l.set_status("".into());
    state.rt.spawn(async move {
        let result = if add {
            // Nur fehlende Einträge, damit nichts doppelt in der Liste steht.
            match client.playlist_item_ids(&list.id).await {
                Ok(have) => {
                    let missing: Vec<String> =
                        target.into_iter().filter(|t| !have.contains(t)).collect();
                    client.add_to_playlist(&list.id, &missing).await
                }
                Err(e) => Err(e),
            }
        } else {
            client.remove_from_playlist(&list.id, &target).await
        };
        run_ui(move |s, ui| {
            let l = ui.global::<ListsState>();
            l.set_busy(false);
            match result {
                Ok(()) => {
                    if let Some(m) = s.lists.borrow_mut().member.get_mut(index) {
                        *m = add;
                    }
                    refresh_choices(s, ui);
                    l.set_status(
                        if add {
                            format!("Zu „{}“ hinzugefügt.", list.name)
                        } else {
                            format!("Aus „{}“ entfernt.", list.name)
                        }
                        .into(),
                    );
                    crate::library::invalidate(s, LibKind::Playlist, Some(&list.id));
                }
                Err(e) => l.set_status(format!("Hat nicht geklappt: {e}").into()),
            }
        });
    });
}

/// „Anlegen“ bzw. „Speichern“ im Dialog.
pub fn submit(state: &Rc<AppState>, ui: &AppWindow) {
    let l = ui.global::<ListsState>();
    let name = l.get_new_name().trim().to_string();
    if name.is_empty() || l.get_busy() {
        return;
    }
    let Some(client) = state.client() else { return };
    let mode = l.get_mode().to_string();
    l.set_busy(true);
    l.set_status("".into());

    if mode == "rename" {
        let Some(view) = current_list(state) else {
            return;
        };
        state.rt.spawn(async move {
            let result = client.rename_playlist(&view.id, &name).await;
            run_ui(move |s, ui| match result {
                Ok(()) => {
                    ui.global::<ListsState>().set_open(false);
                    // Titel der offenen Liste und den Verlauf anpassen.
                    let renamed = LibView::playlist(&view.id, &name);
                    for route in s.stack.borrow_mut().iter_mut() {
                        if matches!(route, Route::Library(v) if v.kind == LibKind::Playlist && v.id == view.id) {
                            *route = Route::Library(renamed.clone());
                        }
                    }
                    if let Some(v) = s.library.borrow_mut().view.as_mut()
                        && v.id == view.id
                    {
                        v.title = name.clone();
                    }
                    ui.global::<crate::LibraryState>().set_title(name.into());
                    load(s);
                }
                Err(e) => fail(ui, format!("Umbenennen hat nicht geklappt: {e}")),
            });
        });
        return;
    }

    // Neue Liste, im Dialog „Zur Liste“ gleich mit dem Titel darin.
    let target = if mode == "add" {
        state.lists.borrow().target.clone()
    } else {
        Vec::new()
    };
    state.rt.spawn(async move {
        let result = client.create_playlist(&name, &target).await;
        let lists = client.playlists().await;
        run_ui(move |s, ui| {
            let l = ui.global::<ListsState>();
            l.set_busy(false);
            match result {
                Ok(id) => {
                    if let Ok(r) = lists {
                        let member: Vec<bool> = {
                            let old = s.lists.borrow();
                            r.items
                                .iter()
                                .map(|item| {
                                    item.id == id && !target.is_empty()
                                        || old
                                            .lists
                                            .iter()
                                            .position(|o| o.id == item.id)
                                            .and_then(|i| old.member.get(i).copied())
                                            .unwrap_or(false)
                                })
                                .collect()
                        };
                        s.lists.borrow_mut().member = member;
                        set_lists(s, ui, r.items);
                    }
                    if mode == "add" {
                        refresh_choices(s, ui);
                        l.set_new_name("".into());
                        l.set_status(format!("Liste „{name}“ angelegt.").into());
                    } else {
                        l.set_open(false);
                    }
                }
                Err(e) => l.set_status(format!("Anlegen hat nicht geklappt: {e}").into()),
            }
        });
    });
}

pub fn close(ui: &AppWindow) {
    ui.global::<ListsState>().set_open(false);
}

/// Kopfzeile einer Liste: Löschen (mit Rückfrage).
pub fn ask_delete(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(view) = current_list(state) else {
        return;
    };
    let l = ui.global::<ListsState>();
    l.set_confirm_name(view.title.clone().into());
    l.set_busy(false);
    l.set_status("".into());
    l.set_confirm_open(true);
    state.lists.borrow_mut().delete = Some((view.id, view.title));
}

pub fn cancel_delete(state: &Rc<AppState>, ui: &AppWindow) {
    state.lists.borrow_mut().delete = None;
    ui.global::<ListsState>().set_confirm_open(false);
}

pub fn confirm_delete(state: &Rc<AppState>, ui: &AppWindow) {
    let Some((id, _)) = state.lists.borrow().delete.clone() else {
        return;
    };
    let Some(client) = state.client() else { return };
    ui.global::<ListsState>().set_busy(true);
    state.rt.spawn(async move {
        let result = client.delete_item(&id).await;
        run_ui(move |s, ui| {
            let l = ui.global::<ListsState>();
            l.set_busy(false);
            match result {
                Ok(()) => {
                    l.set_confirm_open(false);
                    s.lists.borrow_mut().delete = None;
                    let lists: Vec<BaseItemDto> = s
                        .lists
                        .borrow()
                        .lists
                        .iter()
                        .filter(|l| l.id != id)
                        .cloned()
                        .collect();
                    set_lists(s, ui, lists);
                    crate::nav::show_home(s, ui);
                }
                Err(e) => {
                    tracing::warn!("Liste nicht gelöscht: {e}");
                    l.set_status(format!("Löschen hat nicht geklappt: {e}").into());
                }
            }
        });
    });
}

/// „Alle abspielen“: die Liste der Reihe nach.
pub fn play_all(state: &Rc<AppState>, ui: &AppWindow) {
    let items: Vec<BaseItemDto> = state
        .library
        .borrow()
        .items
        .iter()
        .filter(|i| i.kind.is_playable())
        .cloned()
        .collect();
    let mut items = items.into_iter();
    if let Some(first) = items.next() {
        crate::playback::play(state, ui, first, Some(items.collect()), false);
    }
}
