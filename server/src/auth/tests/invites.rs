use axum::{Router, http::StatusCode, response::Response};
use serde_json::{Value, json};

use super::{status, with_admin};
use crate::{
    auth::secret::sha256,
    testing::{PASSWORD, body_json, holds_to_the_second, scalar, send, session_cookie},
};

/// A new invite of the admin: its id and token.
async fn invite(app: &Router, admin: &str) -> (i64, String) {
    let response = send(app, "POST", "/api/invites", admin, Value::Null).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let invite = body_json(response).await;
    let token = invite["token"].as_str().unwrap().to_owned();
    (invite["id"].as_i64().unwrap(), token)
}

async fn accept(app: &Router, token: &str, username: &str) -> Response {
    let account = json!({
        "token": token, "username": username, "password": PASSWORD, "locale": "en",
    });
    send(app, "POST", "/api/auth/accept-invite", "", account).await
}

async fn pending(app: &Router, admin: &str) -> Vec<i64> {
    let response = send(app, "GET", "/api/invites", admin, Value::Null).await;
    let invites = body_json(response).await;
    let ids = invites.as_array().unwrap().iter();
    ids.map(|invite| invite["id"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn an_invite_opens_one_account_once() {
    let (app, db, ada) = with_admin(None).await;
    let (id, token) = invite(&app, &ada).await;
    assert_eq!(pending(&app, &ada).await, [id]);
    // Only a hash of the token is kept.
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM invites")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, sha256(&token));

    let bob = accept(&app, &token, " Bob ").await;
    assert_eq!(bob.status(), StatusCode::CREATED);
    let cookie = session_cookie(&bob);
    let signed_in = status(&app, &cookie).await;
    assert_eq!(signed_in["user"]["username"], "Bob");
    assert_eq!(signed_in["user"]["isAdmin"], false);
    let blocked = send(
        &app,
        "GET",
        "/api/me/blocked-airlines",
        &cookie,
        Value::Null,
    )
    .await;
    assert_eq!(body_json(blocked).await["safetyLists"][0]["on"], true);
    assert!(pending(&app, &ada).await.is_empty());

    let again = accept(&app, &token, "carol").await;
    assert_eq!(again.status(), StatusCode::UNAUTHORIZED);
    let unknown = accept(&app, &"0".repeat(64), "carol").await;
    assert_eq!(body_json(again).await, body_json(unknown).await);
}

#[tokio::test]
async fn expired_and_revoked_invites_open_nothing() {
    let (app, db, ada) = with_admin(None).await;
    let (expired, expired_token) = invite(&app, &ada).await;
    let (revoked, revoked_token) = invite(&app, &ada).await;
    sqlx::query("UPDATE invites SET expires_at = unixepoch() - 30 WHERE id = ?1")
        .bind(expired)
        .execute(&db)
        .await
        .unwrap();
    let late = accept(&app, &expired_token, "bob").await;
    assert_eq!(late.status(), StatusCode::UNAUTHORIZED);

    let gone = holds_to_the_second(async |now| {
        let expires = sqlx::query("UPDATE invites SET expires_at = ?1 WHERE id = ?2");
        expires.bind(now).bind(expired).execute(&db).await.unwrap();
        pending(&app, &ada).await == [revoked]
    });
    assert!(gone.await, "from the second it expires at");
    let path = format!("/api/invites/{revoked}");
    let revoke = send(&app, "DELETE", &path, &ada, Value::Null).await;
    assert_eq!(revoke.status(), StatusCode::NO_CONTENT);
    let again = send(&app, "DELETE", &path, &ada, Value::Null).await;
    assert_eq!(again.status(), StatusCode::NOT_FOUND);

    for token in [expired_token, revoked_token] {
        let response = accept(&app, &token, "bob").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    let accounts = scalar(&db, "SELECT COUNT(*) FROM users").await;
    assert_eq!(accounts, 1);
}

#[tokio::test]
async fn a_taken_username_leaves_the_invite_usable() {
    let (app, _, ada) = with_admin(None).await;
    let (_, token) = invite(&app, &ada).await;

    let taken = accept(&app, &token, "ADA").await;
    assert_eq!(taken.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(taken).await["code"], "username_taken");
    assert_eq!(
        accept(&app, &token, "bob").await.status(),
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn wrong_invites_never_hold_back_a_valid_one() {
    let (app, _, ada) = with_admin(None).await;
    let (_, token) = invite(&app, &ada).await;
    for n in 0..20 {
        let response = accept(&app, &format!("guess {n}"), "bob").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    let bob = accept(&app, &token, "bob").await;
    assert_eq!(bob.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn only_the_admin_manages_invites_and_accounts() {
    let (app, _, ada) = with_admin(None).await;
    let (id, token) = invite(&app, &ada).await;
    let (_, bobs) = invite(&app, &ada).await;
    let bob = session_cookie(&accept(&app, &bobs, "bob").await);

    let calls = [
        ("GET", "/api/invites".to_owned()),
        ("POST", "/api/invites".to_owned()),
        ("DELETE", format!("/api/invites/{id}")),
        ("GET", "/api/users".to_owned()),
        ("DELETE", "/api/users/1".to_owned()),
    ];
    for (method, path) in calls {
        let response = send(&app, method, &path, &bob, Value::Null).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {path}");
        let signed_out = send(&app, method, &path, "", Value::Null).await;
        assert_eq!(
            signed_out.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {path}"
        );
    }
    assert_eq!(pending(&app, &ada).await, [id]);
    assert_eq!(
        accept(&app, &token, "carol").await.status(),
        StatusCode::CREATED
    );
}
