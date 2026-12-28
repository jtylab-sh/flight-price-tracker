//! What an answer shows once does not stay in the browser's cache.

use axum::{
    http::{StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};

use super::{fresh, log_in, passkeys::SERVER, set_up};
use crate::testing::{PASSWORD, body_json, send, session_cookie};

fn cached(response: &Response) -> &str {
    response.headers()[header::CACHE_CONTROL].to_str().unwrap()
}

#[tokio::test]
async fn no_answer_with_a_secret_is_cached() {
    let (app, _, code) = fresh(Some(SERVER)).await;
    let first = set_up(&app, &code).await;
    assert_eq!(cached(&first), "no-store", "the first account's session");
    let ada = session_cookie(&first);
    assert_eq!(cached(&log_in(&app, "ada", PASSWORD).await), "no-store");

    let key = json!({ "name": "Claude", "kind": "read" });
    let invite = "/api/invites";
    for (path, cookie, body, secret) in [
        ("/api/me/api-keys", ada.as_str(), key, "key"),
        (invite, &ada, Value::Null, "token"),
        (
            "/api/me/passkeys/challenge",
            &ada,
            Value::Null,
            "ceremonyId",
        ),
        ("/api/auth/passkey/challenge", "", Value::Null, "ceremonyId"),
    ] {
        let answer = send(&app, "POST", path, cookie, body).await;
        assert!(answer.status().is_success(), "{path}");
        assert_eq!(cached(&answer), "no-store", "{path}");
        assert!(!body_json(answer).await[secret].is_null(), "{path}");
    }

    let token =
        body_json(send(&app, "POST", invite, &ada, Value::Null).await).await["token"].take();
    let bob = json!({ "token": token, "username": "bob", "password": PASSWORD, "locale": "en" });
    let bob = send(&app, "POST", "/api/auth/accept-invite", "", bob).await;
    assert_eq!(bob.status(), StatusCode::CREATED);
    assert_eq!(cached(&bob), "no-store");

    // A read has no secret, and its ETag is of use only if it is kept.
    let trips = send(&app, "GET", "/api/trips", &ada, Value::Null).await;
    assert_eq!(cached(&trips), "private");
}
