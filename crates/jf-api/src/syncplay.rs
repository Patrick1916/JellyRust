//! SyncPlay (gemeinsam schauen) und der WebSocket des Servers.
//!
//! Ablauf: Gruppe anlegen oder beitreten (`/SyncPlay/New`, `/Join`). Wer
//! Pause, Weiter oder Spulen drückt, schickt das als Anfrage an den Server;
//! der verteilt einen Befehl mit Ausführungszeit (`When`, Serverzeit) an alle
//! über den WebSocket. Nach dem Laden bzw. Spulen meldet jeder Client
//! `Ready`, damit der Server erst startet, wenn alle so weit sind.

use futures_util::{SinkExt, StreamExt};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::{Client, Error, Result};

/// Eine SyncPlay-Gruppe.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct GroupInfo {
    pub group_id: String,
    pub group_name: String,
    pub state: String,
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct QueueItem {
    pub item_id: String,
    pub playlist_item_id: String,
}

/// Neue Warteschlange der Gruppe (`GroupUpdate` vom Typ `PlayQueue`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PlayQueue {
    pub reason: String,
    pub playlist: Vec<QueueItem>,
    pub playing_item_index: i32,
    pub start_position_ticks: i64,
    pub is_playing: bool,
}

impl PlayQueue {
    pub fn current(&self) -> Option<&QueueItem> {
        usize::try_from(self.playing_item_index)
            .ok()
            .and_then(|i| self.playlist.get(i))
    }
}

/// Befehl an alle Mitglieder (`SyncPlayCommand`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Command {
    pub group_id: String,
    pub playlist_item_id: String,
    /// Ausführungszeit in Serverzeit (RFC 3339).
    pub when: String,
    pub position_ticks: Option<i64>,
    /// `Unpause`, `Pause`, `Stop` oder `Seek`.
    pub command: String,
}

/// Nachricht vom Server, soweit sie für SyncPlay wichtig ist.
#[derive(Debug, Clone)]
pub enum ServerMessage {
    Command(Command),
    /// `GroupJoined`: Infos zur Gruppe.
    GroupJoined(GroupInfo),
    GroupLeft,
    UserJoined(String),
    UserLeft(String),
    PlayQueue(PlayQueue),
    /// Zustand der Gruppe (`Waiting`, `Paused`, `Playing` …) und Grund.
    StateUpdate {
        state: String,
        reason: String,
    },
    /// Gruppe existiert nicht, kein Zugriff o. ä.
    Problem(String),
    /// Verbindung neu aufgebaut (z. B. nach Netzwerkfehler).
    Connected,
    Disconnected,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct ReadyBody<'a> {
    when: &'a str,
    position_ticks: i64,
    is_playing: bool,
    playlist_item_id: &'a str,
}

/// Antwort von `/GetUtcTime`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UtcTime {
    pub request_reception_time: String,
    pub response_transmission_time: String,
}

impl Client {
    async fn post_empty(&self, path: &[&str]) -> Result<()> {
        Self::check(
            self.request(Method::POST, self.endpoint(path))
                .send()
                .await?,
        )
        .await?;
        Ok(())
    }

    pub async fn syncplay_groups(&self) -> Result<Vec<GroupInfo>> {
        Self::json(self.request(Method::GET, self.endpoint(&["SyncPlay", "List"]))).await
    }

