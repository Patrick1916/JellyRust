use std::sync::Arc;
use std::time::Duration;

use reqwest::{Method, RequestBuilder, Response, StatusCode, header};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::auth::{ClientInfo, authorization_header};
use crate::error::{Error, Result};
use crate::models::*;
use crate::query::ItemsQuery;

/// Angemeldete Sitzung: Zugriffstoken und Benutzer-ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub access_token: String,
    pub user_id: String,
}

/// Client für genau einen Jellyfin-Server.
///
/// Der Client ist billig zu klonen (der HTTP-Verbindungspool wird geteilt).
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base: Url,
    pub(crate) info: Arc<ClientInfo>,
    pub(crate) session: Option<Session>,
}

/// Bringt eine eingegebene Serveradresse in eine einheitliche Form.
///
/// `jellyfin.local:8096` wird zu `http://jellyfin.local:8096/`, ein
/// abschließender Schrägstrich wird ergänzt, damit Unterpfade wie
/// `https://example.org/jellyfin` erhalten bleiben.
pub fn normalize_server_url(input: &str) -> Result<Url> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidUrl("leer".into()));
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("http://{trimmed}")
    };
    let mut url =
        Url::parse(&with_scheme).map_err(|e| Error::InvalidUrl(format!("{input}: {e}")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(Error::InvalidUrl(input.to_owned()));
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    Ok(url)
}

impl Client {
    /// Erstellt einen Client für den Server unter `server` (noch ohne Anmeldung).
    pub fn new(server: &str, info: ClientInfo) -> Result<Self> {
        let base = normalize_server_url(server)?;
        let http = reqwest::Client::builder()
            .user_agent(format!("{}/{}", info.client, info.version))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            http,
            base,
            info: Arc::new(info),
            session: None,
        })
    }

    /// Gibt eine Kopie des Clients mit gesetzter Sitzung zurück.
    pub fn with_session(mut self, session: Session) -> Self {
        self.session = Some(session);
        self
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn base_url(&self) -> &Url {
        &self.base
    }

    pub fn client_info(&self) -> &ClientInfo {
        &self.info
    }

    /// Wert des Authorization-Headers für die aktuelle Sitzung. Wird z. B. an
    /// mpv weitergegeben, damit der Videostream ohne Token in der URL lädt.
    pub fn authorization_header(&self) -> String {
        authorization_header(
            &self.info,
            self.session.as_ref().map(|s| s.access_token.as_str()),
        )
    }

    fn user_id(&self) -> Result<&str> {
        self.session
            .as_ref()
            .map(|s| s.user_id.as_str())
            .ok_or(Error::NotLoggedIn)
    }

    /// Baut eine absolute URL aus Pfadsegmenten relativ zur Serveradresse.
    pub fn endpoint(&self, segments: &[&str]) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("http(s)-URLs haben immer Pfadsegmente")
            .pop_if_empty()
            .extend(segments);
        url
    }

    /// Macht aus einer relativen Server-URL (z. B. `TranscodingUrl`) eine absolute.
    pub fn resolve(&self, relative: &str) -> Result<Url> {
        let rel = relative.trim_start_matches('/');
        self.base
            .join(rel)
            .map_err(|e| Error::InvalidUrl(e.to_string()))
    }

    pub(crate) fn request(&self, method: Method, url: Url) -> RequestBuilder {
        self.http
            .request(method, url)
            .header(header::AUTHORIZATION, self.authorization_header())
            .header(header::ACCEPT, "application/json")
    }

    pub(crate) async fn check(resp: Response) -> Result<Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        Err(match status {
            StatusCode::UNAUTHORIZED => Error::Unauthorized,
            StatusCode::FORBIDDEN => Error::Forbidden,
            StatusCode::NOT_FOUND => Error::NotFound,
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

    pub(crate) async fn json<T: DeserializeOwned>(req: RequestBuilder) -> Result<T> {
        let resp = Self::check(req.send().await?).await?;
        let bytes = resp.bytes().await?;
        serde_json::from_slice(&bytes).map_err(|e| Error::Decode(e.to_string()))
    }

    pub(crate) async fn send_json<B: Serialize>(&self, url: Url, body: &B) -> Result<()> {
        Self::check(self.request(Method::POST, url).json(body).send().await?).await?;
        Ok(())
    }

    /// `GET /System/Info/Public`: Name und Version des Servers, ohne Anmeldung.
    pub async fn public_info(&self) -> Result<PublicSystemInfo> {
        Self::json(self.request(Method::GET, self.endpoint(&["System", "Info", "Public"]))).await
    }

    /// `POST /Users/AuthenticateByName`. Gibt bei Erfolg einen angemeldeten
    /// Client und das Ergebnis zurück.
    pub async fn authenticate_by_name(
        &self,
        username: &str,
        password: &str,
    ) -> Result<(Client, AuthenticationResult)> {
        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct Body<'a> {
            username: &'a str,
            pw: &'a str,
        }
        let req = self
            .request(
                Method::POST,
                self.endpoint(&["Users", "AuthenticateByName"]),
            )
            .json(&Body {
                username,
                pw: password,
            });
        let result: AuthenticationResult = Self::json(req).await?;
        let client = self.clone().with_session(Session {
            access_token: result.access_token.clone(),
            user_id: result.user.id.clone(),
        });
        Ok((client, result))
    }

    /// `GET /Users/Me`: prüft, ob das gespeicherte Token noch gilt.
    pub async fn current_user(&self) -> Result<UserDto> {
        self.user_id()?;
        Self::json(self.request(Method::GET, self.endpoint(&["Users", "Me"]))).await
    }

    /// `POST /Sessions/Logout`: macht das Token auf dem Server ungültig.
    pub async fn logout(&self) -> Result<()> {
        self.user_id()?;
        Self::check(
            self.request(Method::POST, self.endpoint(&["Sessions", "Logout"]))
                .send()
                .await?,
        )
        .await?;
        Ok(())
    }

    /// `GET /UserViews`: die Bibliotheken des Benutzers.
    pub async fn user_views(&self) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["UserViews"]))
            .query(&[("userId", user_id)]);
        Self::json(req).await
    }

    /// `GET /Items` mit Filtern und Paging.
    pub async fn items(&self, query: &ItemsQuery) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Items"]))
            .query(&query.to_pairs(user_id));
        Self::json(req).await
    }

    /// `GET /Items/{id}`: ein einzelner Eintrag mit Details.
    pub async fn item(&self, item_id: &str) -> Result<BaseItemDto> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Items", item_id]))
            .query(&[("userId", user_id)]);
        Self::json(req).await
    }

    /// `GET /Items/{id}/LocalTrailers`: Trailer-Dateien auf dem Server.
    pub async fn local_trailers(&self, item_id: &str) -> Result<Vec<BaseItemDto>> {
        let user_id = self.user_id()?;
        let req = self
            .request(
                Method::GET,
                self.endpoint(&["Items", item_id, "LocalTrailers"]),
            )
            .query(&[("userId", user_id)]);
        Self::json(req).await
    }

    /// Einfacher Direkt-Stream eines Videos (ohne PlaybackInfo), z. B. für Trailer.
    pub fn static_stream_url(&self, item_id: &str) -> Url {
        let mut url = self.endpoint(&["Videos", item_id, "stream"]);
        url.query_pairs_mut().append_pair("static", "true");
        url
    }

    /// `GET /Shows/{id}/Episodes`: alle Folgen einer Serie in Reihenfolge.
    pub async fn episodes(&self, series_id: &str) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(
                Method::GET,
                self.endpoint(&["Shows", series_id, "Episodes"]),
            )
            .query(&[
                ("userId", user_id),
                ("fields", "Overview,PrimaryImageAspectRatio"),
                ("enableImageTypes", "Primary,Thumb"),
                ("imageTypeLimit", "1"),
            ]);
        Self::json(req).await
    }

    fn home_query(user_id: &str, limit: u32) -> Vec<(&'static str, String)> {
        vec![
            ("userId", user_id.to_owned()),
            ("limit", limit.to_string()),
            ("fields", "PrimaryImageAspectRatio,Overview".into()),
            ("enableImageTypes", "Primary,Backdrop,Thumb".into()),
            ("imageTypeLimit", "1".into()),
            ("enableUserData", "true".into()),
        ]
    }

    /// `GET /UserItems/Resume`: angefangene Filme und Folgen.
    pub async fn resume_items(&self, limit: u32) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let mut q = Self::home_query(user_id, limit);
        q.push(("mediaTypes", "Video".into()));
        Self::json(
            self.request(Method::GET, self.endpoint(&["UserItems", "Resume"]))
                .query(&q),
        )
        .await
    }

    /// `GET /Shows/NextUp`: die jeweils nächste Folge laufender Serien.
    pub async fn next_up(&self, limit: u32) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let mut q = Self::home_query(user_id, limit);
        q.push(("enableResumable", "false".into()));
        Self::json(
            self.request(Method::GET, self.endpoint(&["Shows", "NextUp"]))
                .query(&q),
        )
        .await
    }

    /// `GET /Items/Latest`: zuletzt hinzugefügt, optional je Bibliothek.
    pub async fn latest(&self, parent_id: Option<&str>, limit: u32) -> Result<Vec<BaseItemDto>> {
        let user_id = self.user_id()?;
        let mut q = Self::home_query(user_id, limit);
        if let Some(p) = parent_id {
            q.push(("parentId", p.to_owned()));
        }
        Self::json(
            self.request(Method::GET, self.endpoint(&["Items", "Latest"]))
                .query(&q),
        )
        .await
    }

    /// `GET /Shows/{id}/Seasons`.
    pub async fn seasons(&self, series_id: &str) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Shows", series_id, "Seasons"]))
            .query(&[
                ("userId", user_id),
                ("fields", "ChildCount,RecursiveItemCount"),
                ("enableUserData", "true"),
                ("enableImageTypes", "Primary"),
                ("imageTypeLimit", "1"),
            ]);
        Self::json(req).await
    }

    /// `GET /Shows/{id}/Episodes?seasonId=`: Folgen einer Staffel.
    pub async fn season_episodes(&self, series_id: &str, season_id: &str) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(
                Method::GET,
                self.endpoint(&["Shows", series_id, "Episodes"]),
            )
            .query(&[
                ("userId", user_id),
                ("seasonId", season_id),
                ("fields", "Overview,PrimaryImageAspectRatio"),
                ("enableImageTypes", "Primary,Thumb"),
                ("imageTypeLimit", "1"),
            ]);
        Self::json(req).await
    }

    /// Suche über Filme, Serien und Folgen.
    pub async fn search(&self, term: &str, limit: u32) -> Result<ItemsResult> {
        let q = ItemsQuery {
            search_term: Some(term.to_owned()),
            recursive: true,
            include_item_types: vec![
                crate::models::BaseItemKind::Movie,
                crate::models::BaseItemKind::Series,
                crate::models::BaseItemKind::Episode,
            ],
            limit: Some(limit),
            fields: vec!["PrimaryImageAspectRatio".into()],
            ..Default::default()
        };
        self.items(&q).await
    }

    /// Personen (Schauspieler, Regie usw.) nach Namen suchen.
    pub async fn search_people(&self, term: &str, limit: u32) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Persons"]))
            .query(&[
                ("userId", user_id),
                ("searchTerm", term),
                ("limit", &limit.to_string()),
                ("enableImageTypes", "Primary"),
                ("imageTypeLimit", "1"),
            ]);
        Self::json(req).await
    }

    /// Filme und Serien, an denen eine Person mitgewirkt hat, neueste zuerst.
    pub async fn person_items(&self, person_id: &str) -> Result<ItemsResult> {
        let q = ItemsQuery {
            person_ids: vec![person_id.to_owned()],
            recursive: true,
            include_item_types: vec![
                crate::models::BaseItemKind::Movie,
                crate::models::BaseItemKind::Series,
            ],
            sort_by: vec![
                "PremiereDate".into(),
                "ProductionYear".into(),
                "SortName".into(),
            ],
            sort_order: crate::query::SortOrder::Descending,
            fields: vec!["PrimaryImageAspectRatio".into()],
            ..Default::default()
        };
        self.items(&q).await
    }

    /// Ähnliche Filme bzw. Serien (`GET /Items/{id}/Similar`).
    pub async fn similar(&self, item_id: &str, limit: u32) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Items", item_id, "Similar"]))
            .query(&[
                ("userId", user_id),
                ("limit", &limit.to_string()),
                ("fields", "PrimaryImageAspectRatio"),
            ]);
        Self::json(req).await
    }

    /// Werte für die Filter einer Bibliothek: Genres und Jahre
    /// (`GET /Items/Filters`). Ohne `parent_id` über alle Bibliotheken.
    pub async fn filter_values(
        &self,
        parent_id: Option<&str>,
        item_types: &[crate::models::BaseItemKind],
    ) -> Result<FilterValues> {
        let user_id = self.user_id()?;
        let mut q: Vec<(&str, String)> = vec![("userId", user_id.to_owned())];
        if let Some(p) = parent_id {
            q.push(("parentId", p.to_owned()));
        }
        if !item_types.is_empty() {
            let types: Vec<_> = item_types.iter().map(|k| k.as_str()).collect();
            q.push(("includeItemTypes", types.join(",")));
        }
        let req = self
            .request(Method::GET, self.endpoint(&["Items", "Filters"]))
            .query(&q);
        Self::json(req).await
    }

    /// Zufällige Filme und Serien mit Hintergrundbild aus allen Bibliotheken
    /// (für das große Titelbild der Startseite).
    pub async fn random_featured(&self, limit: u32) -> Result<ItemsResult> {
        let q = ItemsQuery {
            recursive: true,
            include_item_types: vec![
                crate::models::BaseItemKind::Movie,
                crate::models::BaseItemKind::Series,
            ],
            sort_by: vec!["Random".into()],
            image_types: vec!["Backdrop".into()],
            limit: Some(limit),
            fields: vec!["Overview".into(), "Genres".into()],
            ..Default::default()
        };
        self.items(&q).await
    }

    /// Studios einer Bibliothek (`GET /Studios`), nach Name sortiert.
    pub async fn studios(&self, parent_id: Option<&str>) -> Result<ItemsResult> {
        let user_id = self.user_id()?;
        let mut query = vec![
            ("userId", user_id.to_string()),
            ("recursive", "true".into()),
            ("enableImages", "false".into()),
        ];
        if let Some(p) = parent_id {
            query.push(("parentId", p.to_string()));
        }
        let req = self
            .request(Method::GET, self.endpoint(&["Studios"]))
            .query(&query);
        Self::json(req).await
    }

    /// Gesehene Filme und Folgen, zuletzt gesehene zuerst. Mit `limit: None`
    /// alle (für die Statistik).
    pub async fn played_items(&self, limit: Option<u32>) -> Result<ItemsResult> {
        let q = ItemsQuery {
            recursive: true,
            include_item_types: vec![
                crate::models::BaseItemKind::Movie,
                crate::models::BaseItemKind::Episode,
            ],
            filters: vec!["IsPlayed".into()],
            sort_by: vec!["DatePlayed".into(), "SortName".into()],
            sort_order: crate::query::SortOrder::Descending,
            limit,
            ..Default::default()
        };
        self.items(&q).await
    }

    /// Eigene Wiedergabelisten des Benutzers, nach Name sortiert.
    pub async fn playlists(&self) -> Result<ItemsResult> {
        let q = ItemsQuery {
            recursive: true,
            include_item_types: vec![crate::models::BaseItemKind::Playlist],
            sort_by: vec!["SortName".into()],
            ..Default::default()
        };
        self.items(&q).await
    }

    /// Legt eine private Wiedergabeliste an und gibt ihre ID zurück.
    pub async fn create_playlist(&self, name: &str, ids: &[String]) -> Result<String> {
        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct Body<'a> {
            name: &'a str,
            ids: &'a [String],
            user_id: &'a str,
            media_type: &'a str,
            is_public: bool,
        }
        #[derive(Deserialize)]
        struct Created {
            #[serde(rename = "Id")]
            id: String,
        }
        let body = Body {
            name,
            ids,
            user_id: self.user_id()?,
            media_type: "Video",
            is_public: false,
        };
        let req = self
            .request(Method::POST, self.endpoint(&["Playlists"]))
            .json(&body);
        let created: Created = Self::json(req).await?;
        Ok(created.id)
    }

    /// IDs der Einträge einer Wiedergabeliste, in Listenreihenfolge.
    pub async fn playlist_item_ids(&self, playlist_id: &str) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Playlist {
            #[serde(rename = "ItemIds", default)]
            item_ids: Vec<String>,
        }
        let p: Playlist =
            Self::json(self.request(Method::GET, self.endpoint(&["Playlists", playlist_id])))
                .await?;
        Ok(p.item_ids)
    }

    /// Fügt Einträge hinzu. Eine Serie fügt der Server als alle Folgen ein.
    pub async fn add_to_playlist(&self, playlist_id: &str, ids: &[String]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let user_id = self.user_id()?;
        let req = self
            .request(
                Method::POST,
                self.endpoint(&["Playlists", playlist_id, "Items"]),
            )
            .query(&[("ids", ids.join(",").as_str()), ("userId", user_id)]);
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// Entfernt Einträge (anhand ihrer Medien-IDs) aus einer Wiedergabeliste.
    pub async fn remove_from_playlist(&self, playlist_id: &str, item_ids: &[String]) -> Result<()> {
        #[derive(Deserialize)]
        struct Entry {
            #[serde(rename = "Id")]
            id: String,
            #[serde(rename = "PlaylistItemId")]
            playlist_item_id: Option<String>,
        }
        #[derive(Deserialize)]
        struct Entries {
            #[serde(rename = "Items", default)]
            items: Vec<Entry>,
        }
        let user_id = self.user_id()?;
        let entries: Entries = Self::json(
            self.request(
                Method::GET,
                self.endpoint(&["Playlists", playlist_id, "Items"]),
            )
            .query(&[("userId", user_id)]),
        )
        .await?;
        let entry_ids: Vec<String> = entries
            .items
            .into_iter()
            .filter(|e| item_ids.contains(&e.id))
            .filter_map(|e| e.playlist_item_id)
            .collect();
        if entry_ids.is_empty() {
            return Ok(());
        }
        let req = self
            .request(
                Method::DELETE,
                self.endpoint(&["Playlists", playlist_id, "Items"]),
            )
            .query(&[("entryIds", entry_ids.join(","))]);
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// Benennt eine Wiedergabeliste um.
    pub async fn rename_playlist(&self, playlist_id: &str, name: &str) -> Result<()> {
        #[derive(Serialize)]
        struct Body<'a> {
            #[serde(rename = "Name")]
            name: &'a str,
        }
        self.send_json(self.endpoint(&["Playlists", playlist_id]), &Body { name })
            .await
    }

    /// Kontoeinstellung „Nächste Folge automatisch abspielen“ (gilt für alle
    /// Jellyfin-Apps dieses Kontos).
    pub async fn next_episode_autoplay(&self) -> Result<bool> {
        let config = self.user_configuration().await?;
        Ok(config
            .get("EnableNextEpisodeAutoPlay")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true))
    }

    pub async fn set_next_episode_autoplay(&self, on: bool) -> Result<()> {
        let mut config = self.user_configuration().await?;
        config["EnableNextEpisodeAutoPlay"] = on.into();
        let mut url = self.endpoint(&["Users", "Configuration"]);
        url.query_pairs_mut().append_pair("userId", self.user_id()?);
        self.send_json(url, &config).await
    }

    /// Die komplette Kontokonfiguration; beim Ändern wird sie unverändert
    /// zurückgeschickt, damit keine anderen Einstellungen verloren gehen.
    async fn user_configuration(&self) -> Result<serde_json::Value> {
        let user: serde_json::Value =
            Self::json(self.request(Method::GET, self.endpoint(&["Users", self.user_id()?])))
                .await?;
        match user.get("Configuration") {
            Some(c) if c.is_object() => Ok(c.clone()),
            _ => Err(Error::Decode("Konto ohne Konfiguration".into())),
        }
    }

    /// Löscht einen Eintrag, z. B. eine eigene Wiedergabeliste.
    pub async fn delete_item(&self, item_id: &str) -> Result<()> {
        let req = self.request(Method::DELETE, self.endpoint(&["Items", item_id]));
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// Als gesehen bzw. ungesehen markieren.
    pub async fn set_played(&self, item_id: &str, played: bool) -> Result<()> {
        let user_id = self.user_id()?;
        let method = if played { Method::POST } else { Method::DELETE };
        let req = self
            .request(method, self.endpoint(&["UserPlayedItems", item_id]))
            .query(&[("userId", user_id)]);
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// Als Favorit markieren bzw. entfernen.
    pub async fn set_favorite(&self, item_id: &str, favorite: bool) -> Result<()> {
        let user_id = self.user_id()?;
        let method = if favorite {
            Method::POST
        } else {
            Method::DELETE
        };
        let req = self
            .request(method, self.endpoint(&["UserFavoriteItems", item_id]))
            .query(&[("userId", user_id)]);
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// `GET /QuickConnect/Enabled`.
    pub async fn quick_connect_enabled(&self) -> Result<bool> {
        Self::json(self.request(Method::GET, self.endpoint(&["QuickConnect", "Enabled"]))).await
    }

    /// `POST /QuickConnect/Initiate`: liefert Code (zum Anzeigen) und Secret.
    pub async fn quick_connect_initiate(&self) -> Result<QuickConnectResult> {
        Self::json(self.request(Method::POST, self.endpoint(&["QuickConnect", "Initiate"]))).await
    }

    /// `GET /QuickConnect/Connect`: Status einer Quick-Connect-Anfrage.
    pub async fn quick_connect_status(&self, secret: &str) -> Result<QuickConnectResult> {
        let req = self
            .request(Method::GET, self.endpoint(&["QuickConnect", "Connect"]))
            .query(&[("secret", secret)]);
        Self::json(req).await
    }

    /// `POST /QuickConnect/Authorize`: bestätigt einen Code mit der eigenen
    /// Sitzung (z. B. um ein anderes Gerät anzumelden).
    pub async fn quick_connect_authorize(&self, code: &str) -> Result<()> {
        self.user_id()?;
        let req = self
            .request(Method::POST, self.endpoint(&["QuickConnect", "Authorize"]))
            .query(&[("code", code)]);
        Self::check(req.send().await?).await?;
        Ok(())
    }

    /// `POST /Users/AuthenticateWithQuickConnect`, nachdem der Code bestätigt wurde.
    pub async fn authenticate_with_quick_connect(
        &self,
        secret: &str,
    ) -> Result<(Client, AuthenticationResult)> {
        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct Body<'a> {
            secret: &'a str,
        }
        let req = self
            .request(
                Method::POST,
                self.endpoint(&["Users", "AuthenticateWithQuickConnect"]),
            )
            .json(&Body { secret });
        let result: AuthenticationResult = Self::json(req).await?;
        let client = self.clone().with_session(Session {
            access_token: result.access_token.clone(),
            user_id: result.user.id.clone(),
        });
        Ok((client, result))
    }

    /// `GET /MediaSegments/{id}`: Intro, Abspann, Rückblick usw. Ohne Plugin
    /// wie „Intro Skipper“ ist die Liste leer.
    pub async fn media_segments(&self, item_id: &str) -> Result<Vec<MediaSegment>> {
        let req = self.request(Method::GET, self.endpoint(&["MediaSegments", item_id]));
        let result: MediaSegmentsResult = Self::json(req).await?;
        Ok(result.items)
    }

    /// Zusatzinfos für den Player: Trickplay-Auflösung, die `preferred_width`
    /// am nächsten kommt (samt Medienquelle), und die Kapitelmarken.
    pub async fn playback_details(
        &self,
        item_id: &str,
        media_source_id: Option<&str>,
        preferred_width: u32,
    ) -> Result<PlaybackDetails> {
        let user_id = self.user_id()?;
        let req = self
            .request(Method::GET, self.endpoint(&["Items", item_id]))
            .query(&[("userId", user_id), ("fields", "Trickplay,Chapters")]);
        let item: BaseItemDto = Self::json(req).await?;
        Ok(PlaybackDetails {
            trickplay: pick_trickplay(&item, media_source_id, preferred_width),
            chapters: item.chapters,
        })
    }

    /// URL eines Trickplay-Kachelbildes.
    pub fn trickplay_tile_url(
        &self,
        item_id: &str,
        width: u32,
        index: u32,
        media_source_id: &str,
    ) -> Url {
        let mut url = self.endpoint(&[
            "Videos",
            item_id,
            "Trickplay",
            &width.to_string(),
            &format!("{index}.jpg"),
        ]);
        url.query_pairs_mut()
            .append_pair("mediaSourceId", media_source_id);
        url
    }

    /// URL eines Bildes in der gewünschten Höhe (in Pixeln).
    pub fn image_url(
        &self,
        item_id: &str,
        image_type: &str,
        tag: Option<&str>,
        max_height: u32,
    ) -> Url {
        let mut url = self.endpoint(&["Items", item_id, "Images", image_type]);
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("fillHeight", &max_height.to_string());
            q.append_pair("quality", "90");
            if let Some(tag) = tag {
                q.append_pair("tag", tag);
            }
        }
        url
    }

    /// Vorschaubild eines Kapitels (`GET /Items/{id}/Images/Chapter/{index}`).
    pub fn chapter_image_url(&self, item_id: &str, index: u32, tag: &str, max_height: u32) -> Url {
        let mut url = self.endpoint(&["Items", item_id, "Images", "Chapter", &index.to_string()]);
        url.query_pairs_mut()
            .append_pair("tag", tag)
            .append_pair("fillHeight", &max_height.to_string())
            .append_pair("quality", "90");
        url
    }

    /// Profilbild eines Benutzers (`GET /UserImage`).
    pub fn user_image_url(&self, user_id: &str, tag: &str, max_height: u32) -> Url {
        let mut url = self.endpoint(&["UserImage"]);
        url.query_pairs_mut()
            .append_pair("userId", user_id)
            .append_pair("tag", tag)
            .append_pair("fillHeight", &max_height.to_string())
            .append_pair("quality", "90");
        url
    }

    /// Lädt ein Bild (JPEG/PNG/WebP) als Bytes.
    pub async fn fetch_image(&self, url: Url) -> Result<Vec<u8>> {
        let resp = Self::check(
            self.request(Method::GET, url)
                .header(header::ACCEPT, "image/*")
                .send()
                .await?,
        )
        .await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Liest den Anfang eines Streams und verwirft ihn. Weckt schlafende
    /// Festplatten auf dem Server und füllt dessen Dateicache, damit der
    /// spätere Start schnell geht.
    pub async fn warm_up(&self, url: Url, bytes: u64) -> Result<u64> {
        let mut resp = Self::check(
            self.request(Method::GET, url)
                .header(
                    header::RANGE,
                    format!("bytes=0-{}", bytes.saturating_sub(1)),
                )
                .send()
                .await?,
        )
        .await?;
        let mut read = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            read += chunk.len() as u64;
            if read >= bytes {
                break;
            }
        }
        Ok(read)
    }

    /// `POST /Items/{id}/PlaybackInfo` mit dem mpv-Geräteprofil.
    pub async fn playback_info(
        &self,
        item_id: &str,
        start_ticks: Option<i64>,
    ) -> Result<PlaybackInfoResponse> {
        let user_id = self.user_id()?.to_owned();
        let body = PlaybackInfoRequest {
            user_id: user_id.clone(),
            start_time_ticks: start_ticks,
            auto_open_live_stream: true,
            enable_direct_play: true,
            enable_direct_stream: true,
            enable_transcoding: true,
            device_profile: DeviceProfile::mpv_desktop(),
        };
        let req = self
            .request(
                Method::POST,
                self.endpoint(&["Items", item_id, "PlaybackInfo"]),
            )
            .query(&[("userId", user_id.as_str())])
            .json(&body);
        Self::json(req).await
    }

    /// Wählt für eine Medienquelle die passende Stream-URL und Abspielart.
    ///
    /// Direct Play wird bevorzugt (statischer Stream, mpv dekodiert selbst),
    /// sonst die HLS-URL des Servers.
    pub fn stream_url(
        &self,
        item_id: &str,
        source: &MediaSourceInfo,
        play_session_id: Option<&str>,
    ) -> Result<(Url, PlayMethod)> {
        if source.supports_direct_play || source.supports_direct_stream {
            let mut url = self.endpoint(&["Videos", item_id, "stream"]);
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("static", "true");
                q.append_pair("mediaSourceId", &source.id);
                if let Some(tag) = &source.e_tag {
                    q.append_pair("tag", tag);
                }
                if let Some(ps) = play_session_id {
                    q.append_pair("playSessionId", ps);
                }
            }
            let method = if source.supports_direct_play {
                PlayMethod::DirectPlay
            } else {
                PlayMethod::DirectStream
            };
            return Ok((url, method));
        }
        match &source.transcoding_url {
            Some(t) => Ok((self.resolve(t)?, PlayMethod::Transcode)),
            None => Err(Error::Decode(
                "Server bietet keine abspielbare Quelle an".into(),
            )),
        }
    }

    /// URL einer externen Untertitelspur (`DeliveryUrl`), absolut gemacht.
    pub fn subtitle_url(&self, stream: &MediaStream) -> Option<Url> {
        stream
            .delivery_url
            .as_deref()
            .and_then(|u| self.resolve(u).ok())
    }

    pub async fn report_playback_start(&self, report: &PlaybackReport) -> Result<()> {
        self.send_json(self.endpoint(&["Sessions", "Playing"]), report)
            .await
    }

    pub async fn report_playback_progress(&self, report: &PlaybackReport) -> Result<()> {
        self.send_json(self.endpoint(&["Sessions", "Playing", "Progress"]), report)
            .await
    }

    pub async fn report_playback_stopped(&self, report: &PlaybackReport) -> Result<()> {
        self.send_json(self.endpoint(&["Sessions", "Playing", "Stopped"]), report)
            .await
    }
}

