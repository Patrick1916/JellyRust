//! Bilder laden: Festplatten-Cache, begrenzter Speicher-Cache und
//! höchstens sechs gleichzeitige Downloads.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use jf_api::models::BaseItemDto;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::state::{AppState, run_ui};

/// Höhe für Poster und Querformat-Karten.
pub const CARD_HEIGHT: u32 = 360;
/// Höhe für große Hintergrundbilder.
pub const BACKDROP_HEIGHT: u32 = 720;
/// Höhe der Kapitelbilder in der Kapitelliste.
const CHAPTER_HEIGHT: u32 = 120;
/// So viele Bytes dekodierter Bilder hält der Speicher-Cache höchstens.
const CACHE_BYTES: usize = 192 << 20;

/// Welches Bild in welcher Größe.
#[derive(Debug, Clone)]
pub struct ImageSpec {
    pub item_id: String,
    pub image_type: &'static str,
    pub tag: String,
    pub height: u32,
    /// Nummer bei Bildern mit mehreren Einträgen (Kapitelbilder).
    pub index: Option<u32>,
}

impl ImageSpec {
    fn from_tuple(t: Option<(String, &'static str, String)>, height: u32) -> Option<Self> {
        t.map(|(item_id, image_type, tag)| Self {
            item_id,
            image_type,
            tag,
            height,
            index: None,
        })
    }

    /// Vorschaubild eines Kapitels.
    pub fn chapter(item_id: &str, index: u32, tag: &str) -> Self {
        Self {
            item_id: item_id.to_string(),
            image_type: "Chapter",
            tag: tag.to_string(),
            height: CHAPTER_HEIGHT,
            index: Some(index),
        }
    }

    pub fn poster(item: &BaseItemDto) -> Option<Self> {
        Self::from_tuple(item.poster_image(), CARD_HEIGHT)
    }

    pub fn wide(item: &BaseItemDto) -> Option<Self> {
        Self::from_tuple(item.wide_image(), CARD_HEIGHT)
    }

    pub fn thumb(item: &BaseItemDto) -> Option<Self> {
        Self::from_tuple(item.thumb_image(), CARD_HEIGHT)
    }

    pub fn backdrop(item: &BaseItemDto) -> Option<Self> {
        Self::from_tuple(item.backdrop_image(), BACKDROP_HEIGHT)
    }

    pub fn card(item: &BaseItemDto, wide: bool) -> Option<Self> {
        if wide {
            Self::wide(item)
        } else {
            Self::poster(item)
        }
    }

    /// Dateiname im Bild-Cache.
    pub fn file_name(&self) -> String {
        self.key()
    }

    fn key(&self) -> String {
        let safe = |s: &str| {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        };
        let index = self.index.map(|i| format!("{i}")).unwrap_or_default();
        format!(
            "{}_{}{}_{}_{}",
            safe(&self.item_id),
            self.image_type,
            index,
            safe(&self.tag),
            self.height
        )
    }
}

struct Entry {
    image: Image,
    bytes: usize,
    stamp: u64,
}

/// Zuletzt benutzte Bilder im Speicher, damit Seitenwechsel ohne erneutes
/// Dekodieren auskommen.
#[derive(Default)]
pub struct ImageCache {
    entries: HashMap<String, Entry>,
    total: usize,
    clock: u64,
}

impl ImageCache {
    fn get(&mut self, key: &str) -> Option<Image> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.stamp = clock;
            e.image.clone()
        })
    }

    fn insert(&mut self, key: String, image: Image) {
        let size = image.size();
        let bytes = size.width as usize * size.height as usize * 4;
        self.clock += 1;
        if let Some(old) = self.entries.insert(
            key,
            Entry {
                image,
                bytes,
                stamp: self.clock,
            },
        ) {
            self.total -= old.bytes;
        }
        self.total += bytes;
        while self.total > CACHE_BYTES && self.entries.len() > 1 {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.stamp)
                .map(|(k, _)| k.clone());
            match oldest.and_then(|k| self.entries.remove(&k)) {
                Some(e) => self.total -= e.bytes,
                None => break,
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total = 0;
    }
}

/// Liegt das Bild schon dekodiert im Speicher?
pub fn is_cached(state: &AppState, spec: &ImageSpec) -> bool {
    state.images.borrow().entries.contains_key(&spec.key())
}

