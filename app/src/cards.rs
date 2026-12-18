//! Karten für Raster und Zeilen: Texte, Fortschritt, Bilder.

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{Model, SharedString, VecModel};

use crate::images::{self, ImageSpec, StillWanted};
use crate::state::AppState;
use crate::{ItemCard, util};

/// "S1:F2" für Folgen.
pub fn episode_code(item: &BaseItemDto) -> String {
    match (item.parent_index_number, item.index_number) {
        (Some(s), Some(e)) => format!("S{s}:F{e}"),
        (None, Some(e)) => format!("Folge {e}"),
        _ => String::new(),
    }
}

pub fn runtime_seconds(item: &BaseItemDto) -> Option<f64> {
    item.run_time_ticks
        .map(jf_api::ticks_to_seconds)
        .filter(|s| *s > 0.0)
}

/// Fortschritt 0..1 einer angefangenen Wiedergabe.
pub fn progress(item: &BaseItemDto) -> f32 {
    let Some(d) = item.user_data.as_ref() else {
        return 0.0;
    };
    if d.played || d.playback_position_ticks <= 0 {
        return 0.0;
    }
    if let Some(p) = d.played_percentage {
        return (p / 100.0).clamp(0.0, 1.0) as f32;
    }
    match item.run_time_ticks {
        Some(total) if total > 0 => (d.playback_position_ticks as f64 / total as f64) as f32,
        _ => 0.0,
    }
}

pub fn card_for(item: &BaseItemDto) -> ItemCard {
    let runtime = runtime_seconds(item);
    let subtitle = match item.kind {
        BaseItemKind::Episode => {
            let mut parts = vec![];
            if let Some(series) = &item.series_name {
                parts.push(series.clone());
            }
            let code = episode_code(item);
            if !code.is_empty() {
                parts.push(code);
            }
            parts.join(" · ")
        }
        BaseItemKind::Series => {
            let mut parts = vec![];
            if let Some(y) = item.production_year {
                parts.push(y.to_string());
            }
            parts.push("Serie".into());
            parts.join(" · ")
        }
        BaseItemKind::Season => item.series_name.clone().unwrap_or_default(),
        BaseItemKind::BoxSet => "Sammlung".into(),
        BaseItemKind::Folder | BaseItemKind::CollectionFolder => "Ordner".into(),
        _ => {
            let mut parts = vec![];
            if let Some(y) = item.production_year {
                parts.push(y.to_string());
            }
            if let Some(r) = runtime {
                parts.push(util::format_runtime(r));
            }
            parts.join(" · ")
        }
    };
    let data = item.user_data.as_ref();
    ItemCard {
        id: item.id.clone().into(),
        title: item.name.clone().into(),
        subtitle: subtitle.into(),
        overview: item.overview.clone().unwrap_or_default().into(),
        kind: item.kind.as_str().into(),
        image: Default::default(),
        has_image: false,
        played: data.is_some_and(|d| d.played),
        favorite: data.is_some_and(|d| d.is_favorite),
        progress: progress(item),
        badge: Default::default(),
        imdb: Default::default(),
    }
}

/// Karte für Folgen in der Staffelliste: Titel mit Nummer, Laufzeit.
pub fn episode_card(item: &BaseItemDto) -> ItemCard {
    let mut card = card_for(item);
    let number = item
        .index_number
        .map(|n| format!("{n}. "))
        .unwrap_or_default();
    card.title = format!("{number}{}", item.name).into();
    card.subtitle = runtime_seconds(item)
        .map(util::format_runtime)
        .unwrap_or_default()
        .into();
    card
}

/// Setzt das Bild einer Karte, sofern an der Stelle noch derselbe Eintrag steht.
pub fn set_image(model: &VecModel<ItemCard>, index: usize, id: &str, image: slint::Image) {
    if let Some(mut card) = model.row_data(index)
        && card.id.as_str() == id
    {
        card.image = image;
        card.has_image = true;
        model.set_row_data(index, card);
    }
}

/// Zeigt die unscharfe Vorschau, solange das Bild noch nicht im Speicher liegt.
pub fn show_placeholder(
    state: &AppState,
    model: &VecModel<ItemCard>,
    index: usize,
    item: &BaseItemDto,
    spec: &ImageSpec,
) {
    if images::is_cached(state, spec) {
        return;
    }
    if let Some(image) = images::placeholder(item, spec) {
        set_image(model, index, &item.id, image);
    }
}

/// Welches Bild eine Karte zeigt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardImage {
    /// Hochformat-Poster.
    Poster,
    /// Querformat, bei Folgen ihr eigenes Bild (Folgenlisten).
    Wide,
    /// Querformat-Thumbnail, bei Folgen das der Serie (Startseite).
    Thumb,
}

/// Lädt die Bilder aller Karten eines kleinen Modells (Zeilen, Suche, Folgen).
pub fn load_all_images(
    state: &Rc<AppState>,
    model: &Rc<VecModel<ItemCard>>,
    items: &[BaseItemDto],
    kind: CardImage,
    still_wanted: Option<StillWanted>,
) {
    for (index, item) in items.iter().enumerate() {
        let spec = match kind {
            CardImage::Poster => ImageSpec::poster(item),
            CardImage::Wide => ImageSpec::wide(item),
            CardImage::Thumb => ImageSpec::thumb(item),
        };
        let Some(spec) = spec else {
            continue;
        };
        show_placeholder(state, model, index, item, &spec);
        let weak = Rc::downgrade(model);
        let id = item.id.clone();
        images::load(state, spec, still_wanted.clone(), move |_s, image| {
            if let (Some(model), Some(image)) = (weak.upgrade(), image) {
                set_image(&model, index, &id, image);
            }
        });
    }
}

/// Übernimmt gesehen/Favorit/Fortschritt in alle Karten mit dieser ID.
pub fn update_cards(model: &VecModel<ItemCard>, id: &str, f: impl Fn(&mut ItemCard)) {
    let id = SharedString::from(id);
    for i in 0..model.row_count() {
        if let Some(mut card) = model.row_data(i)
            && card.id == id
        {
            f(&mut card);
            model.set_row_data(i, card);
        }
    }
}

/// Alle Modelle, in denen Karten vorkommen können.
pub fn all_models(state: &AppState) -> Vec<Rc<VecModel<ItemCard>>> {
    let mut models = vec![
        state.library_model.clone(),
        state.episodes_model.clone(),
        state.search_model.clone(),
    ];
    models.extend(state.home.borrow().models.iter().cloned());
    models
}

/// Aktualisiert die gespeicherten Benutzerdaten eines Eintrags überall.
pub fn update_user_data(state: &AppState, id: &str, f: impl Fn(&mut jf_api::models::UserItemData)) {
    let apply = |item: &mut BaseItemDto| {
        if item.id == id {
            f(item.user_data.get_or_insert_with(Default::default));
        }
    };
    state.library.borrow_mut().items.iter_mut().for_each(apply);
    state.search.borrow_mut().items.iter_mut().for_each(apply);
    {
        let mut d = state.detail.borrow_mut();
        d.episodes.iter_mut().for_each(apply);
        if let Some(item) = d.item.as_mut() {
            apply(item);
        }
    }
    for row in state.home.borrow_mut().rows.iter_mut() {
        row.iter_mut().for_each(apply);
    }
}