/// Ergebnis von [`Client::playback_details`].
#[derive(Debug, Clone, Default)]
pub struct PlaybackDetails {
    /// Medienquelle und Trickplay-Auflösung, falls der Server Bilder hat.
    pub trickplay: Option<(String, TrickplayInfo)>,
    pub chapters: Vec<ChapterInfo>,
}

/// Wählt die passende Trickplay-Auflösung aus.
pub fn pick_trickplay(
    item: &BaseItemDto,
    media_source_id: Option<&str>,
    preferred_width: u32,
) -> Option<(String, TrickplayInfo)> {
    let (source, resolutions) =
        match media_source_id.and_then(|id| item.trickplay.get_key_value(id)) {
            Some(found) => found,
            None => item.trickplay.iter().next()?,
        };
    resolutions
        .values()
        .filter(|t| t.thumbnail_count > 0)
        .min_by_key(|t| t.width.abs_diff(preferred_width))
        .map(|t| (source.clone(), t.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_adds_scheme_and_slash() {
        assert_eq!(
            normalize_server_url("jf.local:8096").unwrap().as_str(),
            "http://jf.local:8096/"
        );
        assert_eq!(
            normalize_server_url(" https://example.org/jellyfin ")
                .unwrap()
                .as_str(),
            "https://example.org/jellyfin/"
        );
        assert!(normalize_server_url("").is_err());
        assert!(normalize_server_url("ftp://x").is_err());
    }

    #[test]
    fn endpoint_keeps_subpath() {
        let c = Client::new(
            "https://example.org/jellyfin",
            ClientInfo::new("a", "1", "b", "c"),
        )
        .unwrap();
        assert_eq!(
            c.endpoint(&["Users", "Me"]).as_str(),
            "https://example.org/jellyfin/Users/Me"
        );
        assert_eq!(
            c.resolve("/videos/1/master.m3u8?x=1").unwrap().as_str(),
            "https://example.org/jellyfin/videos/1/master.m3u8?x=1"
        );
    }

    #[test]
    fn stream_url_prefers_direct_play() {
        let c = Client::new("http://h:8096", ClientInfo::new("a", "1", "b", "c")).unwrap();
        let src = MediaSourceInfo {
            id: "s1".into(),
            supports_direct_play: true,
            ..Default::default()
        };
        let (url, m) = c.stream_url("i1", &src, Some("ps")).unwrap();
        assert_eq!(m, PlayMethod::DirectPlay);
        assert_eq!(
            url.as_str(),
            "http://h:8096/Videos/i1/stream?static=true&mediaSourceId=s1&playSessionId=ps"
        );

        let src = MediaSourceInfo {
            id: "s1".into(),
            transcoding_url: Some("/videos/i1/master.m3u8?a=b".into()),
            ..Default::default()
        };
        let (url, m) = c.stream_url("i1", &src, None).unwrap();
        assert_eq!(m, PlayMethod::Transcode);
        assert_eq!(url.as_str(), "http://h:8096/videos/i1/master.m3u8?a=b");
    }
}
