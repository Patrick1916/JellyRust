use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// Werte, die im Authorization-Header unverändert bleiben dürfen.
const HEADER_VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Angaben, mit denen sich der Client beim Server ausweist.
///
/// Jellyfin zeigt diese Werte im Dashboard unter "Geräte" an. Die `device_id`
/// muss pro Installation stabil bleiben, sonst legt der Server bei jedem Start
/// ein neues Gerät an.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientInfo {
    pub client: String,
    pub version: String,
    pub device: String,
    pub device_id: String,
}

impl ClientInfo {
    pub fn new(
        client: impl Into<String>,
        version: impl Into<String>,
        device: impl Into<String>,
        device_id: impl Into<String>,
    ) -> Self {
        Self {
            client: client.into(),
            version: version.into(),
            device: device.into(),
            device_id: device_id.into(),
        }
    }
}

/// Baut den Wert des `Authorization`-Headers im Format von Jellyfin 12.
///
/// Beispiel: `MediaBrowser Client="JellyRust", Device="PC", DeviceId="abc", Version="0.1.0", Token="..."`
pub fn authorization_header(info: &ClientInfo, token: Option<&str>) -> String {
    let enc = |v: &str| utf8_percent_encode(v, HEADER_VALUE).to_string();
    let mut value = format!(
        "MediaBrowser Client=\"{}\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
        enc(&info.client),
        enc(&info.device),
        enc(&info.device_id),
        enc(&info.version),
    );
    if let Some(token) = token {
        value.push_str(&format!(", Token=\"{}\"", enc(token)));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_without_token() {
        let info = ClientInfo::new("JellyRust", "0.1.0", "Mein PC", "id-1");
        assert_eq!(
            authorization_header(&info, None),
            r#"MediaBrowser Client="JellyRust", Device="Mein%20PC", DeviceId="id-1", Version="0.1.0""#
        );
    }

    #[test]
    fn header_with_token_escapes_quotes() {
        let info = ClientInfo::new("JellyRust", "0.1.0", "PC\"x", "id");
        let h = authorization_header(&info, Some("abc123"));
        assert!(h.contains(r#"Device="PC%22x""#));
        assert!(h.ends_with(r#", Token="abc123""#));
    }
}
