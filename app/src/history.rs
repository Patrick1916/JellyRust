//! Verlauf: zuletzt gesehene Filme und Folgen, nach Tagen gruppiert, mit
//! einfachen Kennzahlen (Anzahl, gesehene Zeit, meistgesehene Serie).

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, Datelike, Local, NaiveDate};
use jf_api::models::{BaseItemDto, BaseItemKind};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, run_ui};
use crate::{AppWindow, HistoryEntry, HistoryState, StatTile, cards};

/// So viele Einträge zeigt die Liste.
const LIST_LIMIT: u32 = 150;

#[derive(Default)]
pub struct HistoryData {
    pub generation: u64,
    pub items: Vec<BaseItemDto>,
}

/// Zeitpunkt, zu dem ein Eintrag zuletzt gesehen wurde (Ortszeit).
fn played_at(item: &BaseItemDto) -> Option<DateTime<Local>> {
    let raw = item.user_data.as_ref()?.last_played_date.as_deref()?;
    let parsed = DateTime::parse_from_rfc3339(raw).ok()?;
    // Jellyfin setzt für „ohne Datum“ das Jahr 1.
    (parsed.year() > 1970).then(|| parsed.with_timezone(&Local))
}

/// Überschrift für einen Tag: „Heute“, „Gestern“, „Montag“ (diese Woche)
/// oder das Datum.
fn day_header(day: NaiveDate, today: NaiveDate) -> String {
    let diff = (today - day).num_days();
    match diff {
        0 => "Heute".into(),
        1 => "Gestern".into(),
        2..=6 => weekday_name(day.weekday()).into(),
        _ if day.year() == today.year() => {
            format!("{}. {}", day.day(), month_name(day.month()))
        }
        _ => format!("{}. {} {}", day.day(), month_name(day.month()), day.year()),
    }
}

fn weekday_name(day: chrono::Weekday) -> &'static str {
    use chrono::Weekday::*;
    match day {
        Mon => "Montag",
        Tue => "Dienstag",
        Wed => "Mittwoch",
        Thu => "Donnerstag",
        Fri => "Freitag",
        Sat => "Samstag",
        Sun => "Sonntag",
    }
}

fn month_name(month: u32) -> &'static str {
    [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ][(month.clamp(1, 12) - 1) as usize]
}

/// Dauer als „12 Std.“ bzw. „45 Min.“ (ab 100 Stunden in Tagen).
fn duration_text(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as i64;
    if minutes < 60 {
        format!("{minutes} Min.")
    } else if minutes < 100 * 60 {
        let hours = seconds / 3600.0;
        if hours < 10.0 {
            format!("{} Std.", format!("{hours:.1}").replace('.', ","))
        } else {
            format!("{} Std.", hours.round() as i64)
        }
    } else {
        format!("{} Tage", (seconds / 86400.0).round() as i64)
    }
}

fn count_text(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[derive(Debug, Default, PartialEq)]
struct Stats {
    movies: usize,
    episodes: usize,
    total_seconds: f64,
    week_count: usize,
    week_seconds: f64,
    month_count: usize,
    month_seconds: f64,
    top_series: Option<(String, usize)>,
}

/// Wertet alle gesehenen Einträge aus (jeder Titel zählt einmal).
fn compute(items: &[BaseItemDto], now: DateTime<Local>) -> Stats {
    let mut stats = Stats::default();
    let mut series: HashMap<&str, usize> = HashMap::new();
    for item in items {
        let runtime = cards::runtime_seconds(item).unwrap_or(0.0);
        match item.kind {
            BaseItemKind::Movie => stats.movies += 1,
            BaseItemKind::Episode => {
                stats.episodes += 1;
                if let Some(name) = item.series_name.as_deref() {
                    *series.entry(name).or_default() += 1;
                }
            }
            _ => continue,
        }
        stats.total_seconds += runtime;
        if let Some(at) = played_at(item) {
            let age = now - at;
            if age.num_days() < 7 {
                stats.week_count += 1;
                stats.week_seconds += runtime;
            }
            if age.num_days() < 30 {
                stats.month_count += 1;
                stats.month_seconds += runtime;
            }
        }
    }
    stats.top_series = series
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(name, n)| (name.to_string(), n));
    stats
}

