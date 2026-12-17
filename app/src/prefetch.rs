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
        }
    });
}
