//! Reihe „Ähnliche Titel“ auf der Detailseite.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, ModelRc};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, DetailState, cards};

const LIMIT: u32 = 16;

/// Leert die Reihe (neue Detailseite).
pub fn clear(state: &Rc<AppState>, ui: &AppWindow) {
    state.detail.borrow_mut().similar.clear();
    state.similar_model.set_vec(Vec::new());
    ui.global::<DetailState>()
        .set_similar(ModelRc::from(state.similar_model.clone()));
}

/// Lädt ähnliche Filme bzw. Serien. Nicht für Folgen: dort wären es nur
/// andere Serien, und die Seite gehört der Folge.
pub fn load(state: &Rc<AppState>, item: &BaseItemDto, generation: u64) {
    if !matches!(item.kind, BaseItemKind::Movie | BaseItemKind::Series) {
        return;
    }
    // Schon geladen (z. B. beim Auffrischen nach der Wiedergabe).
    if !state.detail.borrow().similar.is_empty() {
        return;
    }
    let Some(client) = state.client() else { return };
    let id = item.id.clone();
    state.rt.spawn(async move {
        let Ok(result) = client.similar(&id, LIMIT).await else {
            return;
        };
        run_ui(move |s, ui| {
            if s.detail.borrow().generation != generation {
                return;
            }
            let items: Vec<BaseItemDto> = result
                .items
                .into_iter()
                .filter(|i| matches!(i.kind, BaseItemKind::Movie | BaseItemKind::Series))
                .collect();
            s.similar_model
                .set_vec(items.iter().map(cards::card_for).collect::<Vec<_>>());
            ui.global::<DetailState>()
                .set_similar(ModelRc::from(s.similar_model.clone()));
            for (index, item) in items.iter().enumerate() {
                let Some(spec) = ImageSpec::poster(item) else {
                    continue;
                };
                cards::show_placeholder(s, &s.similar_model, index, item, &spec);
                let item_id = item.id.clone();
                images::load(s, spec, None, move |s, image| {
                    if let Some(image) = image {
                        cards::set_image(&s.similar_model, index, &item_id, image);
                    }
                });
            }
            s.detail.borrow_mut().similar = items;
        });
    });
}

fn item_at(state: &AppState, index: i32) -> Option<BaseItemDto> {
    state
        .detail
        .borrow()
        .similar
        .get(usize::try_from(index).ok()?)
        .cloned()
}

pub fn open(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::play_item(state, ui, &item);
    }
}
