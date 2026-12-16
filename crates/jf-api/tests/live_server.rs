//! Optionaler Test gegen einen echten Jellyfin-Server.
//!
//! Läuft nur, wenn `JELLYFIN_TEST_URL`, `JELLYFIN_TEST_USER` und
//! `JELLYFIN_TEST_PASSWORD` gesetzt sind (in CI gegen Jellyfin in Docker).

use jf_api::{Client, ClientInfo, ItemsQuery};

#[tokio::test]
async fn live_login_and_browse() {
    let (Ok(url), Ok(user), Ok(pw)) = (
        std::env::var("JELLYFIN_TEST_URL"),
        std::env::var("JELLYFIN_TEST_USER"),
        std::env::var("JELLYFIN_TEST_PASSWORD"),
    ) else {
        eprintln!("JELLYFIN_TEST_* nicht gesetzt, Test übersprungen");
        return;
    };

    let client = Client::new(
        &url,
        ClientInfo::new("JellyRust-Test", "0.1.0", "CI", "jellyrust-ci"),
    )
    .unwrap();
    let info = client.public_info().await.unwrap();
    eprintln!("Server {} Version {}", info.server_name, info.version);

    let (client, _) = client.authenticate_by_name(&user, &pw).await.unwrap();
    let me = client.current_user().await.unwrap();
    assert_eq!(me.name, user);

    let views = client.user_views().await.unwrap();
    assert!(
        !views.items.is_empty(),
        "Testserver braucht mindestens eine Bibliothek"
    );

    let mut playable = None;
    for view in &views.items {
        let items = client
            .items(&ItemsQuery::library(&view.id).page(0, 50))
            .await
            .unwrap();
        for item in items.items {
            if item.kind.is_playable() {
                playable = Some(item);
            } else if item.kind == jf_api::models::BaseItemKind::Series {
                let eps = client.episodes(&item.id).await.unwrap();
                assert!(!eps.items.is_empty());
            }
        }
    }

    if let Some(item) = playable {
        let pb = client.playback_info(&item.id, None).await.unwrap();
        let source = &pb.media_sources[0];
        let (url, method) = client
            .stream_url(&item.id, source, pb.play_session_id.as_deref())
            .unwrap();
        eprintln!("{} -> {url} ({method:?})", item.name);
    }
    client.logout().await.unwrap();
}
