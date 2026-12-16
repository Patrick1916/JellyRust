//! Suche über Filme, Serien und Folgen, mit kurzer Verzögerung beim Tippen.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, SearchState, cards};

const DEBOUNCE: Duration = Duration::from_millis(300);
const LIMIT: u32 = 60;

/// Beim Öffnen der Suche: bisherige Ergebnisse anzeigen.
pub fn entered(state: &Rc<AppState>, ui: &AppWindow) {
    let s = ui.global::<SearchState>();
    s.set_results(ModelRc::from(state.search_model.clone()));
    crate::seerr_ui::attach(state, ui);
    crate::people::attach_search(state, ui);
    if s.get_query().trim().is_empty() {
        s.set_status("Suche nach Filmen, Serien und Folgen.".into());
    }
}

pub fn query_changed(state: &Rc<AppState>, ui: &AppWindow) {
    let weak = ui.as_weak();
    state
        .search_timer
        .start(slint::TimerMode::SingleShot, DEBOUNCE, move || {
            if let Some(ui) = weak.upgrade() {
                run(&crate::state::state(), &ui);
            }
        });
}

fn run(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    let s = ui.global::<SearchState>();
    let term = s.get_query().trim().to_string();
    let generation = state.next_generation();
    state.search.borrow_mut().generation = generation;
    crate::seerr_ui::search(state, ui, &term, generation);
    if term.chars().count() < 2 {
        crate::people::clear_search(state);
        state.search.borrow_mut().items.clear();
        state.search_model.set_vec(Vec::new());
        s.set_loading(false);
        s.set_status(if term.is_empty() {
            "Suche nach Filmen, Serien und Folgen.".into()
        } else {
            "Bitte mindestens zwei Zeichen eingeben.".into()
        });
        return;
    }
    s.set_loading(true);
    crate::people::search(state, &term, generation);
    state.rt.spawn(async move {
        let result = client.search(&term, LIMIT).await;
        run_ui(move |st, ui| {
            if st.search.borrow().generation != generation {
                return;
            }
            let s = ui.global::<SearchState>();
            s.set_loading(false);
            match result {
                Ok(r) => {
                    let items = r.items;
                    s.set_status(if items.is_empty() {
                        format!("Keine Filme oder Serien gefunden für „{term}“.").into()
                    } else {
                        "".into()
                    });
                    st.search_model
                        .set_vec(items.iter().map(cards::card_for).collect::<Vec<_>>());
                    st.search.borrow_mut().items = items.clone();
                    let model = st.search_model.clone();
                    cards::load_all_images(st, &model, &items, cards::CardImage::Poster, None);
                }
                Err(e) => s.set_status(format!("Suche fehlgeschlagen: {e}").into()),
            }
        });
    });
}

fn item_at(state: &AppState, index: i32) -> Option<jf_api::models::BaseItemDto> {
    state
        .search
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
