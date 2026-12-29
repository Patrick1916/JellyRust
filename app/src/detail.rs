//! Detailseite für Filme, Serien und Folgen.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, DetailState, RatingChip, SeasonTab, cards, imdb_ratings, util};

fn meta(item: &BaseItemDto) -> String {
    let mut parts = vec![];
    match item.kind {
        BaseItemKind::Episode => {
            // Der Serienname steht davor, als Link (`series-name`).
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

fn decimal(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

fn chip(label: &str, value: String, note: &str, colors: (u32, u32), url: String) -> RatingChip {
    RatingChip {
        label: label.into(),
        value: value.into(),
        note: note.into(),
        background: slint::Color::from_argb_encoded(0xff00_0000 | colors.0),
        foreground: slint::Color::from_argb_encoded(0xff00_0000 | colors.1),
        url: url.into(),
    }
}

/// Bewertungen und Links zu IMDb, Rotten Tomatoes, TMDB und TVDB. Die
/// IMDb-Wertung kommt direkt von IMDb, sonst aus Seerr; Rotten Tomatoes aus
/// Seerr (falls verbunden) ergänzt die Werte des Jellyfin-Servers.
fn rating_chips(
    item: &BaseItemDto,
    seerr: Option<&seerr::Ratings>,
    imdb: Option<&(f64, Option<String>)>,
) -> Vec<RatingChip> {
    let id = |key: &str| {
        item.provider_ids
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    };
    let mut chips = Vec::new();
    let imdb_value = imdb
        .map(|(v, _)| *v)
        .or(seerr.and_then(|r| r.imdb))
        .map(decimal)
        .unwrap_or_default();
    let imdb_url = id("Imdb")
        .or_else(|| imdb.and_then(|(_, id)| id.clone()))
        .map(|i| format!("https://www.imdb.com/title/{i}/"))
        .or_else(|| seerr.and_then(|r| r.imdb_url.clone()));
    if let Some(url) = imdb_url {
        chips.push(chip("IMDb", imdb_value, "", (0xf5c518, 0x000000), url));
    }
    let critics = seerr
        .and_then(|r| r.rt_critics)
        .or(item.critic_rating.map(|r| r.round() as i32));
    let audience = seerr.and_then(|r| r.rt_audience);
    let rt_url = seerr.and_then(|r| r.rt_url.clone()).unwrap_or_default();
    if let Some(c) = critics {
        let note = if audience.is_some() { "Kritiker" } else { "" };
        chips.push(chip(
            "Rotten Tomatoes",
            format!("{c} %"),
            note,
            (0xfa320a, 0xffffff),
            rt_url.clone(),
        ));
    }
    if let Some(a) = audience {
        chips.push(chip(
            "Rotten Tomatoes",
            format!("{a} %"),
            "Publikum",
            (0xfa320a, 0xffffff),
            rt_url,
        ));
    }
    let tmdb_kind = match item.kind {
        BaseItemKind::Movie => Some("movie"),
        BaseItemKind::Series => Some("tv"),
        _ => None,
    };
    if let (Some(kind), Some(tmdb)) = (tmdb_kind, id("Tmdb")) {
        let value = item
            .community_rating
            .map(|r| decimal(r as f64))
            .unwrap_or_default();
        chips.push(chip(
            "TMDB",
            value,
            "",
            (0x01b4e4, 0x0d253f),
            format!("https://www.themoviedb.org/{kind}/{tmdb}"),
        ));
    }
    let tvdb_kind = match item.kind {
        BaseItemKind::Movie => "movie",
        BaseItemKind::Episode => "episode",
        _ => "series",
    };
    if let Some(tvdb) = id("Tvdb") {
        chips.push(chip(
            "TVDB",
            String::new(),
            "",
            (0x6cd491, 0x0b1f12),
            format!("https://www.thetvdb.com/dereferrer/{tvdb_kind}/{tvdb}"),
        ));
    }
    chips
}

/// Baut die Bewertungs-Chips aus allem, was bisher geladen ist.
fn update_chips(state: &AppState, ui: &AppWindow) {
    let detail = state.detail.borrow();
    let Some(item) = detail.item.as_ref() else {
        return;
    };
    let chips = rating_chips(
        item,
        detail.seerr_ratings.as_ref(),
        detail.imdb_rating.as_ref(),
    );
    ui.global::<DetailState>()
        .set_ratings(ModelRc::new(VecModel::from(chips)));
}

/// Zeigt die Bewertungen; IMDb-Werte kommen direkt von IMDb (bei Folgen über
/// die Serie), Rotten Tomatoes aus Seerr.
fn show_ratings(state: &Rc<AppState>, ui: &AppWindow, item: &BaseItemDto, generation: u64) {
    {
        let mut detail = state.detail.borrow_mut();
        detail.seerr_ratings = None;
        detail.imdb_rating = None;
    }
    let chips = rating_chips(item, None, None);
    let d = ui.global::<DetailState>();
    // Steht die TMDB-Wertung schon als Chip da, entfällt der Stern.
    if chips
        .iter()
        .any(|c| c.label == "TMDB" && !c.value.is_empty())
    {
        d.set_rating("".into());
    }
    d.set_ratings(ModelRc::new(VecModel::from(chips)));
    load_imdb(state, item, generation);
    let media_type = match item.kind {
        BaseItemKind::Movie => seerr::MediaType::Movie,
        BaseItemKind::Series => seerr::MediaType::Tv,
        _ => return,
    };
    let Some(tmdb) = item
        .provider_ids
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("Tmdb"))
        .and_then(|(_, v)| v.parse::<i64>().ok())
    else {
        return;
    };
    let Some(client) = state.seerr.borrow().clone() else {
        return;
    };
    state.rt.spawn(async move {
        let ratings = match client.ratings(media_type, tmdb).await {
            Ok(r) => r,
            Err(e) => {
                tracing::debug!("Keine Bewertungen aus Seerr: {e}");
                return;
            }
        };
        run_ui(move |s, ui| {
            if s.detail.borrow().generation != generation {
                return;
            }
            s.detail.borrow_mut().seerr_ratings = Some(ratings);
            update_chips(s, ui);
        });
    });
}

/// IMDb-Wertung der Seite: Filme und Serien direkt, Folgen aus den Wertungen
/// ihrer Serie (die Folge selbst hat in Jellyfin oft keine IMDb-Kennung).
fn load_imdb(state: &Rc<AppState>, item: &BaseItemDto, generation: u64) {
    let set = move |s: &Rc<AppState>, ui: &AppWindow, value: Option<(f64, Option<String>)>| {
        if s.detail.borrow().generation != generation || value.is_none() {
            return;
        }
        s.detail.borrow_mut().imdb_rating = value;
        update_chips(s, ui);
    };
    match item.kind {
        BaseItemKind::Movie | BaseItemKind::Series => {
            if let Some(id) = imdb_ratings::imdb_id(item) {
                imdb_ratings::title(state, &id, move |s, ui, rating| {
                    set(s, ui, rating.map(|r| (r.value, None)));
                });
            }
        }
        BaseItemKind::Episode => {
            let Some(series_id) = item.series_id.clone() else {
                return;
            };
            let Some(client) = state.client() else { return };
            let episode = item.clone();
            state.rt.spawn(async move {
                let series = client.item(&series_id).await;
                run_ui(move |s, _ui| {
                    if s.detail.borrow().generation != generation {
                        return;
                    }
                    let series_imdb = series.ok().as_ref().and_then(imdb_ratings::imdb_id);
                    match series_imdb {
                        Some(sid) => imdb_ratings::series(s, &sid, move |s, ui, ratings| {
                            let found = ratings.as_ref().and_then(|r| {
                                r.episode(
                                    imdb_ratings::imdb_id(&episode).as_deref(),
                                    episode.parent_index_number,
                                    episode.index_number,
                                )
                                .and_then(|e| Some((e.rating?.value, Some(e.imdb_id.clone()))))
                            });
                            set(s, ui, found);
                        }),
                        // Ohne Serienkennung: Folge direkt, falls sie eine hat.
                        None => {
                            if let Some(id) = imdb_ratings::imdb_id(&episode) {
                                imdb_ratings::title(s, &id, move |s, ui, rating| {
                                    set(s, ui, rating.map(|r| (r.value, None)));
                                });
                            }
                        }
                    }
                });
            });
        }
        _ => {}
    }
}

/// Staffelkacheln (Durchschnitt) und Folgenliste mit IMDb-Wertungen versehen.
fn show_series_imdb(state: &Rc<AppState>, generation: u64) {
    let id = state
        .detail
        .borrow()
        .item
        .as_ref()
        .filter(|i| i.kind == BaseItemKind::Series)
        .and_then(imdb_ratings::imdb_id);
    let Some(id) = id else { return };
    imdb_ratings::series(state, &id, move |s, ui, ratings| {
        if s.detail.borrow().generation != generation {
            return;
        }
        let Some(ratings) = ratings else { return };
        let detail = s.detail.borrow();
        let tabs = ui.global::<DetailState>().get_seasons();
        for (i, season) in detail.seasons.iter().enumerate() {
            let label = imdb_ratings::season_label(&ratings, season);
            if let Some(mut tab) = tabs.row_data(i)
                && tab.id.as_str() == season.id
                && tab.card.imdb.as_str() != label
            {
                tab.card.imdb = label.into();
                tabs.set_row_data(i, tab);
            }
        }
        for (i, episode) in detail.episodes.iter().enumerate() {
            let value = imdb_ratings::episode_value(&ratings, episode)
                .map(imdb_ratings::format)
                .unwrap_or_default();
            if let Some(mut card) = s.episodes_model.row_data(i)
                && card.id.as_str() == episode.id
                && card.imdb.as_str() != value
            {
                card.imdb = value.into();
                s.episodes_model.set_row_data(i, card);
            }
        }
    });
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
    d.set_series_name("".into());
    d.set_studios(ModelRc::new(VecModel::from(
        Vec::<slint::SharedString>::new(),
    )));
    d.set_ratings(ModelRc::new(VecModel::from(Vec::<RatingChip>::new())));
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
    // Zurück von einer anderen Detailseite: die gemeinte Seite neu zeigen.
    if let Some(crate::state::Route::Detail { id: wanted }) = state.current_route()
        && id.as_deref() != Some(wanted.as_str())
    {
        show(state, ui, &wanted);
        return;
    }
    let Some(id) = id else {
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
    d.set_series_name(
        if item.kind == BaseItemKind::Episode {
            item.series_name.clone().unwrap_or_default()
        } else {
            String::new()
        }
        .into(),
    );
    d.set_studios(ModelRc::new(VecModel::from(
        item.studios
            .iter()
            .map(|s| slint::SharedString::from(s.name.as_str()))
            .collect::<Vec<_>>(),
    )));
    show_ratings(state, ui, &item, generation);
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
            show_series_imdb(s, generation);
            load_episodes(s, ui, selected, !fresh);
            load_season_people(s, selected);
        });
    });
}