/// Unscharfe Farbvorschau aus dem BlurHash des Servers (wie in der
/// Jellyfin-Weboberfläche), sofort verfügbar, bis das echte Bild da ist.
pub fn placeholder(item: &BaseItemDto, spec: &ImageSpec) -> Option<Image> {
    placeholder_from_hash(item.blur_hash(spec.image_type, &spec.tag)?)
}

/// Unscharfe Vorschau aus einem BlurHash.
pub fn placeholder_from_hash(hash: &str) -> Option<Image> {
    // Winzig dekodieren; die Oberfläche skaliert weich hoch.
    let (w, h) = (24, 24);
    let pixels = blurhash::decode(hash, w, h, 1.0).ok()?;
    Some(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
        &pixels, w, h,
    )))
}

/// Prüft vor dem Download, ob das Bild noch gebraucht wird.
pub type StillWanted = Arc<dyn Fn() -> bool + Send + Sync>;

/// Lädt ein Bild und ruft `apply` im UI-Thread auf (`None` bei Fehler oder
/// wenn es nicht mehr gebraucht wurde). Liegt es schon im Speicher, wird
/// `apply` sofort aufgerufen.
pub fn load(
    state: &Rc<AppState>,
    spec: ImageSpec,
    still_wanted: Option<StillWanted>,
    apply: impl FnOnce(&Rc<AppState>, Option<Image>) + 'static,
) {
    let key = spec.key();
    let cached = state.images.borrow_mut().get(&key);
    if let Some(image) = cached {
        apply(state, Some(image));
        return;
    }
    let Some(client) = state.client() else {
        apply(state, None);
        return;
    };

    // Der Callback bleibt im UI-Thread; nach Tokio geht nur seine Nummer.
    let id = state.next_generation();
    CALLBACKS.with(|c| c.borrow_mut().insert(id, Box::new(apply)));

    let limit = state.image_limit.clone();
    let cache_file = cache_path(state, &key);
    state.rt.spawn(async move {
        let _permit = limit.acquire_owned().await;
        let wanted = still_wanted.is_none_or(|f| f());
        let pixels = if wanted {
            fetch(&client, &spec, cache_file).await
        } else {
            None
        };
        run_ui(move |s, _ui| {
            let image = pixels.map(Image::from_rgba8);
            if let Some(image) = &image {
                s.images.borrow_mut().insert(key, image.clone());
            }
            if let Some(cb) = CALLBACKS.with(|c| c.borrow_mut().remove(&id)) {
                cb(s, image);
            }
        });
    });
}

type Callback = Box<dyn FnOnce(&Rc<AppState>, Option<Image>)>;

thread_local! {
    static CALLBACKS: std::cell::RefCell<HashMap<u64, Callback>> = Default::default();
}

fn cache_path(state: &AppState, key: &str) -> PathBuf {
    state.paths.image_cache_dir().join(key)
}

/// Lädt ein Bild nur auf die Platte (ohne Dekodieren). `true`, wenn es
/// schon da war oder geladen wurde.
pub async fn download_to_disk(client: &jf_api::Client, spec: &ImageSpec, path: PathBuf) -> bool {
    if tokio::fs::metadata(&path).await.is_ok() {
        return true;
    }
    let url = client.image_url(&spec.item_id, spec.image_type, Some(&spec.tag), spec.height);
    match client.fetch_image(url).await {
        Ok(bytes) => tokio::fs::write(&path, &bytes).await.is_ok(),
        Err(_) => false,
    }
}

async fn fetch(
    client: &jf_api::Client,
    spec: &ImageSpec,
    cache_file: PathBuf,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let bytes = match tokio::fs::read(&cache_file).await {
        Ok(b) => b,
        Err(_) => {
            let url = match spec.index {
                Some(index) => {
                    client.chapter_image_url(&spec.item_id, index, &spec.tag, spec.height)
                }
                None => {
                    client.image_url(&spec.item_id, spec.image_type, Some(&spec.tag), spec.height)
                }
            };
            let bytes = client.fetch_image(url).await.ok()?;
            let _ = tokio::fs::write(&cache_file, &bytes).await;
            bytes
        }
    };
    let height = spec.height;
    tokio::task::spawn_blocking(move || decode(&bytes, height))
        .await
        .ok()
        .flatten()
}

pub fn decode(bytes: &[u8], height: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.height() > height {
        img.thumbnail(u32::MAX, height)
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
