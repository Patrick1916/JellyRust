//! Detailseite für Filme, Serien und Folgen.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, DetailState, SeasonTab, cards, util};

fn meta(item: &BaseItemDto) -> String {
    let mut parts = vec![];
    match item.kind {
        BaseItemKind::Episode => {
            if let Some(s) = &item.series_name {
                parts.push(s.clone());
            }
            let code = cards::episode_code(item);
            if !code.is_empty() {
                parts.push(code);
            }
        }
        BaseItemKind::Series => {
            if let Some(start) = item.production_year {
                let end = item
                    .end_date
                    .as_deref()
                    .and_then(|d| d.get(..4))
                    .map(str::to_owned);
                let range = match (item.status.as_deref(), end) {
                    (Some("Continuing"), _) => format!("{start}–heute"),
                    (_, Some(end)) if end != start.to_string() => format!("{start}–{end}"),
                    _ => start.to_string(),
                };
                parts.push(range);
            }
        }
        _ => {
            if let Some(y) = item.production_year {
                parts.push(y.to_string());
            }
        }
    }
    if item.kind != BaseItemKind::Series
        && let Some(r) = cards::runtime_seconds(item)
    {
        parts.push(util::format_runtime(r));
    }
    parts.join("  ·  ")
}

fn resume_label(item: &BaseItemDto) -> Option<String> {
    let pos = item.resume_position_seconds();
    let total = cards::runtime_seconds(item)?;
    if pos <= 0.0 || item.user_data.as_ref().is_some_and(|d| d.played) {
        return None;
    }
    Some(format!(
        "Noch {} · bei {}",
        util::format_runtime((total - pos).max(0.0)),
        util::format_time(pos)
    ))
}

/// Öffnet die Detailseite eines Eintrags.
pub fn show(state: &Rc<AppState>, ui: &AppWindow, id: &str) {
    let generation = state.next_generation();
    {
        let mut d = state.detail.borrow_mut();
        d.generation = generation;
        d.item = None;
        d.seasons.clear();
        d.episodes.clear();
    }
    state.episodes_model.set_vec(Vec::new());
    let d = ui.global::<DetailState>();
    d.set_loading(true);
    d.set_item(Default::default());
    d.set_meta("".into());
    d.set_tagline("".into());
    d.set_genres("".into());
    d.set_rating("".into());
    d.set_official_rating("".into());
    d.set_has_backdrop(false);
    d.set_backdrop(Default::default());
    d.set_is_series(false);
    d.set_can_resume(false);
    d.set_seasons(ModelRc::new(VecModel::from(Vec::<SeasonTab>::new())));
    d.set_episodes(ModelRc::from(state.episodes_model.clone()));
    crate::people::clear_detail(state, ui);
    crate::similar::clear(state, ui);
    fetch(state, id.to_owned(), generation, true);
}

/// Lädt die angezeigte Seite neu (nach der Wiedergabe oder beim Zurückkehren),
/// ohne sie vorher zu leeren.
pub fn refresh(state: &Rc<AppState>, ui: &AppWindow) {
    let id = state.detail.borrow().item.as_ref().map(|i| i.id.clone());
    let Some(id) = id else {
        if let Some(crate::state::Route::Detail { id }) = state.current_route() {
            show(state, ui, &id);
        }
        return;
    };
    let generation = state.next_generation();
    state.detail.borrow_mut().generation = generation;
    ui.global::<DetailState>()
        .set_episodes(ModelRc::from(state.episodes_model.clone()));
    fetch(state, id, generation, false);
}

fn fetch(state: &Rc<AppState>, id: String, generation: u64, fresh: bool) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let result = client.item(&id).await;
        run_ui(move |s, ui| {
            if s.detail.borrow().generation != generation {
                return;
            }
            let d = ui.global::<DetailState>();
            d.set_loading(false);
            match result {
                Ok(item) => apply(s, ui, item, generation, fresh),
                Err(e) => {
                    let mut card = d.get_item();
                    card.title = "Konnte nicht geladen werden".into();
                    card.overview = e.to_string().into();
                    d.set_item(card);
                }
            }
        });
    });
}

