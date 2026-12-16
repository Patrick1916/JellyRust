//! Tests gegen einen nachgebauten Jellyfin-Server (wiremock).

use jf_api::{Client, ClientInfo, Error, ItemsQuery, models::BaseItemKind};
use wiremock::matchers::{body_json, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn info() -> ClientInfo {
    ClientInfo::new("JellyRust", "0.1.0", "Test-PC", "device-1")
}

#[tokio::test]
async fn login_sends_mediabrowser_header_and_stores_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateByName"))
        // wiremock trennt Header an Kommas, deshalb Prüfung per Regex.
        .and(header_regex(
            "authorization",
            r#"^MediaBrowser Client="JellyRust", Device="Test-PC", DeviceId="device-1", Version="0.1.0"$"#,
        ))
        .and(body_json(serde_json::json!({"Username": "patrick", "Pw": "geheim"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "User": {"Id": "u1", "Name": "patrick", "ServerId": "s1"},
            "AccessToken": "tok123",
            "ServerId": "s1"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/UserViews"))
        .and(query_param("userId", "u1"))
        .and(header_regex("authorization", r#"Token="tok123"$"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "Items": [
                {"Id": "lib1", "Name": "Filme", "Type": "CollectionFolder", "CollectionType": "movies"},
                {"Id": "lib2", "Name": "Serien", "Type": "CollectionFolder", "CollectionType": "tvshows"}
            ],
            "TotalRecordCount": 2,
            "StartIndex": 0
        })))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), info()).unwrap();
    let (client, auth) = client
        .authenticate_by_name("patrick", "geheim")
        .await
        .unwrap();
    assert_eq!(auth.user.name, "patrick");
    assert_eq!(client.session().unwrap().access_token, "tok123");

    let views = client.user_views().await.unwrap();
    assert_eq!(views.items.len(), 2);
    assert_eq!(views.items[1].collection_type.as_deref(), Some("tvshows"));
    assert_eq!(views.items[0].kind, BaseItemKind::CollectionFolder);
}

#[tokio::test]
async fn wrong_password_maps_to_unauthorized() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateByName"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let client = Client::new(&server.uri(), info()).unwrap();
    let err = client.authenticate_by_name("x", "y").await.unwrap_err();
    assert!(matches!(err, Error::Unauthorized), "{err:?}");
}

#[tokio::test]
async fn items_query_is_paged() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("parentId", "lib1"))
        .and(query_param("startIndex", "100"))
        .and(query_param("limit", "50"))
        .and(query_param("includeItemTypes", "Movie,Series"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "Items": [{"Id": "m1", "Name": "Film", "Type": "Movie", "ProductionYear": 2024,
                       "ImageTags": {"Primary": "abc"}}],
            "TotalRecordCount": 151,
            "StartIndex": 100
        })))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), info())
        .unwrap()
        .with_session(jf_api::Session {
            access_token: "t".into(),
            user_id: "u1".into(),
        });
    let res = client
        .items(&ItemsQuery::library("lib1").page(100, 50))
        .await
        .unwrap();
    assert_eq!(res.total_record_count, 151);
    assert_eq!(res.items[0].production_year, Some(2024));
    assert_eq!(res.items[0].primary_image_tag(), Some("abc"));
}

#[tokio::test]
async fn calls_without_session_fail_early() {
    let client = Client::new("http://127.0.0.1:9", info()).unwrap();
    assert!(matches!(client.user_views().await, Err(Error::NotLoggedIn)));
}