fn tiles(stats: &Stats) -> Vec<StatTile> {
    vec![
        StatTile {
            value: count_text(stats.movies, "Film", "Filme").into(),
            label: "FILME GESEHEN".into(),
            detail: "".into(),
        },
        StatTile {
            value: count_text(stats.episodes, "Folge", "Folgen").into(),
            label: "FOLGEN GESEHEN".into(),
            detail: "".into(),
        },
        StatTile {
            value: duration_text(stats.total_seconds).into(),
            label: "GESEHENE ZEIT".into(),
            detail: "insgesamt".into(),
        },
        StatTile {
            value: duration_text(stats.week_seconds).into(),
            label: "LETZTE 7 TAGE".into(),
            detail: count_text(stats.week_count, "Titel", "Titel").into(),
        },
        StatTile {
            value: duration_text(stats.month_seconds).into(),
            label: "LETZTE 30 TAGE".into(),
            detail: count_text(stats.month_count, "Titel", "Titel").into(),
        },
    ]
}

/// Einträge mit Tagesüberschriften. Titel ohne Datum (nur als gesehen
/// markiert) fehlen in der Liste.
fn entries(items: &[BaseItemDto], now: DateTime<Local>) -> (Vec<BaseItemDto>, Vec<HistoryEntry>) {
    let today = now.date_naive();
    let mut last_day = None;
    let mut kept = Vec::new();
    let mut rows = Vec::new();
    for item in items {
        let Some(at) = played_at(item) else { continue };
        let day = at.date_naive();
        let header = if last_day != Some(day) {
            last_day = Some(day);
            day_header(day, today)
        } else {
            String::new()
        };
        let card = cards::card_for(item);
        rows.push(HistoryEntry {
            header: header.into(),
            title: card.title,
            subtitle: card.subtitle,
            time_text: at.format("%H:%M").to_string().into(),
            image: Default::default(),
            has_image: false,
        });
        kept.push(item.clone());
    }
    (kept, rows)
}

/// Seite betreten: lädt Liste und Kennzahlen neu.
pub fn show(state: &Rc<AppState>, ui: &AppWindow) {
    let Some(client) = state.client() else { return };
    let generation = state.next_generation();
    state.history.borrow_mut().generation = generation;
    let h = ui.global::<HistoryState>();
    h.set_loading(true);
    h.set_status("".into());
    if h.get_entries().row_count() == 0 {
        h.set_stats(ModelRc::new(VecModel::from(Vec::<StatTile>::new())));
    }

    let list_client = client.clone();
    state.rt.spawn(async move {
        let list = list_client.played_items(Some(LIST_LIMIT)).await;
        run_ui(move |s, ui| {
            if s.history.borrow().generation != generation {
                return;
            }
            let h = ui.global::<HistoryState>();
            h.set_loading(false);
            let list = match list {
                Ok(l) => l,
                Err(e) => {
                    h.set_status(format!("Verlauf konnte nicht geladen werden: {e}").into());
                    return;
                }
            };
            let (items, rows) = entries(&list.items, Local::now());
            if rows.is_empty() {
                h.set_status("Noch nichts gesehen. Was du anschaust, erscheint hier.".into());
            }
            let model = Rc::new(VecModel::from(rows));
            h.set_entries(ModelRc::from(model.clone()));
            for (index, item) in items.iter().enumerate() {
                let Some(spec) = ImageSpec::thumb(item) else {
                    continue;
                };
                let model = model.clone();
                images::load(s, spec, None, move |s, image| {
                    if s.history.borrow().generation != generation {
                        return;
                    }
                    if let (Some(image), Some(mut row)) = (image, model.row_data(index)) {
                        row.image = image;
                        row.has_image = true;
                        model.set_row_data(index, row);
                    }
                });
            }
            s.history.borrow_mut().items = items;
        });
    });

    state.rt.spawn(async move {
        let all = client.played_items(None).await;
        run_ui(move |s, ui| {
            if s.history.borrow().generation != generation {
                return;
            }
            let Ok(all) = all else { return };
            let stats = compute(&all.items, Local::now());
            let h = ui.global::<HistoryState>();
            h.set_stats(ModelRc::new(VecModel::from(tiles(&stats))));
            h.set_top_series(
                stats
                    .top_series
                    .map(|(name, n)| {
                        format!(
                            "Meistgesehene Serie: {name} ({})",
                            count_text(n, "Folge", "Folgen")
                        )
                    })
                    .unwrap_or_default()
                    .into(),
            );
        });
    });
}

