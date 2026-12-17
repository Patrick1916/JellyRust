//! Kapitelmarken: Markierungen auf der Zeitleiste, Kapitelliste im Player,
//! Sprung zum vorigen bzw. nächsten Kapitel.

use std::rc::Rc;

use jf_api::models::ChapterInfo;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::state::{AppState, run_ui};
use crate::{AppWindow, ChapterItem, PlayerState, util};

/// Bis zu so vielen Sekunden nach Kapitelbeginn springt „voriges Kapitel“
/// ins vorherige statt an den Anfang des laufenden.
const RESTART_GRACE: f64 = 3.0;

/// Lädt Trickplay-Infos und Kapitel des laufenden Videos.
pub fn load_details(state: &Rc<AppState>, item_id: String, source_id: String) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        let details = client
            .playback_details(
                &item_id,
                Some(&source_id),
                crate::trickplay::PREFERRED_WIDTH,
            )
            .await;
        run_ui(move |s, ui| {
            let details = match details {
                Ok(d) => d,
                Err(e) => {
                    tracing::debug!("Keine Zusatzinfos für {item_id}: {e}");
                    return;
                }
            };
            let duration = {
                let mut pb = s.playback.borrow_mut();
                let Some(pb) = pb.as_mut().filter(|pb| pb.item.id == item_id) else {
                    return;
                };
                if let Some((source, info)) = details.trickplay {
                    tracing::debug!(
                        "Trickplay: {} Bilder à {} px",
                        info.thumbnail_count,
                        info.width
                    );
                    pb.trickplay = Some(crate::trickplay::Trickplay::new(
                        item_id.clone(),
                        source,
                        info,
                    ));
                }
                pb.chapters = usable(details.chapters, pb.duration);
                pb.duration
            };
            show(s, ui, &item_id, duration);
        });
    });
}

/// Sortiert die Kapitel und verwirft unbrauchbare. Ein einzelnes Kapitel
/// bringt nichts.
fn usable(mut chapters: Vec<ChapterInfo>, duration: f64) -> Vec<ChapterInfo> {
    chapters.sort_by_key(|c| c.start_position_ticks);
    chapters.dedup_by_key(|c| c.start_position_ticks);
    if duration > 0.0 {
        chapters.retain(|c| c.start_seconds() < duration);
    }
    if chapters.len() < 2 {
        chapters.clear();
    }
    chapters
}

fn name(chapter: &ChapterInfo, index: usize) -> String {
    match chapter.name.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => format!("Kapitel {}", index + 1),
    }
}

/// Überträgt die Kapitel in die Oberfläche und lädt deren Bilder.
fn show(state: &Rc<AppState>, ui: &AppWindow, item_id: &str, duration: f64) {
    let guard = state.playback.borrow();
    let Some(pb) = guard.as_ref() else { return };
    let items: Vec<ChapterItem> = pb
        .chapters
        .iter()
        .enumerate()
        .map(|(i, c)| ChapterItem {
            fraction: if duration > 0.0 {
                (c.start_seconds() / duration) as f32
            } else {
                0.0
            },
            name: name(c, i).into(),
            time_text: util::format_time(c.start_seconds()).into(),
            image: Default::default(),
            has_image: false,
        })
        .collect();
    // Bilder nur, wenn alle Kapitel eines haben; sonst wirkt die Liste löchrig.
    let tags: Option<Vec<String>> = pb.chapters.iter().map(|c| c.image_tag.clone()).collect();
    let position = pb.position;
    drop(guard);

    let model = Rc::new(VecModel::from(items));
    let p = ui.global::<PlayerState>();
    p.set_chapters(ModelRc::from(model.clone()));
    p.set_chapter_index(-1);
    update_current(state, ui, position);

    let Some(tags) = tags else { return };
    for (i, tag) in tags.into_iter().enumerate() {
        let spec = crate::images::ImageSpec::chapter(item_id, i as u32, &tag);
        let model = model.clone();
        let item_id = item_id.to_string();
        crate::images::load(state, spec, None, move |s, image| {
            let Some(image) = image else { return };
            let current = s.playback.borrow().as_ref().map(|pb| pb.item.id.clone());
            if current.as_deref() != Some(item_id.as_str()) {
                return;
            }
            if let Some(mut row) = model.row_data(i) {
                row.image = image;
                row.has_image = true;
                model.set_row_data(i, row);
            }
        });
    }
}

