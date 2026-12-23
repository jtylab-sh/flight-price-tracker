//! The right password is let in: whoever signs in at the same moment, when
//! the server was busy, and right after `fpt reset-password`.

use axum::http::StatusCode;
use futures_util::future::join_all;
use serde_json::json;
use tokio::time;

use super::{account, fresh, log_in, with_admin};
use crate::{
    auth::{password, reset::set_password, reset_password},
    testing::{PASSWORD, TempDb, body_json, send},
};

#[tokio::test]
async fn right_passwords_at_the_same_moment_are_never_throttled() {
    let (app, _, _) = with_admin(None).await;
    let sign_ins = (0..12).map(|_| log_in(&app, "ada", PASSWORD));
    for response in join_all(sign_ins).await {
        // On a very slow machine the last ones may find the server busy.
        assert_ne!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }
    assert_eq!(log_in(&app, "ada", PASSWORD).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_sign_in_answered_busy_is_not_a_failed_one() {
    let (app, _, _) = with_admin(None).await;
    let first = password::turn().await.unwrap();
    let turns = (first, password::turn().await.unwrap());
    // No waiting for real: the clock jumps to the end of each wait.
    time::pause();
    for _ in 0..6 {
        let busy = log_in(&app, "ada", PASSWORD).await;
        assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
    time::resume();
    drop(turns);
    assert_eq!(log_in(&app, "ada", PASSWORD).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_reset_password_works_at_once() {
    let (app, db, _) = with_admin(None).await;
    for _ in 0..5 {
        log_in(&app, "ada", "not the password").await;
    }
    let locked = log_in(&app, "ada", PASSWORD).await;
    assert_eq!(locked.status(), StatusCode::TOO_MANY_REQUESTS);

    let new = "a new password";
    let hash = password::hash(new.to_owned()).await.unwrap();
    // What `fpt reset-password` does, in a process of its own.
    set_password(&db, "ada", &hash).await.unwrap().unwrap();
    let old = log_in(&app, "ada", PASSWORD).await;
    assert_eq!(old.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(log_in(&app, "ada", new).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_reset_with_a_mistyped_address_makes_no_database() {
    let file = TempDb::new("reset-mistyped");
    let error = reset_password(&file.url(), "ada").await.unwrap_err();
    assert!(error.to_string().contains(&file.0), "{error}");
    assert!(!std::fs::exists(&file.0).unwrap());
}

#[tokio::test]
async fn unknown_fields_are_refused() {
    let (app, _, code) = fresh(None).await;
    let mut setup = account(&code);
    setup["admin"] = json!(true);
    let refused = send(&app, "POST", "/api/auth/setup", "", setup).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let (app, _, ada) = with_admin(None).await;
    let login = json!({ "username": "ada", "password": PASSWORD, "remember": true });
    let locale = json!({ "locale": "en", "isAdmin": true });
    for (method, path, body) in [
        ("POST", "/api/auth/login", login),
        ("PATCH", "/api/me", locale),
    ] {
        let refused = send(&app, method, path, &ada, body).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        let detail = body_json(refused).await["detail"].to_string();
        assert!(detail.contains("unknown field"), "{detail}");
    }
}