/// Zahl der Folgen einer Staffel. `ChildCount` zählt bei Jellyfin 12.0 jede
/// Dateiversion einer Folge (z. B. 1080p und 4K) einzeln, passt also nicht zur
/// Zahl der ungesehenen Folgen. `RecursiveItemCount` zählt wie diese.
fn episode_total(season: &BaseItemDto) -> i32 {
    season
        .recursive_item_count
        .or(season.child_count)
        .unwrap_or(0)
}

/// Kachel einer Staffel: Poster, Folgenzahl bzw. was noch offen ist.
fn season_card(season: &BaseItemDto) -> crate::ItemCard {
    let mut card = cards::card_for(season);
    let total = episode_total(season);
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
            let detail_generation = s.detail.borrow().generation;
            show_series_imdb(s, detail_generation);
            let model = s.episodes_model.clone();
            cards::load_all_images(s, &model, &list, cards::CardImage::Wide, None);
        });
    });
}

// --- Aktionen ---

/// Folge: zur Serie.
pub fn open_series(state: &Rc<AppState>, ui: &AppWindow) {
    let id = state
        .detail
        .borrow()
        .item
        .as_ref()
        .and_then(|i| i.series_id.clone());
    if let Some(id) = id {
        crate::nav::push(state, ui, crate::state::Route::Detail { id });
    }
}

