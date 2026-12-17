//! `seerr`: schlanker Client für [Seerr](https://github.com/seerr-team/seerr)
//! (Nachfolger von Jellyseerr/Overseerr).
//!
//! Genutzt werden nur die Teile, die ein Player braucht: anmelden (mit dem
//! Jellyfin-Benutzer, per Quick Connect oder Passwort), Filme und Serien
//! suchen und fehlende Titel anfragen. Die Anmeldung ergibt ein
//! Sitzungs-Cookie (`connect.sid`), das der Aufrufer speichert.

use std::time::Duration;

use reqwest::{Method, RequestBuilder, Response, StatusCode, header};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Ungültige Seerr-Adresse: {0}")]
    Url(String),
    #[error("Seerr nicht erreichbar: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Bei Seerr nicht angemeldet")]
    Unauthorized,
    #[error("Seerr verweigert den Zugriff (fehlende Berechtigung)")]
    Forbidden,
    #[error("Seerr antwortet mit Fehler {status}: {message}")]
    Status { status: u16, message: String },
    #[error("Seerr hat kein Sitzungs-Cookie geliefert")]
    NoSession,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Verfügbarkeit eines Titels laut Seerr (`mediaInfo.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Availability {
    /// Noch nie angefragt.
    #[default]
    Unknown,
    /// Angefragt, wartet auf Freigabe.
    Pending,
    /// Freigegeben, wird geladen.
    Processing,
    /// Teilweise vorhanden (einige Staffeln).
    PartiallyAvailable,
    Available,
    Deleted,
}

impl Availability {
    fn from_code(code: i64) -> Self {
        match code {
            2 => Self::Pending,
            3 => Self::Processing,
            4 => Self::PartiallyAvailable,
            5 => Self::Available,
            6 => Self::Deleted,
            _ => Self::Unknown,
        }
    }

    /// Kann man den Titel (noch) anfragen?
    pub fn requestable(self) -> bool {
        matches!(
            self,
            Self::Unknown | Self::PartiallyAvailable | Self::Deleted
        )
    }

    /// Kurzer Hinweis für die Oberfläche.
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown | Self::Deleted => "",
            Self::Pending => "Angefragt",
            Self::Processing => "Wird geladen",
            Self::PartiallyAvailable => "Teilweise vorhanden",
            Self::Available => "Vorhanden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaType {
    Movie,
    Tv,
}

impl MediaType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Tv => "tv",
        }
    }
}

/// Ein Film oder eine Serie aus der Seerr-Suche (TMDB-Daten).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub title: String,
    pub year: Option<i32>,
    pub overview: String,
    pub poster_path: Option<String>,
    pub availability: Availability,
}

impl SearchResult {
    /// Poster-URL bei TMDB (Breite `w342`).
    pub fn poster_url(&self) -> Option<String> {
        self.poster_path
            .as_ref()
            .map(|p| format!("https://image.tmdb.org/t/p/w342{p}"))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawResult {
    id: i64,
    media_type: String,
    title: Option<String>,
    name: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    poster_path: Option<String>,
    media_info: Option<RawMediaInfo>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawMediaInfo {
    #[serde(default)]
    status: i64,
}

#[derive(Debug, Deserialize)]
struct RawSearch {
    #[serde(default)]
    results: Vec<RawResult>,
}

#[derive(Debug, Deserialize)]
struct RawPersonHit {
    id: i64,
    #[serde(rename = "mediaType")]
    media_type: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawPersonSearch {
    #[serde(default)]
    results: Vec<RawPersonHit>,
}

#[derive(Debug, Deserialize)]
struct RawCredits {
    #[serde(default)]
    cast: Vec<RawResult>,
    #[serde(default)]
    crew: Vec<RawResult>,
}

/// Eine Person bei TMDB (aus der Seerr-Suche).
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub tmdb_id: i64,
    pub name: String,
}

impl RawResult {
    fn into_result(self) -> Option<SearchResult> {
        let media_type = match self.media_type.as_str() {
            "movie" => MediaType::Movie,
            "tv" => MediaType::Tv,
            _ => return None, // Personen
        };
        let date = self
            .release_date
            .or(self.first_air_date)
            .unwrap_or_default();
        Some(SearchResult {
            tmdb_id: self.id,
            media_type,
            title: self.title.or(self.name).unwrap_or_default(),
            year: date.get(..4).and_then(|y| y.parse().ok()),
            overview: self.overview.unwrap_or_default(),
            poster_path: self.poster_path.filter(|p| !p.is_empty()),
            availability: self
                .media_info
                .map(|m| Availability::from_code(m.status))
                .unwrap_or_default(),
        })
    }
}

/// Besetzung und Team zusammenführen: doppelte Titel weg, neueste zuerst.
fn merge_credits(raw: RawCredits) -> Vec<SearchResult> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<SearchResult> = raw
        .cast
        .into_iter()
        .chain(raw.crew)
        .filter_map(RawResult::into_result)
        .filter(|r| seen.insert((r.media_type, r.tmdb_id)))
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.year.unwrap_or(0)));
    out
}

/// Angemeldeter Seerr-Benutzer.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub jellyfin_username: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
}

impl User {
    pub fn name(&self) -> String {
        self.display_name
            .clone()
            .or_else(|| self.jellyfin_username.clone())
            .or_else(|| self.username.clone())
            .unwrap_or_else(|| format!("Benutzer {}", self.id))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuickConnect {
    pub code: String,
    pub secret: String,
}

/// Bewertungen aus Seerr (Rotten Tomatoes, IMDb).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ratings {
    /// Tomatometer in Prozent.
    pub rt_critics: Option<i32>,
    /// Publikumswertung in Prozent.
    pub rt_audience: Option<i32>,
    pub rt_url: Option<String>,
    /// IMDb-Bewertung (0–10).
    pub imdb: Option<f64>,
    pub imdb_url: Option<String>,
}

#[derive(Clone)]
pub struct Client {
    base: Url,
    http: reqwest::Client,
    session: Option<String>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base.as_str())
            .finish()
    }
}

impl Client {
    /// `address` ist die Adresse der Seerr-Weboberfläche, z. B.
    /// `https://seerr.example.org` (ohne `/api/v1`).
    pub fn new(address: &str) -> Result<Self> {
        let mut text = address.trim().trim_end_matches('/').to_string();
        if !text.contains("://") {
            text = format!("http://{text}");
        }
        let mut base = Url::parse(&format!("{text}/")).map_err(|e| Error::Url(e.to_string()))?;
        if base.cannot_be_a_base() || !matches!(base.scheme(), "http" | "https") {
            return Err(Error::Url(address.to_string()));
        }
        base.set_query(None);
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("JellyRust/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            base,
            http,
            session: None,
        })
    }

    /// Mit gespeicherter Sitzung (Wert des `connect.sid`-Cookies).
    pub fn with_session(mut self, session: impl Into<String>) -> Self {
        self.session = Some(session.into());
        self
    }

    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// Adresse ohne abschließenden Schrägstrich (zum Speichern).
    pub fn address(&self) -> String {
        self.base.as_str().trim_end_matches('/').to_string()
    }

    fn url(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        {
            let mut segs = url.path_segments_mut().expect("Basis-URL");
            segs.pop_if_empty();
            segs.extend(["api", "v1"]);
            segs.extend(path.split('/'));
        }
        url
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let mut req = self
            .http
            .request(method, self.url(path))
            .header(header::ACCEPT, "application/json");
        if let Some(sid) = &self.session {
            req = req.header(header::COOKIE, format!("connect.sid={sid}"));
        }
        req
    }

    async fn check(resp: Response) -> Result<Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        Err(match status {
            StatusCode::UNAUTHORIZED => Error::Unauthorized,
            StatusCode::FORBIDDEN => Error::Forbidden,
            _ => {
                let mut message = resp.text().await.unwrap_or_default();
                message.truncate(300);
                Error::Status {
                    status: status.as_u16(),
                    message,
                }
            }
        })
    }

    /// Liest das Sitzungs-Cookie aus einer Anmelde-Antwort.
    fn take_session(resp: &Response) -> Option<String> {
        resp.headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| {
                let first = c.split(';').next()?.trim();
                first.strip_prefix("connect.sid=").map(str::to_owned)
            })
    }

    async fn finish_login(mut self, resp: Response) -> Result<(Client, User)> {
        let resp = Self::check(resp).await?;
        let sid = Self::take_session(&resp).ok_or(Error::NoSession)?;
        let user = resp.json::<User>().await?;
        self.session = Some(sid);
        Ok((self, user))
    }

    /// Anmeldung mit Jellyfin-Benutzername und -Passwort.
    pub async fn login_jellyfin(self, username: &str, password: &str) -> Result<(Client, User)> {
        #[derive(Serialize)]
        struct Body<'a> {
            username: &'a str,
            password: &'a str,
        }
        let resp = self
            .request(Method::POST, "auth/jellyfin")
            .json(&Body { username, password })
            .send()
            .await?;
        self.finish_login(resp).await
    }

    /// Startet eine Quick-Connect-Anmeldung; den Code bestätigt danach der
    /// Jellyfin-Benutzer (die App macht das selbst mit ihrer Sitzung).
    pub async fn quick_connect_initiate(&self) -> Result<QuickConnect> {
        let resp = self
            .request(Method::POST, "auth/jellyfin/quickconnect/initiate")
            .send()
            .await?;
        Ok(Self::check(resp).await?.json().await?)
    }

    /// `true`, sobald der Code bestätigt ist.
    pub async fn quick_connect_check(&self, secret: &str) -> Result<bool> {
        #[derive(Deserialize)]
        struct Check {
            #[serde(default)]
            authenticated: bool,
        }
        let resp = self
            .request(Method::GET, "auth/jellyfin/quickconnect/check")
            .query(&[("secret", secret)])
            .send()
            .await?;
        Ok(Self::check(resp)
            .await?
            .json::<Check>()
            .await?
            .authenticated)
    }

    /// Schließt die Quick-Connect-Anmeldung ab.
    pub async fn quick_connect_authenticate(self, secret: &str) -> Result<(Client, User)> {
        let resp = self
            .request(Method::POST, "auth/jellyfin/quickconnect/authenticate")
            .json(&serde_json::json!({ "secret": secret }))
            .send()
            .await?;
        self.finish_login(resp).await
    }

    /// Prüft die Sitzung und liefert den Benutzer.
    pub async fn me(&self) -> Result<User> {
        let resp = self.request(Method::GET, "auth/me").send().await?;
        Ok(Self::check(resp).await?.json().await?)
    }

    /// Meldet die Sitzung bei Seerr ab.
    pub async fn logout(&self) -> Result<()> {
        let resp = self.request(Method::POST, "auth/logout").send().await?;
        Self::check(resp).await?;
        Ok(())
    }

    /// Sucht Filme und Serien (Personen werden ausgelassen).
    pub async fn search(&self, query: &str, language: &str) -> Result<Vec<SearchResult>> {
        // Seerr erwartet die Suche URL-kodiert; reqwest kodiert Leerzeichen als
        // `+`, das Seerr nicht immer versteht. Deshalb selbst mit %20.
        let mut url = self.url("search");
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        url.set_query(Some(&format!("query={encoded}&page=1&language={language}")));
        let mut req = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/json");
        if let Some(sid) = &self.session {
            req = req.header(header::COOKIE, format!("connect.sid={sid}"));
        }
        let raw: RawSearch = Self::check(req.send().await?).await?.json().await?;
        Ok(raw
            .results
            .into_iter()
            .filter_map(RawResult::into_result)
            .collect())
    }

    /// Sucht Personen mit diesem Namen (TMDB über Seerr).
    pub async fn search_people(&self, name: &str, language: &str) -> Result<Vec<Person>> {
        let mut url = self.url("search");
        let encoded: String = url::form_urlencoded::byte_serialize(name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        url.set_query(Some(&format!("query={encoded}&page=1&language={language}")));
        let mut req = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/json");
        if let Some(sid) = &self.session {
            req = req.header(header::COOKIE, format!("connect.sid={sid}"));
        }
        let raw: RawPersonSearch = Self::check(req.send().await?).await?.json().await?;
        Ok(raw
            .results
            .into_iter()
            .filter(|r| r.media_type == "person")
            .map(|r| Person {
                tmdb_id: r.id,
                name: r.name.unwrap_or_default(),
            })
            .collect())
    }

    /// Alle Filme und Serien einer Person (Besetzung und Team), jeder Titel
    /// einmal, neueste zuerst.
    pub async fn person_credits(&self, tmdb_id: i64, language: &str) -> Result<Vec<SearchResult>> {
        let resp = self
            .request(Method::GET, &format!("person/{tmdb_id}/combined_credits"))
            .query(&[("language", language)])
            .send()
            .await?;
        let raw: RawCredits = Self::check(resp).await?.json().await?;
        Ok(merge_credits(raw))
    }

    /// Bewertungen von Rotten Tomatoes und (bei Filmen) IMDb.
    pub async fn ratings(&self, media_type: MediaType, tmdb_id: i64) -> Result<Ratings> {
        #[derive(Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Rt {
            url: Option<String>,
            critics_score: Option<f64>,
            audience_score: Option<f64>,
        }
        #[derive(Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Imdb {
            url: Option<String>,
            critics_score: Option<f64>,
        }
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Combined {
            rt: Option<Rt>,
            imdb: Option<Imdb>,
        }
        let combined = match media_type {
            MediaType::Movie => {
                let resp = self
                    .request(Method::GET, &format!("movie/{tmdb_id}/ratingscombined"))
                    .send()
                    .await?;
                Self::check(resp).await?.json::<Combined>().await?
            }
            MediaType::Tv => {
                let resp = self
                    .request(Method::GET, &format!("tv/{tmdb_id}/ratings"))
                    .send()
                    .await?;
                Combined {
                    rt: Some(Self::check(resp).await?.json::<Rt>().await?),
                    imdb: None,
                }
            }
        };
        let rt = combined.rt.unwrap_or_default();
        let imdb = combined.imdb.unwrap_or_default();
        let percent = |v: Option<f64>| v.filter(|v| *v > 0.0).map(|v| v.round() as i32);
        Ok(Ratings {
            rt_critics: percent(rt.critics_score),
            rt_audience: percent(rt.audience_score),
            rt_url: rt.url.filter(|u| !u.is_empty()),
            imdb: imdb.critics_score.filter(|v| *v > 0.0),
            imdb_url: imdb.url.filter(|u| !u.is_empty()),
        })
    }

    /// Fragt einen Film bzw. alle (fehlenden) Staffeln einer Serie an.
    pub async fn request_media(&self, media_type: MediaType, tmdb_id: i64) -> Result<()> {
        let body = match media_type {
            MediaType::Movie => serde_json::json!({ "mediaType": "movie", "mediaId": tmdb_id }),
            MediaType::Tv => {
                serde_json::json!({ "mediaType": "tv", "mediaId": tmdb_id, "seasons": "all" })
            }
        };
        let resp = self
            .request(Method::POST, "request")
            .json(&body)
            .send()
            .await?;
        Self::check(resp).await?;
        Ok(())
    }

    /// Lädt ein Poster von TMDB (ohne Seerr-Sitzung).
    pub async fn fetch_poster(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self.http.get(url).send().await?;
        Ok(Self::check(resp).await?.bytes().await?.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_json, header as h, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn addresses() {
        let c = Client::new("seerr.local:5055/").unwrap();
        assert_eq!(c.address(), "http://seerr.local:5055");
        assert_eq!(
            c.url("search").as_str(),
            "http://seerr.local:5055/api/v1/search"
        );
        let c = Client::new("https://example.org/seerr").unwrap();
        assert_eq!(
            c.url("auth/me").as_str(),
            "https://example.org/seerr/api/v1/auth/me"
        );
        assert!(Client::new("ftp://x").is_err());
    }

    #[tokio::test]
    async fn person_search_and_credits() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/search"))
            .and(query_param("query", "Lena Vogt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "results": [
                    {"id": 1, "mediaType": "movie", "title": "Lena Vogt"},
                    {"id": 77, "mediaType": "person", "name": "Lena Vogt"}
                ]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/person/77/combined_credits"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "cast": [
                    {"id": 10, "mediaType": "movie", "title": "Alt", "releaseDate": "2001-01-01"},
                    {"id": 11, "mediaType": "tv", "name": "Neu", "firstAirDate": "2024-02-02",
                     "mediaInfo": {"status": 5}}
                ],
                "crew": [
                    {"id": 10, "mediaType": "movie", "title": "Alt", "releaseDate": "2001-01-01"},
                    {"id": 12, "mediaType": "movie", "title": "Mitte", "releaseDate": "2015-05-05"}
                ]
            })))
            .mount(&server)
            .await;
        let c = Client::new(&server.uri()).unwrap().with_session("s");
        let people = c.search_people("Lena Vogt", "de").await.unwrap();
        assert_eq!(
            people,
            vec![Person {
                tmdb_id: 77,
                name: "Lena Vogt".into()
            }]
        );
        let credits = c.person_credits(77, "de").await.unwrap();
        let titles: Vec<_> = credits.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Neu", "Mitte", "Alt"]);
        assert_eq!(credits[0].availability, Availability::Available);
    }

    #[tokio::test]
    async fn login_search_request() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/auth/jellyfin"))
            .and(body_json(
                serde_json::json!({"username": "patrick", "password": "pw"}),
            ))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("set-cookie", "connect.sid=s%3Aabc.def; Path=/; HttpOnly")
                    .set_body_json(serde_json::json!({"id": 3, "displayName": "Patrick"})),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/search"))
            .and(query_param("query", "der pate"))
            .and(h("cookie", "connect.sid=s%3Aabc.def"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "page": 1, "totalPages": 1, "totalResults": 3,
                "results": [
                    {"id": 238, "mediaType": "movie", "title": "Der Pate", "releaseDate": "1972-03-14",
                     "overview": "Mafia", "posterPath": "/p.jpg",
                     "mediaInfo": {"status": 2}},
                    {"id": 1, "mediaType": "person", "name": "Jemand"},
                    {"id": 1399, "mediaType": "tv", "name": "Pate Serie", "firstAirDate": "2011-04-17",
                     "posterPath": null}
                ]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/request"))
            .and(body_json(
                serde_json::json!({"mediaType": "tv", "mediaId": 1399, "seasons": "all"}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({"id": 9})))
            .mount(&server)
            .await;

        let (c, user) = Client::new(&server.uri())
            .unwrap()
            .login_jellyfin("patrick", "pw")
            .await
            .unwrap();
        assert_eq!(user.name(), "Patrick");
        assert_eq!(c.session(), Some("s%3Aabc.def"));

        let results = c.search("der pate", "de").await.unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].title, "Der Pate");
        assert_eq!(results[0].year, Some(1972));
        assert_eq!(results[0].availability, Availability::Pending);
        assert!(!results[0].availability.requestable());
        assert_eq!(
            results[0].poster_url().as_deref(),
            Some("https://image.tmdb.org/t/p/w342/p.jpg")
        );
        assert_eq!(results[1].media_type, MediaType::Tv);
        assert!(results[1].availability.requestable());

        c.request_media(MediaType::Tv, 1399).await.unwrap();
    }

    #[tokio::test]
    async fn quick_connect_flow() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/auth/jellyfin/quickconnect/initiate"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"code": "123456", "secret": "sec"})),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/auth/jellyfin/quickconnect/check"))
            .and(query_param("secret", "sec"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"authenticated": true})),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/auth/jellyfin/quickconnect/authenticate"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("set-cookie", "connect.sid=xyz; Path=/")
                    .set_body_json(serde_json::json!({"id": 1, "jellyfinUsername": "patrick"})),
            )
            .mount(&server)
            .await;
        let c = Client::new(&server.uri()).unwrap();
        let qc = c.quick_connect_initiate().await.unwrap();
        assert_eq!(qc.code, "123456");
        assert!(c.quick_connect_check(&qc.secret).await.unwrap());
        let (c, user) = c.quick_connect_authenticate(&qc.secret).await.unwrap();
        assert_eq!(c.session(), Some("xyz"));
        assert_eq!(user.name(), "patrick");
    }
}
