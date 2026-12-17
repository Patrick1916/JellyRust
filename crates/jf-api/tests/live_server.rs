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
    // Startseite
    let resume = client.resume_items(12).await.unwrap();
    let next = client.next_up(12).await.unwrap();
    eprintln!(
        "Weiterschauen: {}, Nächste Folge: {}",
        resume.items.len(),
        next.items.len()
    );
    for view in &views.items {
        let latest = client.latest(Some(&view.id), 16).await.unwrap();
        eprintln!("Neu in {}: {}", view.name, latest.len());
    }

    // Serien mit Staffeln
    let series = client
        .items(&jf_api::ItemsQuery {
            include_item_types: vec![jf_api::models::BaseItemKind::Series],
            recursive: true,
            ..Default::default()
        })
        .await
        .unwrap();
    if let Some(s) = series.items.first() {
        let seasons = client.seasons(&s.id).await.unwrap();
        let season = seasons.items.first().expect("Serie ohne Staffel");
        let eps = client.season_episodes(&s.id, &season.id).await.unwrap();
        assert!(!eps.items.is_empty());
        let ep = &eps.items[0];
        client.set_played(&ep.id, false).await.unwrap();
        client.set_favorite(&ep.id, true).await.unwrap();
        let reloaded = client.item(&ep.id).await.unwrap();
        assert!(reloaded.user_data.as_ref().unwrap().is_favorite);
        client.set_favorite(&ep.id, false).await.unwrap();
    }

    // Suche
    let any_movie = client
        .items(&jf_api::ItemsQuery {
            include_item_types: vec![jf_api::models::BaseItemKind::Movie],
            recursive: true,
            limit: Some(1),
            ..Default::default()
        })
        .await
        .unwrap();
    let name = &any_movie.items.first().expect("kein Film").name;
    let term: String = name.chars().take(4).collect();
    let found = client.search(&term, 20).await.unwrap();
    assert!(
        found.items.iter().any(|i| &i.name == name),
        "Suche nach '{term}' findet '{name}' nicht"
    );

    // Ähnliche Titel und Filterwerte
    let similar = client.similar(&any_movie.items[0].id, 6).await.unwrap();
    println!("Ähnlich: {}", similar.items.len());
    let filters = client
        .filter_values(None, &[jf_api::models::BaseItemKind::Movie])
        .await
        .unwrap();
    println!(
        "Filter: {} Genres, {} Jahre",
        filters.genres.len(),
        filters.years.len()
    );

    // Eigene Listen: anlegen, Eintrag hinzufügen und entfernen, umbenennen, löschen
    let first_id = any_movie.items[0].id.clone();
    let list = client
        .create_playlist("JellyRust-Test", std::slice::from_ref(&first_id))
        .await
        .unwrap();
    assert_eq!(
        client.playlist_item_ids(&list).await.unwrap(),
        vec![first_id.clone()]
    );
    if let Some(s) = series.items.first() {
        client
            .add_to_playlist(&list, std::slice::from_ref(&s.id))
            .await
            .unwrap();
        assert!(client.playlist_item_ids(&list).await.unwrap().len() > 1);
    }
    client
        .remove_from_playlist(&list, std::slice::from_ref(&first_id))
        .await
        .unwrap();
    assert!(
        !client
            .playlist_item_ids(&list)
            .await
            .unwrap()
            .contains(&first_id)
    );
    // Jellyfin 12 übernimmt Umbenennen und Löschen verzögert und verliert sie
    // gelegentlich (Datenbankfehler im Server). Dann noch einmal senden.
    let mut renamed = false;
    'rename: for _ in 0..3 {
        client
            .rename_playlist(&list, "JellyRust-Test 2")
            .await
            .unwrap();
        for _ in 0..12 {
            let lists = client.playlists().await.unwrap();
            if lists
                .items
                .iter()
                .any(|l| l.id == list && l.name == "JellyRust-Test 2")
            {
                renamed = true;
                break 'rename;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }
    assert!(renamed, "Liste wurde nicht umbenannt");
    let mut gone = false;
    'delete: for attempt in 0..3 {
        let deleted = client.delete_item(&list).await;
        // Ein später Erfolg des ersten Versuchs lässt die Wiederholung scheitern.
        if attempt == 0 {
            deleted.unwrap();
        }
        for _ in 0..12 {
            let lists = client.playlists().await.unwrap();
            if !lists.items.iter().any(|l| l.id == list) {
                gone = true;
                break 'delete;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }
    assert!(gone, "Liste wurde nicht gelöscht");

    // Verlauf: gerade als gesehen markierter Titel steht vorn, mit Datum
    let watched = any_movie.items[0].id.clone();
    let was_played = any_movie.items[0]
        .user_data
        .as_ref()
        .is_some_and(|u| u.played);
    // Erst zurücksetzen: Jellyfin erneuert das Datum nicht, wenn der Titel
    // schon als gesehen gilt.
    client.set_played(&watched, false).await.unwrap();
    client.set_played(&watched, true).await.unwrap();
    let played = client.played_items(Some(5)).await.unwrap();
    println!(
        "Gesehen: {} ({} gesamt)",
        played.items.len(),
        played.total_record_count
    );
    assert_eq!(played.items[0].id, watched);
    let data = played.items[0].user_data.as_ref().unwrap();
    assert!(data.played && data.last_played_date.is_some());
    if !was_played {
        client.set_played(&watched, false).await.unwrap();
    }

    // Mediensegmente und Trickplay: Endpunkte antworten (ohne Plugin bzw.
    // ohne erzeugte Bilder ist das Ergebnis einfach leer).
    let movie_id = any_movie.items[0].id.clone();
    let segments = client.media_segments(&movie_id).await.unwrap();
    println!("Segmente: {}", segments.len());
    let details = client.playback_details(&movie_id, None, 320).await.unwrap();
    println!("Trickplay: {:?}", details.trickplay);
    // Das CI-Skript legt im Testfilm vier Kapitel an.
    let names: Vec<_> = details.chapters.iter().map(|c| c.name.clone()).collect();
    println!("Kapitel: {names:?}");
    if std::env::var("JELLYRUST_EXPECT_CHAPTERS").is_ok() {
        assert_eq!(details.chapters.len(), 4);
        assert_eq!(details.chapters[1].name.as_deref(), Some("Die Ankunft"));
        assert_eq!(details.chapters[1].start_seconds(), 4.0);
    }

    // Quick Connect: neues Gerät startet, angemeldete Sitzung bestätigt
    if client.quick_connect_enabled().await.unwrap() {
        let other = Client::new(
            &url,
            ClientInfo::new("JellyRust-Test", "0.1.0", "CI2", "jellyrust-ci-qc"),
        )
        .unwrap();
        let qc = other.quick_connect_initiate().await.unwrap();
        assert!(!qc.code.is_empty());
        assert!(
            !other
                .quick_connect_status(&qc.secret)
                .await
                .unwrap()
                .authenticated
        );
        client.quick_connect_authorize(&qc.code).await.unwrap();
        assert!(
            other
                .quick_connect_status(&qc.secret)
                .await
                .unwrap()
                .authenticated
        );
        let (other, auth) = other
            .authenticate_with_quick_connect(&qc.secret)
            .await
            .unwrap();
        assert_eq!(auth.user.name, user);
        other.logout().await.unwrap();
    }

    // Kontoeinstellung „nächste Folge automatisch“: umschalten und zurück
    let autoplay = client.next_episode_autoplay().await.unwrap();
    client.set_next_episode_autoplay(!autoplay).await.unwrap();
    assert_eq!(client.next_episode_autoplay().await.unwrap(), !autoplay);
    client.set_next_episode_autoplay(autoplay).await.unwrap();
    assert_eq!(client.next_episode_autoplay().await.unwrap(), autoplay);
    println!("Autoplay (Konto): {autoplay}");

    client.logout().await.unwrap();
}
