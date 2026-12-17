//! Startseite: Titelbild, Weiterschauen, nächste Folgen, Neues je Bibliothek.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, HomeRow, HomeState, ItemCard, cards, util};

const RESUME_LIMIT: u32 = 16;
const NEXT_UP_LIMIT: u32 = 16;
const LATEST_LIMIT: u32 = 20;
/// Titel, die im großen Titelbild wechseln.
const HERO_COUNT: usize = 8;
/// So lange bleibt ein Titel im Titelbild stehen.
const HERO_SECONDS: u64 = 12;
/// So lange werden die Zufallstitel weiterverwendet (kein Nachladen beim
/// Seitenwechsel).
const HERO_KEEP: std::time::Duration = std::time::Duration::from_secs(30 * 60);

use crate::cache::Row as RowData;

pub fn clear_ui(ui: &AppWindow) {
    let h = ui.global::<HomeState>();
    h.set_rows(ModelRc::new(VecModel::from(Vec::<HomeRow>::new())));
    h.set_has_hero(false);
    h.set_status("".into());
}

/// Lädt die Startseite (neu). Bestehende Zeilen bleiben bis zur Antwort stehen.
pub fn load(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    let generation = state.next_generation();
    state.home.borrow_mut().generation = generation;
    let h = ui.global::<HomeState>();
    h.set_loading(true);
    h.set_status("".into());

    let libraries: Vec<(String, String, Option<String>)> = state
        .libraries
        .borrow()
        .iter()
        .map(|l| (l.id.clone(), l.name.clone(), l.collection_type.clone()))
        .collect();

    let need_featured = {
        let home = state.home.borrow();
        home.heroes.len() < 2 || home.heroes_loaded.is_none_or(|t| t.elapsed() > HERO_KEEP)
    };
    state.rt.spawn(async move {
        let featured_request = async {
            if need_featured {
                client.random_featured(HERO_COUNT as u32).await.ok()
            } else {
                None
            }
        };
        let (resume, next_up, featured) = tokio::join!(
            client.resume_items(RESUME_LIMIT),
            client.next_up(NEXT_UP_LIMIT),
            featured_request
        );
        let featured: Vec<BaseItemDto> = featured
            .map(|r| r.items)
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.backdrop_image().is_some())
            .collect();
        // "Neu in ..." für alle Bibliotheken gleichzeitig anfragen.
        let mut tasks = tokio::task::JoinSet::new();
        for (pos, (id, name, kind)) in libraries.into_iter().enumerate() {
            if !matches!(kind.as_deref(), Some("movies" | "tvshows") | None) {
                continue;
            }
            let client = client.clone();
            tasks.spawn(async move { (pos, name, client.latest(Some(&id), LATEST_LIMIT).await) });
        }
        let mut latest = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            let Ok((pos, name, result)) = joined else {
                continue;
            };
            match result {
                Ok(items) if !items.is_empty() => latest.push((pos, name, items)),
                Ok(_) => {}
                Err(e) => tracing::debug!("Neu in {name}: {e}"),
            }
        }
        latest.sort_by_key(|(pos, _, _)| *pos);
        let failed = resume.is_err() && next_up.is_err() && latest.is_empty();
        let error = resume.as_ref().err().map(|e| e.to_string());

        let mut rows = Vec::new();
        if let Ok(r) = resume
            && !r.items.is_empty()
        {
            rows.push(RowData {
                title: "Weiterschauen".into(),
                wide: true,
                items: r.items,
            });
        }
        if let Ok(r) = next_up
            && !r.items.is_empty()
        {
            rows.push(RowData {
                title: "Nächste Folgen".into(),
                wide: true,
                items: r.items,
            });
        }
        for (_, name, items) in latest {
            rows.push(RowData {
                title: format!("Neu in {name}"),
                wide: false,
                items,
            });
        }

        run_ui(move |s, ui| {
            if s.home.borrow().generation != generation {
                return;
            }
            let h = ui.global::<HomeState>();
            h.set_loading(false);
            if failed && !s.home.borrow().rows.is_empty() {
                // Server gerade nicht erreichbar: der Stand vom letzten
                // Start bleibt stehen.
                tracing::warn!(
                    "Startseite nicht aktualisiert: {}",
                    error.unwrap_or_default()
                );
                return;
            }
            if failed {
                h.set_status(
                    format!(
                        "Die Startseite konnte nicht geladen werden.\n{}",
                        error.unwrap_or_default()
                    )
                    .into(),
                );
                return;
            }
            crate::cache::save(s, &rows);
            apply(s, ui, rows, featured);
        });
    });
}

