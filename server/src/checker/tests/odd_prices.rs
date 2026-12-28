//! A source's mistake: a price no flight can have.

use std::time::Duration;

use serde_json::json;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::{
    answer,
    new_lows::{ada, recorded},
};
use crate::{
    checker::Checker,
    dates,
    providers::{Engine, testing::travelpayouts},
    state::AppState,
    testing::{run, scalar},
};

#[tokio::test]
async fn an_absurd_price_neither_alerts_nor_hides_the_next_real_low() {
    let source = MockServer::start().await;
    let (_, db, _, notifier) = ada(&MockServer::start().await).await;
    let state = AppState::new(db.clone(), None).with_notifier(notifier);
    let engine = Engine::new(vec![travelpayouts(&source.uri())], db.clone());
    let mut checker = Checker::new(engine, &state);

    for price in [120.0, 0.01, 110.0] {
        let mut body = answer(dates::today());
        body["data"]["b"]["price"] = json!(price);
        source.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&source)
            .await;
        for sql in [
            "DELETE FROM price_cache",
            "UPDATE trips SET next_check_at = 0",
        ] {
            run(&db, sql).await;
        }
        assert_eq!(checker.step().await, Duration::ZERO);
        // Delivered, so a later alert does not replace it.
        run(&db, "UPDATE alerts SET sent_at = 1 WHERE sent_at IS NULL").await;
    }

    let expected = [
        ("first_price".to_owned(), 12_000, None),
        ("new_low".to_owned(), 11_000, Some(12_000)),
    ];
    assert_eq!(recorded(&db).await, expected);
    let lowest = "SELECT lowest_price FROM trips";
    assert_eq!(scalar(&db, lowest).await, 11_000);
}