fn apply(state: &Rc<AppState>, ui: &AppWindow, item: BaseItemDto, generation: u64, fresh: bool) {
    let d = ui.global::<DetailState>();
    let mut card = cards::card_for(&item);
    // Bild der bisherigen Anzeige behalten, bis das neue da ist.
    let old = d.get_item();
    if old.id == card.id && old.has_image {
        card.image = old.image;
        card.has_image = true;
    }
    d.set_item(card);
    crate::people::show_on_detail(state, &item);
    crate::similar::load(state, &item, generation);
    d.set_meta(meta(&item).into());
    d.set_tagline(item.taglines.first().cloned().unwrap_or_default().into());
    d.set_genres(
        item.genres
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ")
            .into(),
    );
    d.set_rating(
        item.community_rating
            .map(|r| format!("{r:.1}"))
            .unwrap_or_default()
            .into(),
    );
    d.set_official_rating(item.official_rating.clone().unwrap_or_default().into());
    let is_series = item.kind == BaseItemKind::Series;
    d.set_is_series(is_series);
    let resume = resume_label(&item);
    d.set_can_resume(resume.is_some());
    d.set_resume_label(resume.clone().unwrap_or_default().into());
    d.set_play_label(
        if resume.is_some() {
            "Fortsetzen"
        } else {
            "Abspielen"
        }
        .into(),
    );

    state.detail.borrow_mut().item = Some(item.clone());

    let current = move |s: &AppState| s.detail.borrow().generation == generation;
    if let Some(spec) = ImageSpec::poster(&item) {
        if !images::is_cached(state, &spec)
            && let Some(blur) = images::placeholder(&item, &spec)
        {
            let mut card = d.get_item();
            card.image = blur;
            card.has_image = true;
            d.set_item(card);
        }
        let id = item.id.clone();
        images::load(state, spec, None, move |s, image| {
            if !current(s) {
                return;
            }
            if let (Some(image), Some(ui)) = (image, s.ui.upgrade()) {
                let d = ui.global::<DetailState>();
                let mut card = d.get_item();
                if card.id.as_str() == id {
                    card.image = image;
                    card.has_image = true;
                    d.set_item(card);
                }
            }
        });
    }
    match ImageSpec::backdrop(&item) {
        Some(spec) => {
            if !images::is_cached(state, &spec)
                && let Some(blur) = images::placeholder(&item, &spec)
            {
                d.set_backdrop(blur);
                d.set_has_backdrop(true);
            }
            images::load(state, spec, None, move |s, image| {
                if !current(s) {
                    return;
                }
                if let (Some(image), Some(ui)) = (image, s.ui.upgrade()) {
                    let d = ui.global::<DetailState>();
                    d.set_backdrop(image);
                    d.set_has_backdrop(true);
                }
            });
        }
        None => d.set_has_backdrop(false),
    }

    if is_series {
        load_seasons(state, &item.id, generation, fresh);
    }
}

fn load_seasons(state: &Rc<AppState>, series_id: &str, generation: u64, fresh: bool) {
    let Some(client) = state.client() else { return };
    let series_id = series_id.to_owned();
    // Beim Auffrischen die gewählte Staffel beibehalten.
    let keep_season = if fresh {
        None
    } else {
        state.ui.upgrade().and_then(|ui| {
            let d = ui.global::<DetailState>();
            let idx = d.get_selected_season();
            state
                .detail
                .borrow()
                .seasons
                .get(idx.max(0) as usize)
                .map(|s| s.id.clone())
        })
    };
    state.rt.spawn(async move {
        let result = client.seasons(&series_id).await;
        run_ui(move |s, ui| {
            if s.detail.borrow().generation != generation {
                return;
            }
            let seasons = match result {
                Ok(r) => r.items,
                Err(e) => {
                    tracing::warn!("Staffeln nicht geladen: {e}");
                    return;
                }
            };
            let tabs: Vec<SeasonTab> = seasons
                .iter()
                .map(|s| SeasonTab {
                    id: s.id.clone().into(),
                    name: s.name.clone().into(),
                    card: season_card(s),
                })
                .collect();
            // Erste Staffel mit ungesehenen Folgen vorauswählen.
            let selected = keep_season
                .and_then(|id| seasons.iter().position(|s| s.id == id))
                .or_else(|| {
                    seasons.iter().position(|s| {
                        s.user_data
                            .as_ref()
                            .is_some_and(|d| !d.played && d.unplayed_item_count.unwrap_or(1) > 0)
                    })
                })
                .unwrap_or(0);
            let d = ui.global::<DetailState>();
            d.set_seasons(ModelRc::new(VecModel::from(tabs)));
            d.set_selected_season(selected as i32);
            load_season_images(s, ui, &seasons, generation);
            s.detail.borrow_mut().seasons = seasons;
            load_episodes(s, ui, selected, !fresh);
        });
    });
}

