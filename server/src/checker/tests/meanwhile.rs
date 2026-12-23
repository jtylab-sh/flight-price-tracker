//! What people do while a trip is being checked: the source answers only
//! after it.

use std::{sync::Mutex, time::Duration};

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};
use wiremock::MockServer;

use super::{check_at, checker, checker_at, day, found, new_lows::ada, quote, scalar};
use crate::{
    alerts::{self, Notifier},
    checker::{Checker, save},
    dates, db, mcp,
    providers::{
        Answer, BoxFuture, Capabilities, CheckFailure, DatePair, Engine, FetchError, Provider,
        Query, Request, Source, testing::Fake,
    },
    state::AppState,
    testing::{TempDb, apprise, new_key, send, signed_in},
};

/// A fake source whose first answer waits for what happens meanwhile.
pub(super) struct Slow {
    pub fake: Fake,
    pub meanwhile: Mutex<Option<BoxFuture<'static, ()>>>,
}

impl Provider for Slow {
    fn source(&self) -> Source {
        self.fake.source()
    }

    fn capabilities(&self) -> Capabilities {
        self.fake.capabilities()
    }

    fn plan(&self, query: &Query, promising: &[DatePair]) -> Vec<Request> {
        self.fake.plan(query, promising)
    }

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>> {
        let meanwhile = self.meanwhile.lock().unwrap().take();
        Box::pin(async move {
            if let Some(meanwhile) = meanwhile {
                meanwhile.await;
            }
            self.fake.fetch(request).await
        })
    }
}

/// Malpensa to Madeira at 142, or a failure that is not tried again.
pub(super) fn source(answers: bool) -> Fake {
    if answers {
        let found = vec![quote(31, 37, 14_200, dates::now())];
        Fake::answering(Source::Travelpayouts, found)
    } else {
        Fake::failing(Source::Travelpayouts, CheckFailure::BadAnswer, None)
    }
}

/// Checks the trip that is due while `meanwhile` happens.
pub(super) async fn check(
    db: &SqlitePool,
    notifier: Notifier,
    fake: Fake,
    meanwhile: impl Future<Output = ()> + Send + 'static,
) {
    let state = AppState::new(db.clone(), None).with_notifier(notifier);
    let slow = Slow {
        fake,
        meanwhile: Mutex::new(Some(Box::pin(meanwhile))),
    };
    let engine = Engine::new(vec![Box::new(slow)], db.clone());
    let mut checker = Checker::new(engine, &state);
    assert_eq!(checker.step().await, Duration::ZERO);
}

#[tokio::test]
async fn a_trip_deleted_during_its_check_leaves_nothing_to_the_next_one() {
    for answers in [true, false] {
        let (app, db, ada, notifier) = ada(&MockServer::start().await).await;
        let bob = signed_in(&app, &db, "bob").await;
        let new_york = json!({
            "origins": ["FCO"], "destinations": ["JFK"],
            "earliestDeparture": day(30), "latestReturn": day(45),
            "minStayDays": 5, "maxStayDays": 7,
        });
        let replaced = async move {
            let deleted = send(&app, "DELETE", "/api/trips/1", &ada, Value::Null).await;
            assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
            let created = send(&app, "POST", "/api/trips", &bob, new_york).await;
            assert_eq!(created.status(), StatusCode::CREATED);
        };
        check(&db, notifier, source(answers), replaced).await;

        let bobs = "SELECT COUNT(*) FROM trips WHERE origins = 'FCO' AND last_checked_at IS NULL
            AND lowest_price IS NULL AND failures = 0 AND next_check_at <= unixepoch()";
        assert_eq!(scalar(&db, bobs).await, 1, "answers: {answers}");
        for kept in [
            "SELECT COUNT(*) FROM trip_options",
            "SELECT COUNT(*) FROM price_history",
            "SELECT COUNT(*) FROM trip_sources",
            "SELECT COUNT(*) FROM alerts",
        ] {
            assert_eq!(scalar(&db, kept).await, 0, "{kept}, answers: {answers}");
        }
    }
}