/// Alle Titel eines Studios.
pub fn open_studio(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let studio = state
        .detail
        .borrow()
        .item
        .as_ref()
        .and_then(|i| i.studios.get(usize::try_from(index).ok()?).cloned());
    if let Some(studio) = studio {
        crate::nav::push(
            state,
            ui,
            crate::state::Route::Library(crate::state::LibView::studio(studio.id, studio.name)),
        );
    }
}

/// Öffnet einen Link im Browser. Nur https und keine Zeichen, die die
/// Kommandozeile (Windows `start`) anders deuten könnte.
pub fn open_link(url: &str) {
    let safe = url.starts_with("https://")
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "&|^<>\"%`".contains(c));
    if !safe {
        tracing::warn!("Link nicht geöffnet (ungültig): {url}");
        return;
    }
    if let Err(e) = crate::update::open_url(url) {
        tracing::warn!("Link nicht geöffnet: {e}");
    }
}

pub fn select_season(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    ui.global::<DetailState>().set_selected_season(index);
    // Alte Folgen stehen lassen, bis die neuen da sind: sonst schrumpft die
    // Seite kurz und springt nach oben.
    load_episodes(state, ui, index.max(0) as usize, true);
    load_season_people(state, index.max(0) as usize);
}

/// Besetzung der gewählten Staffel (z. B. wenn die Hauptrollen wechseln);
/// ohne eigene Angaben die der Serie.
fn load_season_people(state: &Rc<AppState>, season_index: usize) {
    let Some(client) = state.client() else { return };
    let (season_id, generation) = {
        let d = state.detail.borrow();
        let Some(season) = d.seasons.get(season_index) else {
            return;
        };
        (season.id.clone(), d.generation)
    };
    state.rt.spawn(async move {
        let season = client.item(&season_id).await;
        run_ui(move |s, _ui| {
            let people = {
                let d = s.detail.borrow();
                if d.generation != generation {
                    return;
                }
                match season {
                    Ok(season) if !season.people.is_empty() => season.people,
                    _ => d
                        .item
                        .as_ref()
                        .map(|i| i.people.clone())
                        .unwrap_or_default(),
                }
            };
            crate::people::show_people(s, &people);
        });
    });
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

/// Klick auf eine Folgenzeile: Seite der Folge öffnen.
pub fn open_episode(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let episode = state
        .detail
        .borrow()
        .episodes
        .get(index.max(0) as usize)
        .cloned();
    if let Some(episode) = episode {
        crate::nav::open_item(state, ui, &episode);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Zwei Folgen in je zwei Versionen: `ChildCount` 5, tatsächlich 3 Folgen.
    #[test]
    fn season_counts_each_episode_once() {
        let season = |unplayed| BaseItemDto {
            kind: jf_api::models::BaseItemKind::Season,
            child_count: Some(5),
            recursive_item_count: Some(3),
            user_data: Some(jf_api::models::UserItemData {
                unplayed_item_count: Some(unplayed),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(season_card(&season(3)).subtitle, "3 Folgen");
        assert_eq!(season_card(&season(1)).subtitle, "1 von 3 offen");
    }
}
