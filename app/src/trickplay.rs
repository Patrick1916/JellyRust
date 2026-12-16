//! Trickplay: kleine Vorschaubilder über der Zeitleiste beim Spulen.
//!
//! Jellyfin legt viele Vorschaubilder als Raster in große Kachelbilder (JPEG).
//! Die Kacheln werden bei Bedarf geladen; im Speicher bleiben nur die
//! komprimierten Bytes und die zuletzt dekodierte Kachel.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use jf_api::models::TrickplayInfo;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, PlayerState};

/// Gewünschte Breite der Vorschaubilder in Pixeln.
pub const PREFERRED_WIDTH: u32 = 320;

pub struct Trickplay {
    pub item_id: String,
    pub source_id: String,
    pub info: TrickplayInfo,
    /// JPEG-Bytes je Kachelnummer.
    tiles: HashMap<u32, Vec<u8>>,
    /// Zuletzt dekodierte Kachel.
    decoded: Option<(u32, SharedPixelBuffer<Rgba8Pixel>)>,
    pending: HashSet<u32>,
    /// Zuletzt angefragte Position in Sekunden.
    wanted: f64,
}

impl Trickplay {
    pub fn new(item_id: String, source_id: String, info: TrickplayInfo) -> Self {
        Self {
            item_id,
            source_id,
            info,
            tiles: HashMap::new(),
            decoded: None,
            pending: HashSet::new(),
            wanted: -1.0,
        }
    }
}

/// Schneidet ein Vorschaubild aus einer Kachel.
fn crop(
    sheet: &SharedPixelBuffer<Rgba8Pixel>,
    col: u32,
    row: u32,
    w: u32,
    h: u32,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let (x0, y0) = (col * w, row * h);
    if x0 + w > sheet.width() || y0 + h > sheet.height() || w == 0 || h == 0 {
        return None;
    }
    let src = sheet.as_slice();
    let stride = sheet.width() as usize;
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let dst = out.make_mut_slice();
    for y in 0..h as usize {
        let from = (y0 as usize + y) * stride + x0 as usize;
        dst[y * w as usize..(y + 1) * w as usize].copy_from_slice(&src[from..from + w as usize]);
    }
    Some(out)
}

fn decode(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        img.as_raw(),
        img.width(),
        img.height(),
    ))
}

/// Die Oberfläche fragt ein Vorschaubild für `seconds` an.
pub fn preview_at(state: &Rc<AppState>, ui: &AppWindow, seconds: f64) {
    let request = {
        let mut pb = state.playback.borrow_mut();
        let Some(tp) = pb.as_mut().and_then(|pb| pb.trickplay.as_mut()) else {
            ui.global::<PlayerState>().set_has_preview(false);
            return;
        };
        tp.wanted = seconds;
        let Some((tile, col, row)) = tp.info.locate(seconds) else {
            return;
        };
        if let Some((decoded_tile, sheet)) = &tp.decoded
            && *decoded_tile == tile
        {
            if let Some(thumb) = crop(sheet, col, row, tp.info.width, tp.info.height) {
                let p = ui.global::<PlayerState>();
                p.set_preview_image(Image::from_rgba8(thumb));
                p.set_has_preview(true);
            }
            return;
        }
        if !tp.pending.insert(tile) {
            return;
        }
        (
            tp.item_id.clone(),
            tp.source_id.clone(),
            tp.info.width,
            tile,
            tp.tiles.get(&tile).cloned(),
        )
    };
    let Some(client) = state.client() else { return };
    let (item_id, source_id, width, tile, cached) = request;
    state.rt.spawn(async move {
        let bytes = match cached {
            Some(b) => Some(b),
            None => {
                let url = client.trickplay_tile_url(&item_id, width, tile, &source_id);
                client.fetch_image(url).await.ok()
            }
        };
        let decoded = match bytes.clone() {
            Some(b) => tokio::task::spawn_blocking(move || decode(&b))
                .await
                .ok()
                .flatten(),
            None => None,
        };
        run_ui(move |s, ui| {
            let wanted = {
                let mut pb = s.playback.borrow_mut();
                let Some(tp) = pb.as_mut().and_then(|pb| pb.trickplay.as_mut()) else {
                    return;
                };
                if tp.item_id != item_id {
                    return;
                }
                tp.pending.remove(&tile);
                if let Some(b) = bytes {
                    tp.tiles.insert(tile, b);
                }
                match decoded {
                    Some(sheet) => tp.decoded = Some((tile, sheet)),
                    None => return,
                }
                tp.wanted
            };
            // Die Maus steht womöglich schon woanders: aktuelle Position zeigen.
            if wanted >= 0.0 {
                preview_at(s, ui, wanted);
            }
        });
    });
}

/// Lädt nach dem Start der Wiedergabe die Trickplay-Infos.
pub fn load_info(state: &Rc<AppState>, item_id: String, source_id: String) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let info = client
            .trickplay_info(&item_id, Some(&source_id), PREFERRED_WIDTH)
            .await;
        run_ui(move |s, _ui| {
            let Ok(Some((source, info))) = info else {
                return;
            };
            if let Some(pb) = s.playback.borrow_mut().as_mut()
                && pb.item.id == item_id
            {
                tracing::debug!(
                    "Trickplay: {} Bilder à {} px",
                    info.thumbnail_count,
                    info.width
                );
                pb.trickplay = Some(Trickplay::new(item_id.clone(), source, info));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_takes_the_right_cell() {
        // 4x2 Kachel aus 2x1 großen Bildern: Pixelwert = Spalte + 10 * Zeile
        let mut sheet = SharedPixelBuffer::<Rgba8Pixel>::new(4, 2);
        for (i, px) in sheet.make_mut_slice().iter_mut().enumerate() {
            let (x, y) = (i % 4, i / 4);
            *px = Rgba8Pixel::new((x + 10 * y) as u8, 0, 0, 255);
        }
        let cell = crop(&sheet, 1, 1, 2, 1).unwrap();
        let reds: Vec<u8> = cell.as_slice().iter().map(|p| p.r).collect();
        assert_eq!(reds, vec![12, 13]);
        assert!(crop(&sheet, 2, 0, 2, 1).is_none());
    }
}