/// Kachel einer Staffel: Poster, Folgenzahl bzw. was noch offen ist.
fn season_card(season: &BaseItemDto) -> crate::ItemCard {
    let mut card = cards::card_for(season);
    let total = season.child_count.unwrap_or(0);
    let unplayed = season
        .user_data
        .as_ref()
        .and_then(|d| d.unplayed_item_count);
    card.subtitle = match (total, unplayed) {
        (_, _) if card.played => "Gesehen".into(),
        (t, Some(u)) if u > 0 && u < t => format!("{u} von {t} offen").into(),
        (1, _) => "1 Folge".into(),
        (t, _) if t > 0 => format!("{t} Folgen").into(),
        _ => "".into(),
    };
    card
}

fn load_season_images(
    state: &Rc<AppState>,
    ui: &AppWindow,
    seasons: &[BaseItemDto],
    generation: u64,
) {
    for (index, season) in seasons.iter().enumerate() {
        let Some(spec) = ImageSpec::poster(season) else {
            continue;
        };
        let set = move |ui: &AppWindow, image: slint::Image| {
            let d = ui.global::<DetailState>();
            let model = d.get_seasons();
            if let Some(mut tab) = model.row_data(index) {
                tab.card.image = image;
                tab.card.has_image = true;
                model.set_row_data(index, tab);
            }
        };
        if !images::is_cached(state, &spec)
            && let Some(blur) = images::placeholder(season, &spec)
        {
            set(ui, blur);
        }
        images::load(state, spec, None, move |s, image| {
            if s.detail.borrow().generation != generation {
                return;
            }
            if let (Some(image), Some(ui)) = (image, s.ui.upgrade()) {
                set(&ui, image);
            }
        });
    }
}

fn load_episodes(state: &Rc<AppState>, ui: &AppWindow, season_index: usize, keep: bool) {
    let Some(client) = state.client() else { return };
    let (series_id, season_id) = {
        let d = state.detail.borrow();
        let Some(series) = d.item.as_ref() else {
            return;
        };
        let Some(season) = d.seasons.get(season_index) else {
            return;
        };
        (series.id.clone(), season.id.clone())
    };
    let generation = state.next_generation();
    state.detail.borrow_mut().episodes_generation = generation;
    let d = ui.global::<DetailState>();
    d.set_episodes_loading(true);
    if !keep {
        state.episodes_model.set_vec(Vec::new());
        state.detail.borrow_mut().episodes.clear();
    }
    state.rt.spawn(async move {
        let result = client.season_episodes(&series_id, &season_id).await;
        run_ui(move |s, ui| {
            if s.detail.borrow().episodes_generation != generation {
                return;
            }
            ui.global::<DetailState>().set_episodes_loading(false);
            let episodes = match result {
                Ok(r) => r.items,
                Err(e) => {
                    tracing::warn!("Folgen nicht geladen: {e}");
                    return;
                }
            };
            // Bereits geladene Bilder übernehmen, damit nichts flackert.
            let old: Vec<_> = (0..s.episodes_model.row_count())
                .filter_map(|i| s.episodes_model.row_data(i))
                .filter(|c| c.has_image)
                .map(|c| (c.id.clone(), c.image.clone()))
                .collect();
            let cards: Vec<_> = episodes
                .iter()
                .map(|e| {
                    let mut card = cards::episode_card(e);
                    if let Some((_, img)) = old.iter().find(|(id, _)| id.as_str() == e.id) {
                        card.image = img.clone();
                        card.has_image = true;
                    }
                    card
                })
                .collect();
            s.episodes_model.set_vec(cards);
            let list = episodes.clone();
            s.detail.borrow_mut().episodes = episodes;
            let model = s.episodes_model.clone();
            cards::load_all_images(s, &model, &list, cards::CardImage::Wide, None);
        });
    });
}