    pub async fn syncplay_new(&self, name: &str) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "New"]),
            &serde_json::json!({ "GroupName": name }),
        )
        .await
    }

    pub async fn syncplay_join(&self, group_id: &str) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "Join"]),
            &serde_json::json!({ "GroupId": group_id }),
        )
        .await
    }

    pub async fn syncplay_leave(&self) -> Result<()> {
        self.post_empty(&["SyncPlay", "Leave"]).await
    }

    pub async fn syncplay_pause(&self) -> Result<()> {
        self.post_empty(&["SyncPlay", "Pause"]).await
    }

    pub async fn syncplay_unpause(&self) -> Result<()> {
        self.post_empty(&["SyncPlay", "Unpause"]).await
    }

    pub async fn syncplay_stop(&self) -> Result<()> {
        self.post_empty(&["SyncPlay", "Stop"]).await
    }

    pub async fn syncplay_seek(&self, position_ticks: i64) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "Seek"]),
            &serde_json::json!({ "PositionTicks": position_ticks }),
        )
        .await
    }

    /// Neue Warteschlange für die Gruppe (startet die Wiedergabe bei allen).
    pub async fn syncplay_set_queue(
        &self,
        item_ids: &[String],
        index: usize,
        start_ticks: i64,
    ) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "SetNewQueue"]),
            &serde_json::json!({
                "PlayingQueue": item_ids,
                "PlayingItemPosition": index,
                "StartPositionTicks": start_ticks,
            }),
        )
        .await
    }

    pub async fn syncplay_next_item(&self, playlist_item_id: &str) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "NextItem"]),
            &serde_json::json!({ "PlaylistItemId": playlist_item_id }),
        )
        .await
    }

    /// Meldet, dass dieser Client bereit ist (nach Laden oder Spulen).
    pub async fn syncplay_ready(
        &self,
        when: &str,
        position_ticks: i64,
        is_playing: bool,
        playlist_item_id: &str,
    ) -> Result<()> {
        let body = ReadyBody {
            when,
            position_ticks,
            is_playing,
            playlist_item_id,
        };
        self.send_json(self.endpoint(&["SyncPlay", "Ready"]), &body)
            .await
    }

    /// Meldet, dass dieser Client puffert.
    pub async fn syncplay_buffering(
        &self,
        when: &str,
        position_ticks: i64,
        is_playing: bool,
        playlist_item_id: &str,
    ) -> Result<()> {
        let body = ReadyBody {
            when,
            position_ticks,
            is_playing,
            playlist_item_id,
        };
        self.send_json(self.endpoint(&["SyncPlay", "Buffering"]), &body)
            .await
    }

    pub async fn syncplay_ping(&self, ping_ms: i64) -> Result<()> {
        self.send_json(
            self.endpoint(&["SyncPlay", "Ping"]),
            &serde_json::json!({ "Ping": ping_ms }),
        )
        .await
    }

    /// `GET /GetUtcTime` für den Zeitabgleich mit dem Server.
    pub async fn utc_time(&self) -> Result<UtcTime> {
        Self::json(self.request(Method::GET, self.endpoint(&["GetUtcTime"]))).await
    }

    /// Öffnet den WebSocket des Servers. Nachrichten kommen über den
    /// zurückgegebenen Empfänger; bei Verbindungsabbruch wird nach einigen
    /// Sekunden neu verbunden. Endet, wenn der Empfänger verworfen wird.
    pub fn open_socket(&self) -> Result<mpsc::UnboundedReceiver<ServerMessage>> {
        let session = self.session.as_ref().ok_or(Error::NotLoggedIn)?;
        let mut url = self.endpoint(&["socket"]);
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme)
            .map_err(|_| Error::InvalidUrl(url.to_string()))?;
        url.query_pairs_mut()
            .append_pair("api_key", &session.access_token)
            .append_pair("deviceId", &self.info.device_id);
        let (tx, rx) = mpsc::unbounded_channel();
        let auth = self.authorization_header();
        tokio::spawn(async move {
            loop {
                if tx.is_closed() {
                    return;
                }
                match run_socket(url.as_str(), &auth, &tx).await {
                    Ok(()) => return,
                    Err(e) => tracing::debug!("WebSocket getrennt: {e}"),
                }
                if tx.send(ServerMessage::Disconnected).is_err() {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        });
        Ok(rx)
    }
}

