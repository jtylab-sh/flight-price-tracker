//! How often one account makes Explore ask Travelpayouts.

use axum::http::StatusCode;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::http::{ada, get, malpensa, next_month, retry_after};
use crate::{
    dates,
    testing::{body_json, signed_in},
};

/// As many as a search takes.
const ORIGINS: &str = "MXP,BGY,FCO,CIA,NAP,VCE,BLQ,PSA,FLR,TRN,GOA,CAG";

#[tokio::test]
async fn an_account_asks_the_source_for_a_year_of_months_an_hour_at_most() {
    let server = MockServer::start().await;
    let (month, body) = next_month();
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(12 * 12 + 1)
        .mount(&server)
        .await;
    let (app, db, cookie) = ada(Some(&server)).await;
    let mut asked = dates::today();
    for _ in 0..12 {
        let month = &asked.to_string()[..7];
        let year = format!("origins={ORIGINS}&month={month}&minStayDays=5&maxStayDays=7");
        let answer = get(&app, &year, &cookie).await;
        assert_eq!(answer.status(), StatusCode::OK, "{month}");
        asked = dates::next_month(asked).unwrap();
    }

    let linate = format!("origins=LIN&month={month}&minStayDays=5&maxStayDays=7");
    let used = get(&app, &linate, &cookie).await;
    assert_eq!(used.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = retry_after(&used).unwrap().parse().unwrap();
    assert!((3500..=3600).contains(&wait), "{wait}");
    assert_eq!(body_json(used).await["code"], "explore_calls_used");
    // What is cached still answers, and another account has its own calls.
    let cached = get(&app, &malpensa(&month), &cookie).await;
    assert_eq!(cached.status(), StatusCode::OK);
    let bob = signed_in(&app, &db, "bob").await;
    assert_eq!(get(&app, &linate, &bob).await.status(), StatusCode::OK);
}