/// Zeigt die Startseite vom letzten Start, bis die frische Antwort da ist.
pub fn show_cached(state: &Rc<AppState>, ui: &AppWindow, rows: Vec<RowData>) {
    if rows.is_empty() {
        return;
    }
    apply(state, ui, rows, Vec::new());
}

fn pick_hero(rows: &[RowData]) -> Option<BaseItemDto> {
    let with_backdrop = |i: &&BaseItemDto| i.backdrop_image().is_some();
    // Zuerst Angefangenes, dann das Neueste mit Hintergrundbild.
    rows.iter()
        .flat_map(|r| r.items.iter())
        .find(with_backdrop)
        .cloned()
}

pub fn hero_meta(item: &BaseItemDto) -> String {
    let mut parts = vec![];
    if item.kind == BaseItemKind::Episode {
        let code = cards::episode_code(item);
        parts.push(if code.is_empty() {
            item.name.clone()
        } else {
            format!("{code} · {}", item.name)
        });
    } else if let Some(y) = item.production_year {
        parts.push(y.to_string());
    }
    if let Some(r) = cards::runtime_seconds(item) {
        parts.push(util::format_runtime(r));
    }
    if let Some(rating) = &item.official_rating {
        parts.push(rating.clone());
    }
    if let Some(c) = item.community_rating {
        parts.push(format!("★ {c:.1}"));
    }
    parts.join("  ·  ")
}

fn apply(state: &Rc<AppState>, ui: &AppWindow, rows: Vec<RowData>, featured: Vec<BaseItemDto>) {
    let h = ui.global::<HomeState>();
    // Zufällige Titel aus allen Bibliotheken. Schon vorhandene bleiben
    // stehen (samt gezeigtem Titel); ohne beides (Start aus dem
    // Zwischenspeicher, Fehler) das Erste mit Hintergrundbild.
    let fresh_heroes = !featured.is_empty();
    let keep_heroes = !fresh_heroes && state.home.borrow().heroes.len() > 1;
    let heroes = if fresh_heroes {
        featured
    } else if keep_heroes {
        state.home.borrow().heroes.clone()
    } else {
        pick_hero(&rows).into_iter().collect()
    };
    let models: Vec<Rc<VecModel<ItemCard>>> = rows
        .iter()
        .map(|r| {
            Rc::new(VecModel::from(
                r.items.iter().map(cards::card_for).collect::<Vec<_>>(),
            ))
        })
        .collect();
    let ui_rows: Vec<HomeRow> = rows
        .iter()
        .zip(&models)
        .map(|(r, m)| HomeRow {
            title: r.title.clone().into(),
            wide: r.wide,
            items: ModelRc::from(m.clone()),
        })
        .collect();
    h.set_rows(ModelRc::new(VecModel::from(ui_rows)));
    if rows.is_empty() {
        h.set_status("Noch nichts zu sehen. Füge in Jellyfin Filme oder Serien hinzu.".into());
    }

    {
        let mut home = state.home.borrow_mut();
        home.rows = rows.iter().map(|r| r.items.clone()).collect();
        home.models = models.clone();
        if fresh_heroes {
            home.heroes_loaded = Some(std::time::Instant::now());
        }
        if !keep_heroes {
            home.hero_index = 0;
        }
        home.heroes = heroes;
    }
    let (index, heroes) = {
        let home = state.home.borrow();
        (
            home.hero_index.min(home.heroes.len().saturating_sub(1)),
            home.heroes.clone(),
        )
    };
    h.set_hero_count(heroes.len() as i32);
    let unchanged = keep_heroes
        && h.get_has_hero()
        && state.home.borrow().hero.as_ref().map(|h| &h.id) == heroes.get(index).map(|h| &h.id);
    if !unchanged {
        show_hero(state, ui, index);
    }
    start_hero_timer(state);
    // Hintergrundbilder aller Titel vorab laden, damit das Weiterblättern
    // sofort klappt.
    for item in heroes.iter() {
        if let Some(spec) = ImageSpec::backdrop(item)
            && !images::is_cached(state, &spec)
        {
            images::load(state, spec, None, |_, _| {});
        }
    }

    for (row, model) in rows.iter().zip(&models) {
        let kind = if row.wide {
            cards::CardImage::Thumb
        } else {
            cards::CardImage::Poster
        };
        cards::load_all_images(state, model, &row.items, kind, None);
    }
}

