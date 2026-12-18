//! IMDb-Wertungen direkt von IMDb: für Filme und Serien, je Folge und als
//! Durchschnitt je Staffel. Ergebnisse bleiben einige Stunden im Speicher,
//! damit Staffelwechsel und Zurückblättern nichts neu laden.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use imdb::{Rating, SeriesRatings};
use jf_api::models::BaseItemDto;

use crate::AppWindow;
use crate::state::{AppState, run_ui};

/// So lange gelten geladene Wertungen.
const TTL: Duration = Duration::from_secs(6 * 3600);

type SeriesWaiter = Box<dyn FnOnce(&Rc<AppState>, &AppWindow, Option<Arc<SeriesRatings>>)>;
type TitleWaiter = Box<dyn FnOnce(&Rc<AppState>, &AppWindow, Option<Rating>)>;
/// Geladene Wertungen mit Ladezeitpunkt (`None` = nicht zu bekommen).
type Cached<T> = (Instant, Option<T>);

pub struct ImdbState {
    client: imdb::Client,
    series: RefCell<HashMap<String, Cached<Arc<SeriesRatings>>>>,
    titles: RefCell<HashMap<String, Cached<Rating>>>,
    /// Laufende Abfragen je Serie, damit Staffelkacheln, Folgenliste und
    /// Folgenseite nur eine Anfrage auslösen.
    waiting: RefCell<HashMap<String, Vec<SeriesWaiter>>>,
    title_waiting: RefCell<HashMap<String, Vec<TitleWaiter>>>,
}

impl Default for ImdbState {
    fn default() -> Self {
        // Für Tests lässt sich IMDb durch einen eigenen Dienst ersetzen.
        let client = match std::env::var("JELLYRUST_IMDB_URL") {
            Ok(url) if !url.is_empty() => imdb::Client::with_endpoint(&url),
            _ => imdb::Client::new(),
        };
        Self {
            client,
            series: Default::default(),
            titles: Default::default(),
            waiting: Default::default(),
            title_waiting: Default::default(),
        }
    }
}

/// IMDb-Kennung eines Eintrags aus Jellyfin (`tt…`), falls vorhanden.
pub fn imdb_id(item: &BaseItemDto) -> Option<String> {
    item.provider_ids
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("Imdb"))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| imdb::valid_id(v))
}

/// „8,7“
pub fn format(value: f64) -> String {
    format!("{value:.1}").replace('.', ",")
}

/// Wertungen aller Folgen einer Serie; `done` läuft im UI-Thread, bei
/// Fehlern mit `None`.
pub fn series(
    state: &Rc<AppState>,
    series_imdb: &str,
    done: impl FnOnce(&Rc<AppState>, &AppWindow, Option<Arc<SeriesRatings>>) + 'static,
) {
    let key = series_imdb.to_ascii_lowercase();
    if let Some((at, cached)) = state.imdb.series.borrow().get(&key)
        && at.elapsed() < TTL
    {
        let cached = cached.clone();
        if let Some(ui) = state.ui.upgrade() {
            done(state, &ui, cached);
        }
        return;
    }
    {
        let mut waiting = state.imdb.waiting.borrow_mut();
        let entry = waiting.entry(key.clone()).or_default();
        entry.push(Box::new(done));
        if entry.len() > 1 {
            return;
        }
    }
    let client = state.imdb.client.clone();
    state.rt.spawn(async move {
        let result = client.series_ratings(&key).await;
        run_ui(move |s, ui| {
            let ratings = match result {
                Ok(r) => {
                    tracing::debug!("IMDb: {} Folgen für {key}", r.episodes.len());
                    Some(Arc::new(r))
                }
                Err(e) => {
                    tracing::warn!("IMDb-Wertungen für {key} nicht geladen: {e}");
                    None
                }
            };
            s.imdb
                .series
                .borrow_mut()
                .insert(key.clone(), (Instant::now(), ratings.clone()));
            let waiters = s.imdb.waiting.borrow_mut().remove(&key).unwrap_or_default();
            for w in waiters {
                w(s, ui, ratings.clone());
            }
        });
    });
}

/// Wertung eines einzelnen Titels (Film, Serie oder Folge).
pub fn title(
    state: &Rc<AppState>,
    imdb_id: &str,
    done: impl FnOnce(&Rc<AppState>, &AppWindow, Option<Rating>) + 'static,
) {
    let key = imdb_id.to_ascii_lowercase();
    if let Some((at, cached)) = state.imdb.titles.borrow().get(&key)
        && at.elapsed() < TTL
    {
        let cached = *cached;
        if let Some(ui) = state.ui.upgrade() {
            done(state, &ui, cached);
        }
        return;
    }
    {
        let mut waiting = state.imdb.title_waiting.borrow_mut();
        let entry = waiting.entry(key.clone()).or_default();
        entry.push(Box::new(done));
        if entry.len() > 1 {
            return;
        }
    }
    let client = state.imdb.client.clone();
    state.rt.spawn(async move {
        let result = client.title_rating(&key).await;
        run_ui(move |s, ui| {
            let rating = match result {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("IMDb-Wertung für {key} nicht geladen: {e}");
                    None
                }
            };
            s.imdb
                .titles
                .borrow_mut()
                .insert(key.clone(), (Instant::now(), rating));
            let waiters = s
                .imdb
                .title_waiting
                .borrow_mut()
                .remove(&key)
                .unwrap_or_default();
            for w in waiters {
                w(s, ui, rating);
            }
        });
    });
}

/// Wertung einer Folge aus den Serienwertungen (über Kennung oder Nummer).
pub fn episode_value(ratings: &SeriesRatings, episode: &BaseItemDto) -> Option<f64> {
    ratings
        .episode(
            imdb_id(episode).as_deref(),
            episode.parent_index_number,
            episode.index_number,
        )
        .and_then(|e| e.rating)
        .map(|r| r.value)
}

/// Text für die Staffelkachel: Durchschnitt der Folgen.
pub fn season_label(ratings: &SeriesRatings, season: &BaseItemDto) -> String {
    season
        .index_number
        .and_then(|n| ratings.season_average(n))
        .map(|(avg, _)| format!("Ø {}", format(avg)))
        .unwrap_or_default()
}