/// Entfernt die Kapitel aus der Oberfläche (neues Video).
pub fn clear(ui: &AppWindow) {
    let p = ui.global::<PlayerState>();
    p.set_chapters(ModelRc::new(VecModel::from(Vec::<ChapterItem>::new())));
    p.set_chapter_index(-1);
    p.set_preview_chapter("".into());
}

/// Nummer des Kapitels, in dem `seconds` liegt.
fn index_at(chapters: &[ChapterInfo], seconds: f64) -> Option<usize> {
    chapters
        .iter()
        .rposition(|c| c.start_seconds() <= seconds + 0.05)
}

/// Hebt das laufende Kapitel in der Liste hervor.
pub fn update_current(state: &AppState, ui: &AppWindow, position: f64) {
    let index = state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| index_at(&pb.chapters, position))
        .map_or(-1, |i| i as i32);
    let p = ui.global::<PlayerState>();
    if p.get_chapter_index() != index {
        p.set_chapter_index(index);
    }
}

/// Kapitelname für die Vorschau über der Zeitleiste.
pub fn preview(state: &AppState, ui: &AppWindow, seconds: f64) {
    let label = state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| index_at(&pb.chapters, seconds).map(|i| name(&pb.chapters[i], i)))
        .unwrap_or_default();
    let p = ui.global::<PlayerState>();
    if p.get_preview_chapter() != label.as_str() {
        p.set_preview_chapter(label.into());
    }
}

/// Springt an den Anfang des Kapitels `index`.
pub fn seek_to(state: &Rc<AppState>, index: i32) {
    let start = state.playback.borrow().as_ref().and_then(|pb| {
        let i = usize::try_from(index).ok()?;
        pb.chapters.get(i).map(ChapterInfo::start_seconds)
    });
    if let Some(start) = start {
        crate::playback::seek(state, start);
    }
}

/// Voriges (`-1`) bzw. nächstes (`1`) Kapitel.
pub fn step(state: &Rc<AppState>, direction: i32) {
    let target = state
        .playback
        .borrow()
        .as_ref()
        .and_then(|pb| target(&pb.chapters, pb.position, direction));
    if let Some(start) = target {
        crate::playback::seek(state, start);
    }
}

fn target(chapters: &[ChapterInfo], position: f64, direction: i32) -> Option<f64> {
    if chapters.is_empty() {
        return None;
    }
    let current = index_at(chapters, position);
    let index = if direction > 0 {
        current.map_or(0, |i| i + 1)
    } else {
        let i = current?;
        if position - chapters[i].start_seconds() > RESTART_GRACE || i == 0 {
            i
        } else {
            i - 1
        }
    };
    chapters.get(index).map(ChapterInfo::start_seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapter(seconds: i64) -> ChapterInfo {
        ChapterInfo {
            start_position_ticks: seconds * 10_000_000,
            ..Default::default()
        }
    }

    #[test]
    fn steps_between_chapters() {
        let list = vec![chapter(0), chapter(60), chapter(120)];
        assert_eq!(target(&list, 70.0, 1), Some(120.0));
        assert_eq!(target(&list, 130.0, 1), None);
        // Mitten im Kapitel: zurück an dessen Anfang
        assert_eq!(target(&list, 70.0, -1), Some(60.0));
        // Kurz nach Kapitelbeginn: ins vorige
        assert_eq!(target(&list, 61.0, -1), Some(0.0));
        assert_eq!(target(&list, 1.0, -1), Some(0.0));
    }

    #[test]
    fn drops_useless_chapters() {
        assert!(usable(vec![chapter(0)], 100.0).is_empty());
        let list = usable(
            vec![chapter(50), chapter(0), chapter(0), chapter(200)],
            100.0,
        );
        assert_eq!(list, vec![chapter(0), chapter(50)]);
        assert_eq!(name(&list[1], 1), "Kapitel 2");
    }
}