#[tokio::test]
async fn an_interval_changed_during_a_check_plans_the_next_one() {
    for answers in [true, false] {
        let (app, db, ada, notifier) = ada(&MockServer::start().await).await;
        // Daily, and failed so often that a retry waits the whole interval.
        sqlx::query("UPDATE trips SET check_interval_minutes = 1440, failures = 9")
            .execute(&db)
            .await
            .unwrap();
        let hourly = async move {
            let changes = json!({ "checkIntervalMinutes": 60 });
            let changed = send(&app, "PATCH", "/api/trips/1", &ada, changes).await;
            assert_eq!(changed.status(), StatusCode::OK);
        };
        check(&db, notifier, source(answers), hourly).await;

        let wait = scalar(&db, "SELECT next_check_at - last_checked_at FROM trips").await;
        assert!((3600..=3780).contains(&wait), "{wait}, answers: {answers}");
    }
}

#[tokio::test]
async fn a_change_by_an_agent_during_a_check_counts() {
    for (changes, expected) in [
        (
            json!({ "checkIntervalMinutes": 60 }),
            "SELECT next_check_at - last_checked_at BETWEEN 3600 AND 3780 FROM trips",
        ),
        // Another search: what the check found is dropped, and it is due.
        (
            json!({ "maxStayDays": 6 }),
            "SELECT last_checked_at IS NULL AND lowest_price IS NULL
                AND next_check_at <= unixepoch() FROM trips",
        ),
    ] {
        let (app, db, ada, notifier) = ada(&MockServer::start().await).await;
        let key = new_key(&app, &ada, "change").await;
        let change = async move {
            let arguments = json!({ "tripId": 1, "changes": changes });
            mcp::tests::call(&app, &key, "change_trip", arguments).await;
        };
        check(&db, notifier, source(true), change).await;
        assert_eq!(scalar(&db, expected).await, 1, "{expected}");
    }
}

#[tokio::test]
async fn a_check_of_a_search_that_changed_meanwhile_is_dropped() {
    let (_, db) = checker(Box::new(source(true))).await;
    let trip = save::next_due(&db).await.unwrap().unwrap();
    sqlx::query("UPDATE trips SET search_revision = search_revision + 1")
        .execute(&db)
        .await
        .unwrap();

    let saved = save::quotes(&db, &trip, &found(&[]), &check_at(day(0), 0)).await;
    assert_eq!(saved.unwrap(), None);
    assert_eq!(
        scalar(
            &db,
            "SELECT COUNT(*) FROM trips WHERE last_checked_at IS NULL"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn an_alert_goes_out_by_itself_once_its_check_is_saved() {
    let apprise = apprise(200).await;
    let (_, db, _, notifier) = ada(&apprise).await;
    let state = AppState::new(db.clone(), None).with_notifier(notifier);
    let (_stop, stopped) = watch::channel(false);
    let sender = alerts::spawn(state.notifier.clone().unwrap(), &state, stopped);
    // It finds nothing to send, and sleeps until a check wakes it.
    sleep(Duration::from_millis(100)).await;
    let engine = Engine::new(vec![Box::new(source(true))], db.clone());
    assert_eq!(Checker::new(engine, &state).step().await, Duration::ZERO);

    let sent = async {
        while scalar(&db, "SELECT COUNT(*) FROM alerts WHERE sent_at > 0").await == 0 {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(5), sent).await.unwrap();
    sender.abort();
}

/// Runs `save` while another connection holds the write lock, which lets
/// go only after changing something.
async fn behind_a_write<T>(db: &SqlitePool, save: impl Future<Output = T>) -> T {
    let mut write = db::begin_write(db).await.unwrap();
    let change = "UPDATE users SET locale = 'it'";
    sqlx::query(change).execute(&mut *write).await.unwrap();
    let finish = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        write.commit().await.unwrap();
    };
    tokio::join!(save, finish).0
}

#[tokio::test]
async fn a_check_is_saved_after_a_write_it_has_to_wait_for() {
    let file = TempDb::new("saves");
    let (_, db) = checker_at(&file.url(), Box::new(source(true))).await;
    let trip = save::next_due(&db).await.unwrap().unwrap();
    let now = dates::now();
    let checked = found(&[quote(31, 37, 14_200, now)]);

    let failed = save::failure(&db, &trip, &checked, CheckFailure::BadAnswer, now, 60);
    behind_a_write(&db, failed).await.unwrap();
    assert_eq!(scalar(&db, "SELECT failures FROM trips").await, 1);
    let check = check_at(day(0), now);
    let saved = save::quotes(&db, &trip, &checked, &check);
    assert!(behind_a_write(&db, saved).await.unwrap().is_some());
}
