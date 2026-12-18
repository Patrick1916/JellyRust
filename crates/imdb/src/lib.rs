//! `imdb`: IMDb-Bewertungen für Filme, Serien und einzelne Folgen.
//!
//! Abgefragt wird die öffentliche GraphQL-Schnittstelle, über die auch
//! imdb.com seine Seiten füllt; ein Schlüssel ist nicht nötig. Für eine
//! Serie kommen alle Folgen mit Staffel- und Folgennummer und ihrer Wertung
//! auf einmal (seitenweise zu je 250). IMDb selbst führt keine Wertung je
//! Staffel; dafür gibt es hier den Durchschnitt der bewerteten Folgen.

use std::time::Duration;

use reqwest::header;
use serde::Deserialize;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Ungültige IMDb-Kennung: {0}")]
    InvalidId(String),
    #[error("IMDb nicht erreichbar: {0}")]
    Http(#[from] reqwest::Error),
    #[error("IMDb antwortet mit Fehler {0}")]
    Status(u16),
    #[error("IMDb meldet: {0}")]
    Api(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Durchschnittswertung (0–10) und Zahl der Stimmen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    pub value: f64,
    pub votes: i64,
}

/// Eine Folge einer Serie mit ihrer Wertung (falls schon bewertet).
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeRating {
    /// IMDb-Kennung der Folge (`tt…`).
    pub imdb_id: String,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub rating: Option<Rating>,
}

/// Alle Folgen einer Serie mit Wertungen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesRatings {
    pub episodes: Vec<EpisodeRating>,
}

impl SeriesRatings {
    /// Eine Folge: zuerst über ihre IMDb-Kennung, sonst über Staffel und
    /// Folgennummer.
    pub fn episode(
        &self,
        imdb_id: Option<&str>,
        season: Option<i32>,
        episode: Option<i32>,
    ) -> Option<&EpisodeRating> {
        if let Some(id) = imdb_id.filter(|i| !i.is_empty())
            && let Some(e) = self
                .episodes
                .iter()
                .find(|e| e.imdb_id.eq_ignore_ascii_case(id))
        {
            return Some(e);
        }
        let (season, episode) = (season?, episode?);
        self.episodes
            .iter()
            .find(|e| e.season == Some(season) && e.episode == Some(episode))
    }

    /// Durchschnitt der bewerteten Folgen einer Staffel und deren Anzahl.
    pub fn season_average(&self, season: i32) -> Option<(f64, usize)> {
        let values: Vec<f64> = self
            .episodes
            .iter()
            .filter(|e| e.season == Some(season))
            .filter_map(|e| e.rating.map(|r| r.value))
            .collect();
        if values.is_empty() {
            return None;
        }
        let avg = values.iter().sum::<f64>() / values.len() as f64;
        Some((avg, values.len()))
    }
}

/// Prüft eine IMDb-Kennung (`tt` und Ziffern).
pub fn valid_id(id: &str) -> bool {
    id.len() > 2
        && id[..2].eq_ignore_ascii_case("tt")
        && id[2..].bytes().all(|b| b.is_ascii_digit())
}

const ENDPOINTS: [&str; 2] = [
    "https://caching.graphql.imdb.com/",
    "https://api.graphql.imdb.com/",
];

/// Höchstens so viele Seiten zu je 250 Folgen (reicht für Seifenopern).
const MAX_PAGES: usize = 20;

#[derive(Clone, Debug)]
pub struct Client {
    http: reqwest::Client,
    endpoints: Vec<String>,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize)]
struct GqlResponse<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GqlError>,
}

#[derive(Deserialize)]
struct GqlError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawSummary {
    aggregate_rating: Option<f64>,
    vote_count: Option<i64>,
}

impl RawSummary {
    fn rating(&self) -> Option<Rating> {
        let value = self.aggregate_rating.filter(|v| *v > 0.0)?;
        Some(Rating {
            value,
            votes: self.vote_count.unwrap_or(0),
        })
    }
}