/// Zeigt den Titel Nummer `index` im großen Titelbild.
fn show_hero(state: &Rc<AppState>, ui: &AppWindow, index: usize) {
    let h = ui.global::<HomeState>();
    let (hero, generation) = {
        let mut home = state.home.borrow_mut();
        home.hero_index = index;
        home.hero = home.heroes.get(index).cloned();
        (home.hero.clone(), home.generation)
    };
    h.set_hero_index(index as i32);
    let Some(item) = hero else {
        h.set_has_hero(false);
        crate::trailer::stop(state, ui);
        return;
    };
    let mut card = cards::card_for(&item);
    if item.kind == BaseItemKind::Episode
        && let Some(series) = &item.series_name
    {
        card.title = series.clone().into();
    }
    h.set_hero(card);
    h.set_hero_meta(hero_meta(&item).into());
    h.set_has_hero(true);
    crate::trailer::schedule(state, ui, &item);

    let item_id = item.id.clone();
    let still_current = move |s: &AppState| {
        let home = s.home.borrow();
        home.generation == generation && home.hero.as_ref().is_some_and(|h| h.id == item_id)
    };
    if let Some(spec) = ImageSpec::backdrop(&item) {
        if !images::is_cached(state, &spec)
            && let Some(blur) = images::placeholder(&item, &spec)
        {
            ui.global::<HomeState>().set_hero_backdrop(blur);
        }
        images::load(state, spec, None, move |s, image| {
            if !still_current(s) {
                return;
            }
            if let (Some(image), Some(ui)) = (image, s.ui.upgrade()) {
                ui.global::<HomeState>().set_hero_backdrop(image);
            }
        });
    }
}

fn item_at(state: &AppState, row: i32, index: i32) -> Option<BaseItemDto> {
    let home = state.home.borrow();
    home.rows
        .get(row.max(0) as usize)?
        .get(index.max(0) as usize)
        .cloned()
}

pub fn open_item(state: &Rc<AppState>, ui: &AppWindow, row: i32, index: i32) {
    if let Some(item) = item_at(state, row, index) {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play_item(state: &Rc<AppState>, ui: &AppWindow, row: i32, index: i32) {
    if let Some(item) = item_at(state, row, index) {
        crate::nav::play_item(state, ui, &item);
    }
}

pub fn open_hero(state: &Rc<AppState>, ui: &AppWindow) {
    let hero = state.home.borrow().hero.clone();
    if let Some(item) = hero {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play_hero(state: &Rc<AppState>, ui: &AppWindow) {
    let hero = state.home.borrow().hero.clone();
    if let Some(item) = hero {
        crate::nav::play_item(state, ui, &item);
    }
}

/// Blättert im Titelbild vor (`+1`) oder zurück (`-1`).
pub fn step_hero(state: &Rc<AppState>, ui: &AppWindow, delta: i32) {
    let (count, index) = {
        let home = state.home.borrow();
        (home.heroes.len(), home.hero_index)
    };
    if count < 2 {
        return;
    }
    let next = (index as i64 + delta as i64).rem_euclid(count as i64) as usize;
    show_hero(state, ui, next);
    // Nach einem Klick wieder die volle Zeit stehen lassen.
    start_hero_timer(state);
}

/// Wechselt das Titelbild regelmäßig, solange die Startseite offen ist und
/// kein Trailer läuft.
fn start_hero_timer(state: &Rc<AppState>) {
    if state.home.borrow().heroes.len() < 2 {
        state.hero_timer.stop();
        return;
    }
    state.hero_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(HERO_SECONDS),
        || {
            let s = crate::state::state();
            let Some(ui) = s.ui.upgrade() else { return };
            let on_home = ui.get_page() == crate::Page::Main
                && s.current_route() == Some(crate::state::Route::Home)
                && s.playback.borrow().is_none();
            if on_home && !crate::trailer::active(&s) {
                let (count, index) = {
                    let home = s.home.borrow();
                    (home.heroes.len(), home.hero_index)
                };
                if count > 1 {
                    show_hero(&s, &ui, (index + 1) % count);
                }
            }
        },
    );
}
