use axum::http::{StatusCode, header};
use serde_json::{Value, json};

use super::{SETTINGS, TEST, ada, answer};
use crate::testing::{SECRET_URL, apprise, send};

const DIGEST: &str = "/api/me/notifications/digest";

#[tokio::test]
async fn the_defaults_for_new_trips_are_on_at_first_and_change_alone() {
    let apprise = apprise(200).await;
    let (app, _, ada) = ada(Some(&apprise)).await;
    let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    let read = answer(read, StatusCode::OK).await;
    assert_eq!(
        (&read["newLowAlerts"], &read["weeklyDigest"]),
        (&json!(true), &json!(true))
    );

    // An older web app sends only the URLs: the defaults stay.
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    let off = json!({ "weeklyDigest": false });
    let off = answer(send(&app, "PUT", SETTINGS, &ada, off).await, StatusCode::OK).await;
    assert_eq!(
        (&off["newLowAlerts"], &off["weeklyDigest"], &off["urlsSet"]),
        (&json!(true), &json!(false), &json!(true))
    );
    let urls = json!({ "urls": [SECRET_URL] });
    let saved = answer(
        send(&app, "PUT", SETTINGS, &ada, urls).await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(saved["weeklyDigest"], false);

    let server = send(&app, "GET", "/api/server", &ada, Value::Null).await;
    let server = answer(server, StatusCode::OK).await;
    assert_eq!(server["timeZone"], "UTC");
    let next = server["nextDigestAt"].as_str().unwrap();
    assert!(next.ends_with("T08:00:00Z"), "{next}");
}

#[tokio::test]
async fn the_digest_is_sent_now_under_the_test_limit_and_not_recorded() {
    let apprise = apprise(200).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    let early = send(&app, "POST", DIGEST, &ada, Value::Null).await;
    let early = answer(early, StatusCode::CONFLICT).await;
    assert_eq!(early["code"], "no_notification_urls");
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    let empty = send(&app, "POST", DIGEST, &ada, Value::Null).await;
    let empty = answer(empty, StatusCode::CONFLICT).await;
    assert_eq!(empty["code"], "no_active_trips");
    assert!(apprise.received_requests().await.unwrap().is_empty());

    sqlx::query(
        "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency)
        VALUES (1, 'round_trip', 'MXP', 'FNC', date('now', '+30 days'), date('now', '+60 days'),
            5, 7, 'EUR')",
    )
    .execute(&db)
    .await
    .unwrap();
    let sent = send(&app, "POST", DIGEST, &ada, Value::Null).await;
    let delivered = json!({ "delivered": true, "error": null });
    assert_eq!(answer(sent, StatusCode::OK).await, delivered);
    let requests = apprise.received_requests().await.unwrap();
    let message: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(message["title"], "Your trips this week");
    let body = "MXP → FNC\nNo price yet\nTrip: https://flights.example.com/trips/1";
    assert_eq!(message["body"], body);

    for path in [DIGEST, TEST] {
        let again = send(&app, "POST", path, &ada, Value::Null).await;
        assert_eq!(again.headers()[header::RETRY_AFTER], "30");
        let again = answer(again, StatusCode::TOO_MANY_REQUESTS).await;
        assert_eq!(again["code"], "test_sent_recently");
    }
    let recorded: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM digests")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(recorded, 0);
}
