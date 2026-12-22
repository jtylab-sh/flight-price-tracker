use time::macros::date;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, query_param},
};

use super::{
    CheckFailure, Engine, Query,
    testing::{SAMPLE, madeira, travelpayouts},
};
use crate::{airports, db};

async fn engine(server: &MockServer) -> Engine {
    airports::init().unwrap();
    let db = db::connect("sqlite::memory:").await.unwrap();
    Engine::new(travelpayouts(&server.uri()), db)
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

#[tokio::test]
async fn trips_on_the_same_route_share_one_call() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(sample())
        .expect(3)
        .mount(&server)
        .await;
    let mut engine = engine(&server).await;

    let first = engine.quotes(&from_malpensa()).await.unwrap();
    assert_eq!((first.calls, first.cached, first.quotes.len()), (3, 0, 4));
    // Another trip on the route, back by 2 March: two of the same months.
    let shorter = Query {
        latest_return: date!(2027 - 03 - 02),
        ..from_malpensa()
    };
    let second = engine.quotes(&shorter).await.unwrap();
    assert_eq!((second.calls, second.cached), (0, 2));
    let returns: Vec<_> = second
        .quotes
        .iter()
        .map(|quote| quote.return_date)
        .collect();
    assert_eq!(returns.len(), 3);
    assert!(returns.iter().all(|date| *date <= date!(2027 - 03 - 02)));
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
    let mut engine = engine(&server).await;
    let february = Query {
        earliest_departure: date!(2027 - 02 - 01),
        latest_return: date!(2027 - 02 - 28),
        ..from_malpensa()
    };

    let fetched = engine.quotes(&february).await.unwrap();
    assert_eq!((fetched.calls, fetched.quotes.len()), (2, 2));
    let refused = Query {
        currency: crate::money::Currency::Usd,
        ..february
    };
    let error = engine.quotes(&refused).await.unwrap_err();
    assert_eq!(error.failure(), CheckFailure::TokenRefused);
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
    let mut engine = engine(&server).await;
    let february = Query {
        earliest_departure: date!(2027 - 02 - 01),
        latest_return: date!(2027 - 02 - 28),
        ..madeira()
    };

    let fetched = engine.quotes(&february).await.unwrap();
    assert_eq!((fetched.calls, fetched.quotes.len()), (3, 2));
    // When every request is refused, the check fails.
    let linate = Query {
        origins: vec!["LIN".into()],
        ..february
    };
    let error = engine.quotes(&linate).await.unwrap_err();
    assert_eq!(error.failure(), CheckFailure::BadAnswer);
}
