//! Optional: alle Vorschaubilder der Bibliotheken im Hintergrund auf die
//! Platte laden, damit beim Blättern nichts mehr nachlädt.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use jf_api::ItemsQuery;
use jf_api::models::BaseItemKind;
use slint::ComponentHandle;

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, SettingsState};

/// Laufende Runde; jede neue Runde (oder `stop`) beendet die alte.
static RUN: AtomicU64 = AtomicU64::new(0);
/// Einträge je Abfrage.
const PAGE: u32 = 500;
/// Gleichzeitige Downloads (bewusst wenige, der Server soll nicht leiden).
const PARALLEL: usize = 3;

pub fn stop() {
    RUN.fetch_add(1, Ordering::SeqCst);
}

fn set_status(text: String) {
    run_ui(move |_, ui| ui.global::<SettingsState>().set_cache_status(text.into()));
}

pub fn set_enabled(state: &Rc<AppState>, ui: &AppWindow, on: bool) {
    stop();
    if !on {
        ui.global::<SettingsState>().set_cache_status("".into());
        return;
    }
    let Some(client) = state.client() else { return };
    let run = RUN.load(Ordering::SeqCst);
    let dir = state.paths.image_cache_dir();
    let still = move || RUN.load(Ordering::SeqCst) == run;
    ui.global::<SettingsState>()
        .set_cache_status("Suche Vorschaubilder …".into());
    state.rt.spawn(async move {
        // Alle Einträge einsammeln
        let mut specs: Vec<ImageSpec> = Vec::new();
        let mut start = 0;
        loop {
            if !still() {
                return;
            }
            let q = ItemsQuery {
                recursive: true,
                include_item_types: vec![
                    BaseItemKind::Movie,
                    BaseItemKind::Series,
                    BaseItemKind::Season,
                    BaseItemKind::Episode,
                    BaseItemKind::BoxSet,
                ],
                start_index: Some(start),
                limit: Some(PAGE),
                ..Default::default()
            };
            let Ok(page) = client.items(&q).await else {
                set_status("Vorschaubilder: Server nicht erreichbar.".into());
                return;
            };
            for item in &page.items {
                let wanted = match item.kind {
                    BaseItemKind::Episode => vec![ImageSpec::wide(item)],
                    BaseItemKind::Season => vec![ImageSpec::poster(item)],
                    _ => vec![ImageSpec::poster(item), ImageSpec::thumb(item)],
                };
                specs.extend(wanted.into_iter().flatten());
            }
            start += page.items.len() as u32;
            if page.items.is_empty() || start >= page.total_record_count {
                break;
            }
        }
        specs.sort_by(|a, b| {
            a.item_id
                .cmp(&b.item_id)
                .then(a.image_type.cmp(b.image_type))
        });
        specs.dedup_by(|a, b| {
            a.item_id == b.item_id && a.image_type == b.image_type && a.tag == b.tag
        });

        let total = specs.len();
        let done = Arc::new(AtomicU64::new(0));
        let limit = Arc::new(tokio::sync::Semaphore::new(PARALLEL));
        let mut tasks = Vec::with_capacity(total);
        for spec in specs {
            if !still() {
                return;
            }
            let permit = limit.clone().acquire_owned().await;
            let client = client.clone();
            let path = dir.join(spec.file_name());
            let done = done.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = permit;
                if still() {
                    images::download_to_disk(&client, &spec, path).await;
                }
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                if n.is_multiple_of(50) && still() {
                    set_status(format!("Lade Vorschaubilder: {n} von {total}"));
                }
            }));
        }
        for t in tasks {
            let _ = t.await;
        }
        if still() {
            set_status(format!("Alle {total} Vorschaubilder sind gespeichert."));
            run_ui(update_size);
        }
    });
}

/// Berechnet den belegten Platz des Bildspeichers und zeigt ihn an.
pub fn update_size(state: &Rc<AppState>, ui: &AppWindow) {
    ui.global::<SettingsState>().set_cache_size("".into());
    let dir = state.paths.image_cache_dir();
    state.rt.spawn_blocking(move || {
        let (bytes, files) = dir_size(&dir);
        let text = format!("{} ({} Bilder)", human_size(bytes), group_digits(files));
        run_ui(move |_, ui| ui.global::<SettingsState>().set_cache_size(text.into()));
    });
}

/// Löscht alle gespeicherten Bilder; bei „vorab speichern“ danach neu laden.
pub fn clear(state: &Rc<AppState>, ui: &AppWindow) {
    stop();
    let s = ui.global::<SettingsState>();
    s.set_cache_clearing(true);
    s.set_cache_status("".into());
    let dir = state.paths.image_cache_dir();
    state.rt.spawn_blocking(move || {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let path = e.path();
                let _ = if path.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
            }
        }
        let _ = std::fs::create_dir_all(&dir);
        run_ui(|s, ui| {
            s.images.borrow_mut().clear();
            ui.global::<SettingsState>().set_cache_clearing(false);
            update_size(s, ui);
            if s.config.borrow().cache_all_images.unwrap_or(false) {
                set_enabled(s, ui, true);
            } else {
                ui.global::<SettingsState>()
                    .set_cache_status("Bildspeicher gelöscht.".into());
            }
        });
    });
}

fn dir_size(dir: &std::path::Path) -> (u64, u64) {
    let mut bytes = 0;
    let mut files = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                let (b, f) = dir_size(&e.path());
                bytes += b;
                files += f;
            } else {
                bytes += meta.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn human_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= 1024.0 * MB {
        format!("{:.1} GB", b / (1024.0 * MB)).replace('.', ",")
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_nicely() {
        assert_eq!(human_size(512 * 1024), "512 KB");
        assert_eq!(human_size(300 * 1024 * 1024), "300 MB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024 / 2), "1,5 GB");
        assert_eq!(group_digits(4210), "4.210");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1234567), "1.234.567");
    }
}
