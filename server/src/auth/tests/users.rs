use std::convert::Infallible;

use axum::{body::Body, http::StatusCode};
use futures_util::stream;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, SqlitePool};
use tower::ServiceExt;

use super::{
    log_in,
    passkeys::{SERVER, authenticator, register},
    with_admin,
};
use crate::{
    airports,
    auth::{password, reset},
    dates,
    testing::{
        PASSWORD, body_json, new_key, request, send, send_with_key, session_cookie, signed_in,
    },
};

/// The tables with a `user_id` column: everything that belongs to an account.
async fn owned_tables(db: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT m.name FROM sqlite_master m, pragma_table_info(m.name) c
        WHERE m.type = 'table' AND c.name = 'user_id' ORDER BY m.name",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

async fn rows_of(db: &SqlitePool, table: &str, user_id: i64) -> i64 {
    // The table names come from the schema, not from a request.
    let sql = format!("SELECT COUNT(*) FROM {table} WHERE user_id = ?1");
    sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_one(db)
        .await
        .unwrap()
}

/// One row in every table an account has, for `user_id`, besides the trip
/// and the session the API made.
async fn fill(db: &SqlitePool, user_id: i64) {
    let day = dates::add_days(dates::today(), 30).unwrap().to_string();
    let rows = [
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            price_minor, currency, source, observed_at, expires_at)
        SELECT id, user_id, 'MXP', 'FNC', ?2, 9900, 'EUR', 'ryanair', 1, 4102444800
        FROM trips WHERE user_id = ?1",
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        SELECT id, user_id, 1, 9900, 'EUR' FROM trips WHERE user_id = ?1",
        "INSERT INTO alerts (trip_id, user_id, kind, price_minor, currency, origin,
            destination, departure_date, created_at, next_attempt_at)
        SELECT id, user_id, 'first_price', 9900, 'EUR', 'MXP', 'FNC', ?2, 1, 1
        FROM trips WHERE user_id = ?1",
        "INSERT INTO trip_sources (trip_id, user_id, source, outcome)
        SELECT id, user_id, 'ryanair', 'answered' FROM trips WHERE user_id = ?1",
        "INSERT INTO immediate_checks (user_id, requested_at) VALUES (?1, 1)",
        "INSERT INTO digests (user_id, due_at, title, body, created_at, next_attempt_at)
        VALUES (?1, 1, 'title', 'body', 1, 1)",
        "INSERT INTO passkeys (user_id, credential_id, name, credential)
        VALUES (?1, randomblob(16), 'Phone', '{}')",
        "INSERT INTO api_keys (user_id, name, kind, key_hash)
        VALUES (?1, 'Claude', 'read', randomblob(32))",
    ];
    for sql in rows {
        sqlx::query(sql)
            .bind(user_id)
            .bind(&day)
            .execute(db)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn removing_an_account_takes_everything_of_it_and_nothing_else() {
    airports::init().unwrap();
    let (app, db, ada) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    let trip = json!({
        "origins": ["MXP"], "destinations": ["FNC"],
        "earliestDeparture": dates::add_days(dates::today(), 30).unwrap().to_string(),
        "latestReturn": dates::add_days(dates::today(), 45).unwrap().to_string(),
        "minStayDays": 5, "maxStayDays": 7,
    });
    for cookie in [&ada, &bob] {
        let created = send(&app, "POST", "/api/trips", cookie, trip.clone()).await;
        assert_eq!(created.status(), StatusCode::CREATED);
    }
    for user_id in [1, 2] {
        fill(&db, user_id).await;
    }
    let bobs_key = new_key(&app, &bob, "read").await;
    let tables = owned_tables(&db).await;
    for table in &tables {
        // A table added later fails here until this test fills it too.
        assert!(
            rows_of(&db, table, 2).await > 0,
            "{table} has no row of bob"
        );
    }

    let removed = send(&app, "DELETE", "/api/users/2", &ada, Value::Null).await;
    assert_eq!(removed.status(), StatusCode::NO_CONTENT);
    for table in &tables {
        assert_eq!(rows_of(&db, table, 2).await, 0, "{table}");
        assert!(rows_of(&db, table, 1).await > 0, "{table}");
    }
    // His session and his key ended with him.
    let after = send(&app, "GET", "/api/trips", &bob, Value::Null).await;
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
    let after = send_with_key(&app, "GET", "/api/trips", &bobs_key, Value::Null).await;
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
    let accounts = body_json(send(&app, "GET", "/api/users", &ada, Value::Null).await).await;
    assert_eq!(accounts.as_array().unwrap().len(), 1);
    assert_eq!(accounts[0]["username"], "Ada");
    assert_eq!(accounts[0]["isAdmin"], true);
}

#[tokio::test]
async fn an_account_removed_during_its_request_is_signed_out() {
    let (app, db, _) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    // Signing in: gone once his password was checked, before the session.
    let gone = "CREATE TRIGGER gone BEFORE INSERT ON sessions
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END";
    sqlx::query(gone).execute(&db).await.unwrap();
    let login = log_in(&app, "bob", PASSWORD).await;
    assert_eq!(login.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(login).await["detail"], "sign in first");

    // Changing his language: gone between the check of his session and the
    // end of the body.
    let body = stream::once(async move {
        let gone = "DELETE FROM users WHERE username = 'bob'";
        sqlx::query(gone).execute(&db).await.unwrap();
        Ok::<_, Infallible>(json!({ "locale": "it" }).to_string())
    });
    let change = request("PATCH", "/api/me", &bob).body(Body::from_stream(body));
    let answer = app.oneshot(change.unwrap()).await.unwrap();
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_account_removed_while_it_adds_a_passkey_is_signed_out() {
    let (app, db, ada) = with_admin(Some(SERVER)).await;
    let bob = signed_in(&app, &db, "bob").await;
    for sql in [
        // Gone once his new passkey was verified, before it is saved.
        "CREATE TRIGGER gone BEFORE INSERT ON passkeys
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END",
        // Gone once her session, due to be renewed, was checked, before her
        // passkey handle is read.
        "UPDATE sessions SET expires_at = unixepoch() + 60 WHERE user_id = 1",
        "CREATE TRIGGER gone_early AFTER UPDATE ON sessions
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    let (saved, ..) = register(&app, &bob, &mut authenticator()).await;
    assert_eq!(saved.status(), StatusCode::UNAUTHORIZED);
    let path = "/api/me/passkeys/challenge";
    let challenge = send(&app, "POST", path, &ada, Value::Null).await;
    assert_eq!(challenge.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_account_removed_while_it_makes_a_key_is_signed_out() {
    let (app, db, ada) = with_admin(None).await;
    let gone = "CREATE TRIGGER gone BEFORE INSERT ON api_keys
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END";
    sqlx::query(gone).execute(&db).await.unwrap();
    let new = json!({ "name": "Claude", "kind": "read" });
    let made = send(&app, "POST", "/api/me/api-keys", &ada, new).await;
    assert_eq!(made.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_last_admin_cannot_be_removed() {
    let (app, db, ada) = with_admin(None).await;
    signed_in(&app, &db, "bob").await;

    let accounts = body_json(send(&app, "GET", "/api/users", &ada, Value::Null).await).await;
    assert_eq!(accounts[1]["username"], "bob");
    assert_eq!(accounts[1]["isAdmin"], false);
    let herself = send(&app, "DELETE", "/api/users/1", &ada, Value::Null).await;
    assert_eq!(herself.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(herself).await["code"], "last_admin");
    let nobody = send(&app, "DELETE", "/api/users/99", &ada, Value::Null).await;
    assert_eq!(nobody.status(), StatusCode::NOT_FOUND);
    // With a second admin, one of them may go.
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE username = 'bob'")
        .execute(&db)
        .await
        .unwrap();
    let removed = send(&app, "DELETE", "/api/users/1", &ada, Value::Null).await;
    assert_eq!(removed.status(), StatusCode::NO_CONTENT);
}

async fn passkey_of(db: &SqlitePool, user_id: i64) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO passkeys (user_id, credential_id, name, credential)
        VALUES (?1, randomblob(16), 'Phone', '{}') RETURNING id",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .unwrap()
}

#[tokio::test]
async fn removing_a_passkey_or_resetting_the_password_shuts_others_out() {
    let (app, db, here) = with_admin(None).await;
    let credentials = json!({ "username": "ada", "password": PASSWORD });
    let login = send(&app, "POST", "/api/auth/login", "", credentials.clone()).await;
    let elsewhere = session_cookie(&login);
    let path = format!("/api/me/passkeys/{}", passkey_of(&db, 1).await);

    let removed = send(&app, "DELETE", &path, &here, Value::Null).await;
    assert_eq!(removed.status(), StatusCode::NO_CONTENT);
    let trips = |cookie| send(&app, "GET", "/api/trips", cookie, Value::Null);
    assert_eq!(trips(&elsewhere).await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(trips(&here).await.status(), StatusCode::OK);

    // A reset is the way back in after a takeover: it removes the passkeys
    // and API keys an intruder may have added, and ends every session.
    passkey_of(&db, 1).await;
    new_key(&app, &here, "change").await;
    let hash = password::hash("a new password".to_owned()).await.unwrap();
    assert_eq!(
        reset::set_password(&db, "ADA", &hash).await.unwrap(),
        Some(1)
    );
    assert_eq!(rows_of(&db, "passkeys", 1).await, 0);
    assert_eq!(rows_of(&db, "api_keys", 1).await, 0);
    assert_eq!(trips(&here).await.status(), StatusCode::UNAUTHORIZED);
}