#[derive(Deserialize)]
struct TitleData<T> {
    title: Option<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTitle {
    #[serde(default)]
    ratings_summary: Option<RawSummary>,
}

#[derive(Deserialize)]
struct RawSeries {
    episodes: Option<RawEpisodesRoot>,
}

#[derive(Deserialize)]
struct RawEpisodesRoot {
    episodes: Option<RawConnection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConnection {
    #[serde(default)]
    edges: Vec<RawEdge>,
    page_info: Option<RawPageInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPageInfo {
    #[serde(default)]
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
struct RawEdge {
    node: RawEpisode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEpisode {
    id: String,
    #[serde(default)]
    ratings_summary: Option<RawSummary>,
    #[serde(default)]
    series: Option<RawEpisodeSeries>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEpisodeSeries {
    displayable_episode_number: Option<RawDisplayable>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDisplayable {
    displayable_season: Option<RawText>,
    episode_number: Option<RawText>,
}

#[derive(Deserialize)]
struct RawText {
    #[serde(default)]
    text: Option<String>,
}

fn number(t: Option<RawText>) -> Option<i32> {
    t?.text?.trim().parse().ok()
}

impl RawEpisode {
    fn into_rating(self) -> EpisodeRating {
        let (season, episode) = match self.series.and_then(|s| s.displayable_episode_number) {
            Some(d) => (number(d.displayable_season), number(d.episode_number)),
            None => (None, None),
        };
        EpisodeRating {
            imdb_id: self.id,
            season,
            episode,
            rating: self.ratings_summary.and_then(|r| r.rating()),
        }
    }
}

impl Client {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("JellyRust/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        Self {
            http,
            endpoints: ENDPOINTS.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Für Tests: eigene Adresse statt IMDb.
    pub fn with_endpoint(endpoint: &str) -> Self {
        Self {
            endpoints: vec![endpoint.to_string()],
            ..Self::new()
        }
    }

    async fn query<T: for<'de> Deserialize<'de>>(&self, query: &str) -> Result<T> {
        let body = serde_json::json!({ "query": query });
        let mut last = Error::Api("keine Adresse".into());
        for endpoint in &self.endpoints {
            let resp = self
                .http
                .post(endpoint)
                .header(header::ACCEPT, "application/json")
                .json(&body)
                .send()
                .await;
            let resp = match resp {
                Ok(r) => r,
                Err(e) => {
                    last = e.into();
                    continue;
                }
            };
            if !resp.status().is_success() {
                last = Error::Status(resp.status().as_u16());
                continue;
            }
            let parsed: GqlResponse<T> = resp.json().await?;
            return match parsed.data {
                Some(d) => Ok(d),
                None => Err(Error::Api(
                    parsed
                        .errors
                        .into_iter()
                        .map(|e| e.message)
                        .collect::<Vec<_>>()
                        .join("; "),
                )),
            };
        }
        Err(last)
    }

    fn check_id(id: &str) -> Result<String> {
        if valid_id(id) {
            Ok(id.to_ascii_lowercase())
        } else {
            Err(Error::InvalidId(id.to_string()))
        }
    }

    /// Wertung eines Films, einer Serie oder einer einzelnen Folge.
    pub async fn title_rating(&self, imdb_id: &str) -> Result<Option<Rating>> {
        let id = Self::check_id(imdb_id)?;
        let q = format!(
            r#"query {{ title(id: "{id}") {{ ratingsSummary {{ aggregateRating voteCount }} }} }}"#
        );
        let data: TitleData<RawTitle> = self.query(&q).await?;
        Ok(data
            .title
            .and_then(|t| t.ratings_summary)
            .and_then(|r| r.rating()))
    }

    /// Alle Folgen einer Serie mit Staffel, Nummer und Wertung.
    pub async fn series_ratings(&self, series_imdb_id: &str) -> Result<SeriesRatings> {
        let id = Self::check_id(series_imdb_id)?;
        let mut out = SeriesRatings::default();
        let mut after: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let after_arg = match &after {
                // Als JSON-String eingesetzt, damit Anführungszeichen sicher sind.
                Some(c) => format!(", after: {}", serde_json::Value::String(c.clone())),
                None => String::new(),
            };
            let q = format!(
                r#"query {{ title(id: "{id}") {{ episodes {{ episodes(first: 250{after_arg}) {{ pageInfo {{ hasNextPage endCursor }} edges {{ node {{ id ratingsSummary {{ aggregateRating voteCount }} series {{ displayableEpisodeNumber {{ displayableSeason {{ text }} episodeNumber {{ text }} }} }} }} }} }} }} }} }}"#
            );
            let data: TitleData<RawSeries> = self.query(&q).await?;
            let Some(conn) = data.title.and_then(|t| t.episodes).and_then(|e| e.episodes) else {
                break;
            };
            out.episodes
                .extend(conn.edges.into_iter().map(|e| e.node.into_rating()));
            match conn.page_info {
                Some(RawPageInfo {
                    has_next_page: true,
                    end_cursor: Some(c),
                }) if Some(&c) != after.as_ref() => after = Some(c),
                _ => break,
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_string_contains, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn ep(id: &str, s: &str, e: &str, r: Option<f64>) -> serde_json::Value {
        serde_json::json!({"node": {
            "id": id,
            "ratingsSummary": {"aggregateRating": r, "voteCount": 100},
            "series": {"displayableEpisodeNumber": {
                "displayableSeason": {"text": s},
                "episodeNumber": {"text": e}
            }}
        }})
    }

    #[test]
    fn ids() {
        assert!(valid_id("tt0903747"));
        assert!(valid_id("TT123"));
        assert!(!valid_id("tt"));
        assert!(!valid_id("tt12\"3"));
        assert!(!valid_id("nm123"));
    }

    #[tokio::test]
    async fn series_with_pages_and_averages() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_string_contains("after"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {"title": {"episodes": {"episodes": {
                    "pageInfo": {"hasNextPage": false, "endCursor": "c2"},
                    "edges": [ep("tt13", "2", "1", Some(9.5)), ep("tt14", "Unknown", "Unknown", None)]
                }}}}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_string_contains("tt0903747"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {"title": {"episodes": {"episodes": {
                    "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
                    "edges": [
                        ep("tt11", "1", "1", Some(8.0)),
                        ep("tt12", "1", "2", Some(9.0)),
                        ep("tt15", "1", "3", None)
                    ]
                }}}}
            })))
            .mount(&server)
            .await;
        let c = Client::with_endpoint(&server.uri());
        let r = c.series_ratings("tt0903747").await.unwrap();
        assert_eq!(r.episodes.len(), 5);
        assert_eq!(r.season_average(1), Some((8.5, 2)));
        assert_eq!(r.season_average(2), Some((9.5, 1)));
        assert_eq!(r.season_average(3), None);
        let value = |e: Option<&EpisodeRating>| e.and_then(|e| e.rating).map(|r| r.value);
        assert_eq!(value(r.episode(None, Some(1), Some(2))), Some(9.0));
        // Kennung schlägt Nummer (z. B. andere Reihenfolge in Jellyfin).
        assert_eq!(value(r.episode(Some("TT13"), Some(1), Some(1))), Some(9.5));
        assert_eq!(r.episode(None, Some(1), Some(3)).unwrap().imdb_id, "tt15");
        assert_eq!(value(r.episode(None, Some(1), Some(3))), None);
        assert!(r.episode(None, Some(9), Some(9)).is_none());
        assert_eq!(r.episodes[4].season, None);
    }

    #[tokio::test]
    async fn title_and_errors() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_string_contains("tt1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {"title": {"ratingsSummary": {"aggregateRating": 7.3, "voteCount": 4200}}}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_string_contains("tt2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": null, "errors": [{"message": "kaputt"}]
            })))
            .mount(&server)
            .await;
        let c = Client::with_endpoint(&server.uri());
        assert_eq!(
            c.title_rating("tt1").await.unwrap(),
            Some(Rating {
                value: 7.3,
                votes: 4200
            })
        );
        assert!(matches!(c.title_rating("tt2").await, Err(Error::Api(m)) if m == "kaputt"));
        assert!(matches!(
            c.title_rating("x").await,
            Err(Error::InvalidId(_))
        ));
    }
}