// --- Aktionen ---

pub fn select_season(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    ui.global::<DetailState>().set_selected_season(index);
    load_episodes(state, ui, index.max(0) as usize, false);
}

pub fn play(state: &Rc<AppState>, ui: &AppWindow, from_start: bool) {
    let item = state.detail.borrow().item.clone();
    let Some(item) = item else { return };
    if item.kind == BaseItemKind::Series {
        crate::playback::play_series(state, ui, &item.id);
    } else if item.kind.is_playable() {
        crate::playback::play(state, ui, item, None, from_start);
    }
}

pub fn play_episode(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let episode = state
        .detail
        .borrow()
        .episodes
        .get(index.max(0) as usize)
        .cloned();
    if let Some(episode) = episode {
        crate::playback::play(state, ui, episode, None, false);
    }
}

pub fn toggle_played(state: &Rc<AppState>, ui: &AppWindow) {
    let item = state.detail.borrow().item.clone();
    let Some(item) = item else { return };
    let played = !item.user_data.as_ref().is_some_and(|d| d.played);
    set_played(state, &item.id, played);
    let d = ui.global::<DetailState>();
    let mut card = d.get_item();
    card.played = played;
    card.progress = 0.0;
    d.set_item(card);
    d.set_can_resume(false);
    d.set_play_label("Abspielen".into());
    if item.kind == BaseItemKind::Series {
        // Alle Folgen der Serie wechseln mit.
        let ids: Vec<String> = state
            .detail
            .borrow()
            .episodes
            .iter()
            .map(|e| e.id.clone())
            .collect();
        for id in ids {
            mark_local(state, &id, played);
        }
    }
}

pub fn toggle_episode_played(state: &Rc<AppState>, index: i32) {
    let episode = state
        .detail
        .borrow()
        .episodes
        .get(index.max(0) as usize)
        .cloned();
    if let Some(e) = episode {
        let played = !e.user_data.as_ref().is_some_and(|d| d.played);
        set_played(state, &e.id, played);
    }
}

fn mark_local(state: &AppState, id: &str, played: bool) {
    cards::update_user_data(state, id, |d| {
        d.played = played;
        d.playback_position_ticks = 0;
        d.played_percentage = None;
    });
    for model in cards::all_models(state) {
        cards::update_cards(&model, id, |c| {
            c.played = played;
            c.progress = 0.0;
        });
    }
}

fn set_played(state: &Rc<AppState>, id: &str, played: bool) {
    mark_local(state, id, played);
    let Some(client) = state.client() else { return };
    let id = id.to_owned();
    state.rt.spawn(async move {
        if let Err(e) = client.set_played(&id, played).await {
            tracing::warn!("Gesehen-Status nicht gespeichert: {e}");
        }
    });
}

pub fn toggle_favorite(state: &Rc<AppState>, ui: &AppWindow) {
    let item = state.detail.borrow().item.clone();
    let Some(item) = item else { return };
    let favorite = !item.user_data.as_ref().is_some_and(|d| d.is_favorite);
    cards::update_user_data(state, &item.id, |d| d.is_favorite = favorite);
    for model in cards::all_models(state) {
        cards::update_cards(&model, &item.id, |c| c.favorite = favorite);
    }
    let d = ui.global::<DetailState>();
    let mut card = d.get_item();
    card.favorite = favorite;
    d.set_item(card);
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        match client.set_favorite(&item.id, favorite).await {
            Ok(()) => {
                run_ui(|s, _| crate::library::invalidate(s, crate::state::LibKind::Favorites, None))
            }
            Err(e) => tracing::warn!("Favorit nicht gespeichert: {e}"),
        }
    });
}
