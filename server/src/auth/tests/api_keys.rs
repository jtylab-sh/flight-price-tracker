use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::with_admin;
use crate::{
    airports,
    auth::secret::sha256,
    testing::{body_json, madeira, new_key, request, send, send_with_key, signed_in},
};

const KEYS: &str = "/api/me/api-keys";

async fn status_of(app: &Router, method: &str, path: &str, key: &str) -> StatusCode {
    let response = send_with_key(app, method, path, key, json!({})).await;
    response.status()
}

#[tokio::test]
async fn a_key_is_shown_once_and_works_until_it_is_revoked() {
    let (app, db, ada) = with_admin(None).await;
    let new = json!({ "name": " Claude ", "kind": "read" });
    let created = send(&app, "POST", KEYS, &ada, new).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = body_json(created).await;
    let key = created["key"].as_str().unwrap();
    assert!(key.starts_with("fpt_") && key.len() == 68, "{}", key.len());

    let listed = body_json(send(&app, "GET", KEYS, &ada, Value::Null).await).await;
    assert_eq!(listed[0]["name"], "Claude");
    assert_eq!(listed[0]["kind"], "read");
    assert_eq!(listed[0]["lastUsedAt"], Value::Null);
    assert!(listed[0].get("key").is_none());
    let stored: Vec<u8> = sqlx::query_scalar("SELECT key_hash FROM api_keys")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, sha256(key));

    assert_eq!(
        status_of(&app, "GET", "/api/trips", key).await,
        StatusCode::OK
    );
    let listed = body_json(send(&app, "GET", KEYS, &ada, Value::Null).await).await;
    assert!(listed[0]["lastUsedAt"].is_string());

    let path = format!("{KEYS}/{}", created["id"]);
    let bob = signed_in(&app, &db, "bob").await;
    let bobs = body_json(send(&app, "GET", KEYS, &bob, Value::Null).await).await;
    assert_eq!(bobs, json!([]));
    let not_his = send(&app, "DELETE", &path, &bob, Value::Null).await;
    assert_eq!(not_his.status(), StatusCode::NOT_FOUND);
    let revoked = send(&app, "DELETE", &path, &ada, Value::Null).await;
    assert_eq!(revoked.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        status_of(&app, "GET", "/api/trips", key).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn last_use_is_written_once_an_hour() {
    let (app, db, ada) = with_admin(None).await;
    let key = new_key(&app, &ada, "read").await;
    for (secs_ago, written) in [(3700, true), (3500, false)] {
        sqlx::query("UPDATE api_keys SET last_used_at = unixepoch() - ?1")
            .bind(secs_ago)
            .execute(&db)
            .await
            .unwrap();
        status_of(&app, "GET", "/api/trips", &key).await;
        let idle: i64 = sqlx::query_scalar("SELECT unixepoch() - last_used_at FROM api_keys")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(idle < 60, written, "{secs_ago}");
    }
}

#[tokio::test]
async fn an_account_has_at_most_twenty_keys() {
    let (app, _, ada) = with_admin(None).await;
    for _ in 0..20 {
        new_key(&app, &ada, "read").await;
    }
    let new = json!({ "name": "One more", "kind": "read" });
    let refused = send(&app, "POST", KEYS, &ada, new).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(refused).await["code"], "too_many_api_keys");
}