async fn run_socket(
    url: &str,
    auth: &str,
    tx: &mpsc::UnboundedSender<ServerMessage>,
) -> std::result::Result<(), String> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = url.into_client_request().map_err(|e| e.to_string())?;
    if let Ok(value) = auth.parse() {
        request.headers_mut().insert("Authorization", value);
    }
    let (ws, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| e.to_string())?;
    let (mut sink, mut stream) = ws.split();
    if tx.send(ServerMessage::Connected).is_err() {
        return Ok(());
    }
    let mut keep_alive = tokio::time::interval(std::time::Duration::from_secs(30));
    loop {
        tokio::select! {
            _ = keep_alive.tick() => {
                let msg = r#"{"MessageType":"KeepAlive"}"#;
                sink.send(Message::Text(msg.into())).await.map_err(|e| e.to_string())?;
            }
            msg = stream.next() => {
                let Some(msg) = msg else { return Err("Verbindung beendet".into()) };
                let msg = msg.map_err(|e| e.to_string())?;
                let Message::Text(text) = msg else { continue };
                let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
                if value["MessageType"] == "ForceKeepAlive" {
                    let msg = r#"{"MessageType":"KeepAlive"}"#;
                    sink.send(Message::Text(msg.into())).await.map_err(|e| e.to_string())?;
                    continue;
                }
                if let Some(m) = parse_message(&value)
                    && tx.send(m).is_err()
                {
                    return Ok(());
                }
            }
            _ = tx.closed() => return Ok(()),
        }
    }
}

/// Übersetzt eine WebSocket-Nachricht; `None` für alles ohne SyncPlay-Bezug.
pub fn parse_message(value: &Value) -> Option<ServerMessage> {
    let data = &value["Data"];
    match value["MessageType"].as_str()? {
        "SyncPlayCommand" => serde_json::from_value(data.clone())
            .ok()
            .map(ServerMessage::Command),
        "SyncPlayGroupUpdate" => {
            let inner = &data["Data"];
            let text = || inner.as_str().unwrap_or_default().to_string();
            Some(match data["Type"].as_str()? {
                "GroupJoined" => {
                    ServerMessage::GroupJoined(serde_json::from_value(inner.clone()).ok()?)
                }
                "GroupLeft" => ServerMessage::GroupLeft,
                "UserJoined" => ServerMessage::UserJoined(text()),
                "UserLeft" => ServerMessage::UserLeft(text()),
                "PlayQueue" => {
                    ServerMessage::PlayQueue(serde_json::from_value(inner.clone()).ok()?)
                }
                "StateUpdate" => ServerMessage::StateUpdate {
                    state: inner["State"].as_str().unwrap_or_default().to_string(),
                    reason: inner["Reason"].as_str().unwrap_or_default().to_string(),
                },
                "NotInGroup" => ServerMessage::GroupLeft,
                other => ServerMessage::Problem(other.to_string()),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_command_and_queue() {
        let cmd = serde_json::json!({
            "MessageType": "SyncPlayCommand",
            "Data": {"GroupId": "g", "PlaylistItemId": "p", "When": "2026-12-16T18:00:00.0000000Z",
                     "PositionTicks": 50_000_000, "Command": "Unpause", "EmittedAt": "x"}
        });
        match parse_message(&cmd) {
            Some(ServerMessage::Command(c)) => {
                assert_eq!(c.command, "Unpause");
                assert_eq!(c.position_ticks, Some(50_000_000));
            }
            other => panic!("{other:?}"),
        }
        let queue = serde_json::json!({
            "MessageType": "SyncPlayGroupUpdate",
            "Data": {"GroupId": "g", "Type": "PlayQueue", "Data": {
                "Reason": "NewPlaylist", "Playlist": [{"ItemId": "a", "PlaylistItemId": "pa"}],
                "PlayingItemIndex": 0, "StartPositionTicks": 10, "IsPlaying": true}}
        });
        match parse_message(&queue) {
            Some(ServerMessage::PlayQueue(q)) => {
                assert_eq!(q.current().unwrap().item_id, "a");
                assert!(q.is_playing);
            }
            other => panic!("{other:?}"),
        }
    }
}
