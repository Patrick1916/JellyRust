//! Poster laden: nur für den sichtbaren Bereich, mit Festplatten-Cache und
//! begrenzter Anzahl gleichzeitig im Speicher gehaltener Bilder.

use std::path::PathBuf;
use std::rc::Rc;

use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer};

use crate::state::{AppState, VisibleWindow, run_ui};

/// Zusätzlich geladene Einträge vor und hinter dem sichtbaren Bereich.
const PREFETCH: usize = 24;
/// Höchstens so viele dekodierte Bilder bleiben im Speicher.
const MAX_LOADED: usize = 240;
/// Angeforderte Bildhöhe in Pixeln.
const IMAGE_HEIGHT: u32 = 360;

/// Alles verwerfen (neue Ansicht).
pub fn reset(state: &Rc<AppState>) {
    let generation = state.browse.borrow().generation;
    let mut p = state.posters.borrow_mut();
    p.loaded.clear();
    p.pending.clear();
    p.first = 0;
    p.last = 0;
    *state.visible.lock().unwrap() = VisibleWindow {
        generation,
        first: 0,
        last: 0,
    };
}

/// Die Oberfläche meldet, welche Einträge gerade sichtbar sind.
pub fn visible_range(state: &Rc<AppState>, first: usize, last: usize) {
    {
        let mut p = state.posters.borrow_mut();
        p.first = first;
        p.last = last.max(first);
    }
    refresh(state);
}

/// Lädt fehlende Bilder im (erweiterten) sichtbaren Bereich und gibt weit
/// entfernte wieder frei.
pub fn refresh(state: &Rc<AppState>) {
    let Some(client) = state.client() else { return };
    let generation = state.browse.borrow().generation;
    let len = state.items_model.row_count();
    let (from, to) = {
        let p = state.posters.borrow();
        (
            p.first.saturating_sub(PREFETCH),
            (p.last + PREFETCH).min(len),
        )
    };
    *state.visible.lock().unwrap() = VisibleWindow {
        generation,
        first: from,
        last: to,
    };

    let wanted: Vec<(usize, String, String)> = {
        let b = state.browse.borrow();
        let p = state.posters.borrow();
        (from..to)
            .filter(|i| !p.loaded.contains(i) && !p.pending.contains(i))
            .filter_map(|i| {
                let item = b.items.get(i)?;
                let tag = item.primary_image_tag()?;
                Some((i, item.id.clone(), tag.to_owned()))
            })
            .collect()
    };

    for (index, item_id, tag) in wanted {
        state.posters.borrow_mut().pending.insert(index);
        let client = client.clone();
        let limit = state.image_limit.clone();
        let visible = state.visible.clone();
        let cache_file = cache_path(state, &item_id, &tag);
        state.rt.spawn(async move {
            let _permit = limit.acquire_owned().await;
            // Inzwischen weggescrollt? Dann nicht mehr laden.
            let still_wanted = {
                let v = visible.lock().unwrap();
                v.generation == generation && index >= v.first && index < v.last
            };
            let pixels = if still_wanted {
                load(&client, &item_id, &tag, cache_file).await
            } else {
                None
            };
            run_ui(move |s, _ui| apply(s, generation, index, &item_id, pixels));
        });
    }

    evict(state, from, to);
}

fn cache_path(state: &AppState, item_id: &str, tag: &str) -> PathBuf {
    let safe = |s: &str| {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
    };
    state
        .paths
        .image_cache_dir()
        .join(format!("{}_{}_{IMAGE_HEIGHT}", safe(item_id), safe(tag)))
}

async fn load(
    client: &jf_api::Client,
    item_id: &str,
    tag: &str,
    cache_file: PathBuf,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let bytes = match tokio::fs::read(&cache_file).await {
        Ok(b) => b,
        Err(_) => {
            let url = client.image_url(item_id, "Primary", Some(tag), IMAGE_HEIGHT);
            let bytes = client.fetch_image(url).await.ok()?;
            let _ = tokio::fs::write(&cache_file, &bytes).await;
            bytes
        }
    };
    tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()
        .flatten()
}

fn decode(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.height() > IMAGE_HEIGHT {
        img.thumbnail(u32::MAX, IMAGE_HEIGHT)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

fn apply(
    state: &Rc<AppState>,
    generation: u64,
    index: usize,
    item_id: &str,
    pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
) {
    if state.browse.borrow().generation != generation {
        return;
    }
    state.posters.borrow_mut().pending.remove(&index);
    let Some(pixels) = pixels else { return };
    let Some(mut card) = state.items_model.row_data(index) else {
        return;
    };
    if card.id.as_str() != item_id {
        return;
    }
    card.poster = Image::from_rgba8(pixels);
    card.has_poster = true;
    state.items_model.set_row_data(index, card);
    state.posters.borrow_mut().loaded.insert(index);
}

fn evict(state: &Rc<AppState>, from: usize, to: usize) {
    let victims: Vec<usize> = {
        let p = state.posters.borrow();
        if p.loaded.len() <= MAX_LOADED {
            return;
        }
        let keep_from = from.saturating_sub(PREFETCH * 2);
        let keep_to = to + PREFETCH * 2;
        p.loaded
            .iter()
            .copied()
            .filter(|i| *i < keep_from || *i >= keep_to)
            .collect()
    };
    for index in victims {
        state.posters.borrow_mut().loaded.remove(&index);
        if let Some(mut card) = state.items_model.row_data(index) {
            card.poster = Image::default();
            card.has_poster = false;
            state.items_model.set_row_data(index, card);
        }
    }
}
