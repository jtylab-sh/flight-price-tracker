use std::collections::HashMap;

use sqlx::SqlitePool;
use time::{Date, macros::date};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, query_param},
};

use super::{
    Ask, CheckFailure, Checked, Engine, Provider, Query, Quote, Source, SourceCheck,
    testing::{SAMPLE, madeira, travelpayouts},
};
use crate::{airports, db, money::Currency};

mod caps;
mod filters;
mod sources;

pub(super) async fn engine(providers: Vec<Box<dyn Provider>>) -> (Engine, SqlitePool) {
    airports::init().unwrap();
    let db = db::connect("sqlite::memory:").await.unwrap();
    (Engine::new(providers, db.clone()), db)
}

/// A check of `query` with the server's default sources, for a trip that
/// knows nothing yet.
pub(super) async fn check(engine: &mut Engine, query: &Query) -> Checked {
    let ask = Ask {
        query,
        chosen: None,
        known: &[],
        last_tried: &HashMap::new(),
        last_skipped: &HashMap::new(),
    };
    engine.check(&ask).await.unwrap()
}

/// A round trip from Malpensa to Madeira.
fn quote(source: Source, out: Date, back: Date, price: i64) -> Quote {
    Quote {
        origin: "MXP".into(),
        destination: "FNC".into(),
        departure_date: out,
        return_date: Some(back),
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price,
        currency: Currency::Eur,
        airline: None,
        other_airlines: Vec::new(),
        flight_number: None,
        stops_out: None,
        stops_back: None,
        duration_out_minutes: None,
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source,
        booking_url: None,
    }
}

fn sample() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_string(SAMPLE)
}

/// Malpensa only: one request per month.
fn from_malpensa() -> Query {
    Query {
        origins: vec!["MXP".into()],
        ..madeira()
    }
}

fn february(query: Query) -> Query {
    Query {
        earliest_departure: date!(2027 - 02 - 01),
        latest_return: date!(2027 - 02 - 28),
        ..query
    }
}

#[tokio::test]
async fn trips_on_the_same_route_share_one_call() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(sample())
        .expect(3)
        .mount(&server)
        .await;
    let (mut engine, _) = engine(vec![travelpayouts(&server.uri())]).await;

    let first = check(&mut engine, &from_malpensa()).await;
    assert_eq!((first.calls, first.cached, first.quotes.len()), (3, 0, 4));
    let answered = SourceCheck::answered(Source::Travelpayouts, 4);
    assert_eq!(first.report, [answered]);
    // Another trip on the route, back by 2 March: two of the same months.
    let shorter = Query {
        latest_return: date!(2027 - 03 - 02),
        ..from_malpensa()
    };
    let second = check(&mut engine, &shorter).await;
    assert_eq!((second.calls, second.cached), (0, 2));
    let returns: Vec<_> = second
        .quotes
        .iter()
        .map(|quote| quote.return_date)
        .collect();
    assert_eq!(returns.len(), 3);
    assert!(
        returns
            .iter()
            .all(|date| *date <= Some(date!(2027 - 03 - 02)))
    );
}

#[tokio::test]
async fn rate_limits_are_retried_and_refusals_are_not() {
    let server = MockServer::start().await;
    let limited = ResponseTemplate::new(429).insert_header("retry-after", "0");
    Mock::given(method("GET"))
        .respond_with(limited)
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(sample())
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    let (mut engine, _) = engine(vec![travelpayouts(&server.uri())]).await;

    let checked = check(&mut engine, &february(from_malpensa())).await;
    assert_eq!((checked.calls, checked.quotes.len()), (2, 2));
    assert_eq!(checked.failure(), None);
    let refused = Query {
        currency: Currency::Usd,
        ..february(from_malpensa())
    };
    let checked = check(&mut engine, &refused).await;
    assert_eq!(checked.failure(), Some(CheckFailure::TokenRefused));
}

#[tokio::test]
async fn a_pair_the_source_refuses_does_not_fail_the_others() {
    let server = MockServer::start().await;
    let unsuccessful = r#"{"success":false}"#;
    let refusals = [
        ("LIN", ResponseTemplate::new(400)),
        (
            "BGY",
            ResponseTemplate::new(200).set_body_string(unsuccessful),
        ),
        ("MXP", sample()),
    ];
    for (origin, answer) in refusals {
        Mock::given(query_param("origin", origin))
            .respond_with(answer)
            .mount(&server)
            .await;
    }
    let (mut engine, _) = engine(vec![travelpayouts(&server.uri())]).await;

    let checked = check(&mut engine, &february(madeira())).await;
    assert_eq!((checked.calls, checked.quotes.len()), (3, 2));
    assert_eq!(checked.failure(), None);
    // When every request is refused, the check fails.
    let linate = Query {
        origins: vec!["LIN".into()],
        ..february(madeira())
    };
    let checked = check(&mut engine, &linate).await;
    assert_eq!(checked.failure(), Some(CheckFailure::BadAnswer));
}

#[tokio::test]
async fn a_route_that_fails_does_not_keep_the_source_from_other_trips() {
    let priceless = r#"{"success":true,"data":{"2027-02-04":{"price":null}}}"#;
    // Three calls each: one per month, and one with its retries.
    for (failure, broken) in [
        (
            CheckFailure::BadAnswer,
            ResponseTemplate::new(200).set_body_string(priceless),
        ),
        (
            CheckFailure::SourceError,
            ResponseTemplate::new(500).insert_header("retry-after", "0"),
        ),
    ] {
        let server = MockServer::start().await;
        for (origin, answer) in [("LIN", broken), ("MXP", sample())] {
            Mock::given(query_param("origin", origin))
                .respond_with(answer)
                .mount(&server)
                .await;
        }
        let (mut engine, _) = engine(vec![travelpayouts(&server.uri())]).await;

        let linate = Query {
            origins: vec!["LIN".into()],
            ..madeira()
        };
        let checked = check(&mut engine, &linate).await;
        assert_eq!((checked.failure(), checked.calls), (Some(failure), 3));
        let another_trip = check(&mut engine, &from_malpensa()).await;
        assert_eq!(another_trip.failure(), None);
        assert_eq!(another_trip.quotes.len(), 4);
        // It answered since: a failure is retried again.
        assert_eq!(check(&mut engine, &linate).await.calls, 3);
    }
}

#[test]
fn long_waits_and_blocks_hold_the_source() {
    use std::time::Duration;

    use super::{Cause, FetchError, pacing::hold_for};
    let limited = |secs| FetchError {
        retry_after: Some(Duration::from_secs(secs)),
        ..FetchError::new(CheckFailure::RateLimited, "429")
    };
    let hours = |hours: u64| Some(Duration::from_secs(hours * 3600));
    assert_eq!(hold_for(&limited(60)), None, "waited for");
    assert_eq!(hold_for(&limited(3600)), hours(1));
    assert_eq!(hold_for(&limited(7 * 86_400)), hours(24), "a day at most");
    let blocked = FetchError::new(CheckFailure::RateLimited, "302").caused(Cause::Blocked);
    assert_eq!(hold_for(&blocked), hours(1));
    let failed = FetchError::new(CheckFailure::SourceError, "500");
    assert_eq!(hold_for(&failed), None);
}
