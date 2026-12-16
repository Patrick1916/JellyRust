//! Folgenliste im Player: alle Folgen der Staffel, Staffel wechseln,
//! direkt eine andere Folge starten.

use std::rc::Rc;

use jf_api::models::BaseItemDto;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, PlayerState, SeasonTab, cards, playback};

#[derive(Default)]
pub struct Panel {
    pub series_id: Option<String>,
    pub seasons: Vec<BaseItemDto>,
    pub episodes: Vec<BaseItemDto>,
    pub generation: u64,
}

/// Setzt die Liste für eine neue Wiedergabe zurück (Daten erst beim Öffnen).
pub fn reset(state: &AppState, ui: &AppWindow, item: &BaseItemDto) {
    let p = ui.global::<PlayerState>();
    p.set_has_episodes(item.series_id.is_some());
    p.set_ep_current_id(item.id.clone().into());
    let mut panel = state.episode_panel.borrow_mut();
    if panel.series_id != item.series_id {
        *panel = Panel {
            series_id: item.series_id.clone(),
            ..Default::default()
        };
        p.set_ep_seasons(ModelRc::new(VecModel::from(Vec::<SeasonTab>::new())));
        state.episode_panel_model.set_vec(Vec::new());
    }
}

/// Öffnet die Liste: lädt Staffeln und die Staffel der laufenden Folge.
pub fn open(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    let Some(item) = state.playback.borrow().as_ref().map(|pb| pb.item.clone()) else {
        return;
    };
    let Some(series_id) = item.series_id.clone() else {
        return;
    };
    let p = ui.global::<PlayerState>();
    p.set_ep_items(ModelRc::from(state.episode_panel_model.clone()));
    p.set_ep_current_id(item.id.clone().into());

    // Schon geladen und die laufende Folge ist in der Liste: nur markieren.
    {
        let panel = state.episode_panel.borrow();
        if !panel.seasons.is_empty() && panel.episodes.iter().any(|e| e.id == item.id) {
            return;
        }
    }

    let generation = state.next_generation();
    state.episode_panel.borrow_mut().generation = generation;
    p.set_ep_loading(true);
    state.rt.spawn(async move {
        let result = client.seasons(&series_id).await;
        run_ui(move |s, ui| {
            if s.episode_panel.borrow().generation != generation {
                return;
            }
            let seasons = match result {
                Ok(r) => r.items,
                Err(e) => {
                    tracing::warn!("Staffeln nicht geladen: {e}");
                    ui.global::<PlayerState>().set_ep_loading(false);
                    return;
                }
            };
            let index = seasons
                .iter()
                .position(|season| Some(&season.id) == item.season_id.as_ref())
                .or_else(|| {
                    seasons
                        .iter()
                        .position(|season| season.index_number == item.parent_index_number)
                })
                .unwrap_or(0);
            let tabs: Vec<SeasonTab> = seasons
                .iter()
                .map(|season| SeasonTab {
                    id: season.id.clone().into(),
                    name: season.name.clone().into(),
                    card: cards::card_for(season),
                })
                .collect();
            let p = ui.global::<PlayerState>();
            p.set_ep_seasons(ModelRc::new(VecModel::from(tabs)));
            s.episode_panel.borrow_mut().seasons = seasons;
            select_season(s, ui, index as i32);
        });
    });
}

/// Zeigt die Folgen einer anderen Staffel.
pub fn select_season(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let Some(client) = state.client() else { return };
    let (series_id, season_id) = {
        let panel = state.episode_panel.borrow();
        let Some(season) = panel.seasons.get(index.max(0) as usize) else {
            return;
        };
        let Some(series_id) = panel.series_id.clone() else {
            return;
        };
        (series_id, season.id.clone())
    };
    let generation = state.next_generation();
    state.episode_panel.borrow_mut().generation = generation;
    let p = ui.global::<PlayerState>();
    p.set_ep_season_index(index);
    p.set_ep_loading(true);
    state.rt.spawn(async move {
        let result = client.season_episodes(&series_id, &season_id).await;
        run_ui(move |s, ui| {
            if s.episode_panel.borrow().generation != generation {
                return;
            }
            let p = ui.global::<PlayerState>();
            p.set_ep_loading(false);
            let episodes = match result {
                Ok(r) => r.items,
                Err(e) => {
                    tracing::warn!("Folgen nicht geladen: {e}");
                    return;
                }
            };
            let model = s.episode_panel_model.clone();
            model.set_vec(episodes.iter().map(cards::episode_card).collect::<Vec<_>>());
            cards::load_all_images(s, &model, &episodes, cards::CardImage::Wide, None);
            s.episode_panel.borrow_mut().episodes = episodes;
        });
    });
}

/// Startet eine Folge aus der Liste; danach geht es mit den folgenden
/// Folgen der Serie weiter.
pub fn play_at(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let item = state
        .episode_panel
        .borrow()
        .episodes
        .get(index.max(0) as usize)
        .cloned();
    let Some(item) = item else { return };
    let current = state
        .playback
        .borrow()
        .as_ref()
        .map(|pb| pb.item.id.clone());
    if current.as_deref() == Some(item.id.as_str()) {
        return;
    }
    playback::switch_to(state, ui, item);
}
