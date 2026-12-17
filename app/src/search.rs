//! Suche über Filme, Serien und Folgen, mit kurzer Verzögerung beim Tippen.

use std::rc::Rc;
use std::time::Duration;

use jf_api::models::{BaseItemDto, BaseItemKind};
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
                    let items = without_series_episodes(r.items, &term);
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

/// Sucht man eine Serie, sollen nicht alle ihre Folgen auftauchen: Folgen
/// fallen weg, wenn ihre Serie schon im Ergebnis steht oder der Suchbegriff
/// im Seriennamen vorkommt. Folgen, deren eigener Titel passt, bleiben.
fn without_series_episodes(items: Vec<BaseItemDto>, term: &str) -> Vec<BaseItemDto> {
    let term = term.to_lowercase();
    let series: std::collections::HashSet<String> = items
        .iter()
        .filter(|i| i.kind == BaseItemKind::Series)
        .map(|i| i.id.clone())
        .collect();
    items
        .into_iter()
        .filter(|i| {
            if i.kind != BaseItemKind::Episode {
                return true;
            }
            let in_results = i.series_id.as_ref().is_some_and(|s| series.contains(s));
            let series_match = i
                .series_name
                .as_deref()
                .is_some_and(|n| n.to_lowercase().contains(&term));
            let own_match = i.name.to_lowercase().contains(&term);
            own_match && !in_results && !series_match
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: BaseItemKind, name: &str, series: Option<(&str, &str)>) -> BaseItemDto {
        let mut v = serde_json::json!({ "Id": name, "Name": name, "Type": kind });
        if let Some((id, sname)) = series {
            v["SeriesId"] = id.into();
            v["SeriesName"] = sname.into();
        }
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn series_search_hides_its_episodes() {
        let items = vec![
            item(BaseItemKind::Series, "The Boys", None),
            item(
                BaseItemKind::Episode,
                "The Boys Pilot",
                Some(("The Boys", "The Boys")),
            ),
            item(BaseItemKind::Episode, "Herogasm", Some(("x", "The Boys"))),
            item(
                BaseItemKind::Episode,
                "Boys Night",
                Some(("y", "Andere Serie")),
            ),
            item(BaseItemKind::Movie, "The Boys Film", None),
        ];
        let names: Vec<String> = without_series_episodes(items, "boys")
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(names, ["The Boys", "Boys Night", "The Boys Film"]);
    }
}