#[tokio::test]
async fn wrong_keys_get_one_answer_then_wait_and_hold_nobody_back() {
    let (app, _, ada) = with_admin(None).await;
    let key = new_key(&app, &ada, "read").await;
    let revoked = new_key(&app, &ada, "read").await;
    let path = format!("{KEYS}/2");
    send(&app, "DELETE", &path, &ada, Value::Null).await;

    let first = send_with_key(&app, "GET", "/api/trips", "fpt_wrong", Value::Null).await;
    assert_eq!(first.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(first.headers()[header::WWW_AUTHENTICATE], "Bearer");
    let first = body_json(first).await;
    // The same on an endpoint that no key may call, or that does not exist.
    for path in ["/api/trips", "/api/users", "/api/nope", "/api/health"] {
        let next = send_with_key(&app, "GET", path, &revoked, Value::Null).await;
        assert_eq!(body_json(next).await, first, "{path}");
    }
    let throttled = send_with_key(&app, "GET", "/api/trips", "fpt_wrong", Value::Null).await;
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(throttled.headers()[header::RETRY_AFTER], "30");
    assert_eq!(
        status_of(&app, "GET", "/api/trips", &key).await,
        StatusCode::OK
    );
}

/// Driven by the API's own description: an endpoint added later is closed
/// to keys until `api_keys::access` lists it.
#[tokio::test]
async fn keys_reach_only_what_is_open_to_their_kind() {
    let (app, _, ada) = with_admin(None).await;
    let (read, change) = (
        new_key(&app, &ada, "read").await,
        new_key(&app, &ada, "change").await,
    );
    let spec = send(&app, "GET", "/api/openapi.json", "", Value::Null).await;
    let spec = body_json(spec).await;
    let mut open = Vec::new();
    for (path, operations) in spec["paths"].as_object().unwrap() {
        for (method, operation) in operations.as_object().unwrap() {
            let method = method.to_uppercase();
            let url = path.replace("{id}", "99");
            let read = status_of(&app, &method, &url, &read).await;
            let change = status_of(&app, &method, &url, &change).await;
            let schemes = operation["security"].as_array().into_iter().flatten();
            let kind = schemes
                .filter_map(|scheme| scheme["apiKey"][0].as_str())
                .next();
            let shut = (
                read == StatusCode::FORBIDDEN,
                change == StatusCode::FORBIDDEN,
            );
            let expected = match kind {
                Some("read") => (false, false),
                Some("change") => (true, false),
                _ => (path != "/api/health", path != "/api/health"),
            };
            assert_eq!(shut, expected, "{method} {path}");
            if let Some(kind) = kind {
                open.push(format!("{method} {path} {kind}"));
            }
        }
    }
    let decided = [
        "GET /api/airlines read",
        "GET /api/me/blocked-airlines read",
        "GET /api/server read",
        "GET /api/trips read",
        "POST /api/trips change",
        "GET /api/trips/{id} read",
        "PATCH /api/trips/{id} change",
        "POST /api/trips/{id}/check change",
    ];
    assert_eq!(open, decided);
}

#[tokio::test]
async fn an_admins_key_is_no_admin_and_beats_the_cookie() {
    let (app, _, ada) = with_admin(None).await;
    let key = new_key(&app, &ada, "change").await;
    let with_both = |method, path| {
        request(method, path, &ada)
            .header(header::AUTHORIZATION, format!("bearer {key}"))
            .body(Body::empty())
            .unwrap()
    };
    let users = app.clone().oneshot(with_both("GET", "/api/users")).await;
    assert_eq!(users.unwrap().status(), StatusCode::FORBIDDEN);
    let trips = app.clone().oneshot(with_both("GET", "/api/trips")).await;
    let trips = trips.unwrap();
    assert_eq!(trips.status(), StatusCode::OK);
    assert_eq!(trips.headers()[header::CACHE_CONTROL], "private");

    // Another site's page cannot use a key either.
    let forged = request("POST", "/api/trips", "")
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::from(madeira().to_string()))
        .unwrap();
    let forged = app.clone().oneshot(forged).await.unwrap();
    assert_eq!(forged.status(), StatusCode::FORBIDDEN);

    // A bearer token that is no key of ours, as a proxy may add: the
    // session still counts.
    let proxied = request("GET", "/api/users", &ada)
        .header(header::AUTHORIZATION, "Bearer eyJhbGciOi")
        .body(Body::empty())
        .unwrap();
    let proxied = app.clone().oneshot(proxied).await.unwrap();
    assert_eq!(proxied.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_key_sees_and_changes_only_its_persons_things() {
    airports::init().unwrap();
    let (app, db, ada) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    let (adas, bobs) = (
        new_key(&app, &ada, "change").await,
        new_key(&app, &bob, "change").await,
    );
    let created = send_with_key(&app, "POST", "/api/trips", &adas, madeira()).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let trip = format!("/api/trips/{}", body_json(created).await["trip"]["id"]);
    let blocked = json!({ "airlines": ["FR"], "safetyLists": [] });
    send(&app, "PUT", "/api/me/blocked-airlines", &ada, blocked).await;

    let get = |path, key| send_with_key(&app, "GET", path, key, Value::Null);
    assert_eq!(body_json(get("/api/trips", &bobs).await).await, json!([]));
    assert_eq!(get(&trip, &bobs).await.status(), StatusCode::NOT_FOUND);
    let pause = json!({ "paused": true });
    let paused = send_with_key(&app, "PATCH", &trip, &bobs, pause.clone()).await;
    assert_eq!(paused.status(), StatusCode::NOT_FOUND);
    let check = format!("{trip}/check");
    let checked = send_with_key(&app, "POST", &check, &bobs, Value::Null).await;
    assert_eq!(checked.status(), StatusCode::NOT_FOUND);
    let his = body_json(get("/api/me/blocked-airlines", &bobs).await).await;
    assert_eq!(his["airlines"], json!([]));

    let hers = body_json(get("/api/me/blocked-airlines", &adas).await).await;
    assert_eq!(hers["airlines"][0]["code"], "FR");
    let paused = send_with_key(&app, "PATCH", &trip, &adas, pause).await;
    assert_eq!(body_json(paused).await["trip"]["paused"], true);
}