fn item_at(state: &AppState, index: i32) -> Option<BaseItemDto> {
    state
        .history
        .borrow()
        .items
        .get(usize::try_from(index).ok()?)
        .cloned()
}

pub fn open(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::play_item(state, ui, &item);
    }
}

/// Abmelden: alles vergessen.
pub fn clear(state: &AppState, ui: &AppWindow) {
    *state.history.borrow_mut() = HistoryData::default();
    let h = ui.global::<HistoryState>();
    h.set_entries(ModelRc::new(VecModel::from(Vec::<HistoryEntry>::new())));
    h.set_stats(ModelRc::new(VecModel::from(Vec::<StatTile>::new())));
    h.set_top_series("".into());
    h.set_status("".into());
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use jf_api::models::UserItemData;

    fn watched(kind: BaseItemKind, series: Option<&str>, minutes: i64, at: &str) -> BaseItemDto {
        BaseItemDto {
            kind,
            series_name: series.map(Into::into),
            run_time_ticks: Some(minutes * 60 * 10_000_000),
            user_data: Some(UserItemData {
                played: true,
                play_count: 1,
                last_played_date: Some(at.into()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn counts_and_durations() {
        let now = Local.with_ymd_and_hms(2026, 12, 16, 20, 0, 0).unwrap();
        let recent = (now - chrono::Duration::days(2)).to_rfc3339();
        let older = (now - chrono::Duration::days(20)).to_rfc3339();
        let items = vec![
            watched(BaseItemKind::Movie, None, 120, &recent),
            watched(BaseItemKind::Episode, Some("A"), 30, &older),
            watched(
                BaseItemKind::Episode,
                Some("A"),
                30,
                "0001-01-01T00:00:00.0000000Z",
            ),
            watched(BaseItemKind::Episode, Some("B"), 30, &recent),
        ];
        let stats = compute(&items, now);
        assert_eq!((stats.movies, stats.episodes), (1, 3));
        assert_eq!(stats.total_seconds, 210.0 * 60.0);
        assert_eq!((stats.week_count, stats.month_count), (2, 3));
        assert_eq!(stats.top_series, Some(("A".into(), 2)));
        // Ohne Datum: nicht in der Liste
        assert_eq!(entries(&items, now).1.len(), 3);
    }

    #[test]
    fn texts() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        assert_eq!(day_header(today, today), "Heute");
        assert_eq!(day_header(today.pred_opt().unwrap(), today), "Gestern");
        assert_eq!(
            day_header(NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(), today),
            "Sonntag"
        );
        assert_eq!(
            day_header(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(), today),
            "1. März"
        );
        assert_eq!(
            day_header(NaiveDate::from_ymd_opt(2025, 3, 1).unwrap(), today),
            "1. März 2025"
        );
        assert_eq!(duration_text(45.0 * 60.0), "45 Min.");
        assert_eq!(duration_text(90.0 * 60.0), "1,5 Std.");
        assert_eq!(duration_text(30.0 * 3600.0), "30 Std.");
        assert_eq!(duration_text(250.0 * 3600.0), "10 Tage");
    }
}
