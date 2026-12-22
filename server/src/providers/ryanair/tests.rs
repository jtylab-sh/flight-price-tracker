use std::collections::HashMap;

use sqlx::SqlitePool;
use time::macros::date;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

use super::*;
use crate::providers::{
    Ask, Cause, CheckFailure, SkipReason, SourceCheck, TripType,
    testing::{madeira, ryanair},
    tests::{check, engine},
};

/// Malpensa to Madeira and back, February 2027, first fortnight (captured
/// 2026-12-22).
const MXP_FNC: &str = include_str!("../../../tests/fixtures/ryanair/mxp-fnc-2027-02.json");
const FNC_MXP: &str = include_str!("../../../tests/fixtures/ryanair/fnc-mxp-2027-02.json");
/// Bergamo to Madeira, a route Ryanair does not fly: every day unavailable.
const NOT_FLOWN: &str = include_str!("../../../tests/fixtures/ryanair/bgy-fnc-2027-02.json");

/// Makes every cached answer `secs` older.
async fn age(db: &SqlitePool, secs: i64) {
    let earlier = "UPDATE price_cache SET fetched_at = fetched_at - ?1";
    sqlx::query(earlier).bind(secs).execute(db).await.unwrap();
}

fn route(from: &str, to: &str) -> (String, String) {
    (from.to_owned(), to.to_owned())
}

/// From Malpensa or Bergamo, in the first fortnight of February.
fn february() -> Query {
    Query {
        origins: vec!["MXP".into(), "BGY".into()],
        earliest_departure: date!(2027 - 02 - 01),
        latest_return: date!(2027 - 02 - 14),
        ..madeira()
    }
}

#[test]
fn each_route_is_asked_both_ways_for_every_month() {
    let provider = Ryanair::new(&Url::parse("https://services-api.ryanair.com").unwrap()).unwrap();
    let requests = provider.plan(&madeira(), &[]);

    // Three airports, three months out and three back.
    assert_eq!(requests.len(), 18);
    let first = &requests[0];
    let expected = "https://services-api.ryanair.com/farfnd/v4/oneWayFares/MXP/FNC/\
        cheapestPerDay?outboundMonthOfDate=2027-01-01&currency=EUR";
    assert_eq!(first.url.as_str(), expected);
    assert_eq!(
        first.cache_key,
        "ryanair:cheapest_per_day:MXP:FNC:2027-01-01:EUR"
    );
    // Every way out first, then every way back.
    let back = "/farfnd/v4/oneWayFares/FNC/MXP/cheapestPerDay";
    assert_eq!(requests[9].url.path(), back);
    assert_eq!(super::route(&requests[9].url), Some(route("FNC", "MXP")));
}

#[test]
fn fares_are_read_in_the_asked_currency_only() {
    let body = MXP_FNC.as_bytes();
    let legs = answer::legs(body, route("MXP", "FNC"), Currency::Eur, 7).unwrap();
    let days: Vec<_> = legs.iter().map(|leg| (leg.date, leg.price)).collect();
    let expected = [
        (date!(2027 - 02 - 02), 11_699),
        (date!(2027 - 02 - 04), 8_032),
        (date!(2027 - 02 - 09), 8_132),
        (date!(2027 - 02 - 11), 14_099),
    ];
    assert_eq!(days, expected);
    assert_eq!(legs[0].expires_at, 7 + 24 * 3600);
    // 19:05 to 22:15 on the clocks of Milan and Madeira.
    assert_eq!(legs[1].clock_minutes, Some(190));
    // Ryanair answers euros for a currency it does not sell in: no data.
    let dollars = answer::legs(body, route("MXP", "FNC"), Currency::Usd, 7);
    assert_eq!(dollars.unwrap_err().cause, Cause::Currency);
    let none = answer::legs(NOT_FLOWN.as_bytes(), route("BGY", "FNC"), Currency::Eur, 7);
    assert!(none.unwrap().is_empty());
}

#[tokio::test]
async fn fares_pair_into_round_trips_and_a_route_not_flown_is_no_data() {
    let server = MockServer::start().await;
    for (route, body) in [("MXP/FNC", MXP_FNC), ("FNC/MXP", FNC_MXP)] {
        let path = path(format!("/farfnd/v4/oneWayFares/{route}/cheapestPerDay"));
        let answer = ResponseTemplate::new(200).set_body_string(body);
        Mock::given(path).respond_with(answer).mount(&server).await;
    }
    let not_flown = ResponseTemplate::new(200).set_body_string(NOT_FLOWN);
    let other = Mock::given(method("GET")).respond_with(not_flown);
    other.with_priority(10).mount(&server).await;
    let (mut engine, db) = engine(vec![ryanair(&server.uri())]).await;

    let checked = check(&mut engine, &february()).await;
    let mut report = SourceCheck::answered(Source::Ryanair, 2);
    (report.fares_out, report.fares_back) = (3, 2); // out 2, 4, 9; back 9, 11
    assert_eq!(checked.report, [report]);
    assert_eq!(checked.calls, 4);
    // Two days on, the fares are asked again; the route without any is
    // not, for a week.
    let days_later = |days: i64| age(&db, days * 24 * 3600);
    days_later(2).await;
    assert_eq!(check(&mut engine, &february()).await.calls, 2);
    days_later(6).await;
    assert_eq!(check(&mut engine, &february()).await.calls, 4);
    let checked = check(&mut engine, &february()).await;
    assert_eq!(checked.calls, 0);
    let found: Vec<_> = checked
        .quotes
        .iter()
        .map(|quote| (quote.departure_date, quote.return_date, quote.price))
        .collect();
    // Out on the 4th, back on the 11th at 51.31 rather than the 9th at 99.99.
    let expected = [
        (
            date!(2027 - 02 - 02),
            Some(date!(2027 - 02 - 09)),
            11_699 + 9_999,
        ),
        (
            date!(2027 - 02 - 04),
            Some(date!(2027 - 02 - 11)),
            8_032 + 5_131,
        ),
    ];
    assert_eq!(found, expected);
    let quote = &checked.quotes[1];
    assert_eq!(
        (quote.source, quote.airline.as_deref()),
        (Source::Ryanair, Some("FR"))
    );
    let link = quote.booking_url.as_deref().unwrap();
    let dates = link.contains("dateOut=2027-02-04") && link.contains("dateIn=2027-02-11");
    assert!(link.starts_with(BOOKING_PAGE) && dates, "{link}");
}

#[tokio::test]
async fn a_one_way_fare_is_booked_one_way() {
    let server = MockServer::start().await;
    let route = path("/farfnd/v4/oneWayFares/MXP/FNC/cheapestPerDay");
    let answer = ResponseTemplate::new(200).set_body_string(MXP_FNC);
    Mock::given(route).respond_with(answer).mount(&server).await;
    let not_flown = ResponseTemplate::new(200).set_body_string(NOT_FLOWN);
    let other = Mock::given(method("GET")).respond_with(not_flown);
    other.with_priority(10).mount(&server).await;
    let (mut engine, _) = engine(vec![ryanair(&server.uri())]).await;
    let one_way = Query {
        trip_type: TripType::OneWay,
        min_stay_days: 0,
        max_stay_days: 0,
        ..february()
    };

    // Out from Malpensa and from Bergamo, and no way back asked.
    let checked = check(&mut engine, &one_way).await;
    assert_eq!((checked.calls, checked.quotes.len()), (2, 4));
    let link = checked.quotes[0].booking_url.as_deref().unwrap();
    let one_way = link.contains("isReturn=false") && !link.contains("dateIn");
    assert!(link.starts_with(BOOKING_PAGE) && one_way, "{link}");
}

#[tokio::test]
async fn a_currency_ryanair_lacks_is_no_data_and_not_asked_again() {
    let server = MockServer::start().await;
    let euros = ResponseTemplate::new(200).set_body_string(MXP_FNC);
    Mock::given(method("GET"))
        .respond_with(euros)
        .mount(&server)
        .await;
    let (mut engine, _) = engine(vec![ryanair(&server.uri())]).await;
    let dollars = Query {
        currency: Currency::Usd,
        ..february()
    };

    let checked = check(&mut engine, &dollars).await;
    let skipped = SourceCheck::skipped(Source::Ryanair, SkipReason::Currency);
    assert_eq!(checked.report, std::slice::from_ref(&skipped));
    assert_eq!((checked.calls, checked.failure()), (1, None));
    // The trip's next check remembers it: no request.
    let last_skipped = HashMap::from([(Source::Ryanair, SkipReason::Currency)]);
    let ask = Ask {
        query: &dollars,
        chosen: None,
        known: &[],
        last_tried: &HashMap::new(),
        last_skipped: &last_skipped,
    };
    let again = engine.check(&ask).await.unwrap();
    assert_eq!((again.report, again.calls), (vec![skipped], 0));
}

#[tokio::test]
async fn a_refusal_a_redirect_or_a_page_holds_ryanair_at_the_first_call() {
    let page = ResponseTemplate::new(200).set_body_string("<html>Access denied</html>");
    let moved = ResponseTemplate::new(302).insert_header("location", "https://example.invalid/");
    for answer in [ResponseTemplate::new(403), moved, page] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(answer)
            .mount(&server)
            .await;
        let (mut engine, _) = engine(vec![ryanair(&server.uri())]).await;

        let checked = check(&mut engine, &february()).await;
        assert_eq!(checked.calls, 1);
        let report = &checked.report[0];
        assert_eq!(report.failure, Some(CheckFailure::RateLimited));
        assert!(report.hold.is_some());
        // Held for the whole server: the next check sends nothing.
        let again = check(&mut engine, &february()).await;
        assert_eq!((again.calls, again.report[0].hold.is_some()), (0, true));
    }
}

#[tokio::test]
async fn a_month_without_fares_on_a_route_with_fares_is_asked_again_next_day() {
    let server = MockServer::start().await;
    for (route, body) in [("MXP/FNC", MXP_FNC), ("FNC/MXP", FNC_MXP)] {
        let path = path(format!("/farfnd/v4/oneWayFares/{route}/cheapestPerDay"));
        let in_february = query_param("outboundMonthOfDate", "2027-02-01");
        let answer = ResponseTemplate::new(200).set_body_string(body);
        let mock = Mock::given(path).and(in_february).respond_with(answer);
        mock.mount(&server).await;
    }
    // March is not on sale yet: every day unavailable.
    let not_on_sale = ResponseTemplate::new(200).set_body_string(NOT_FLOWN);
    let other = Mock::given(method("GET")).respond_with(not_on_sale);
    other.with_priority(10).mount(&server).await;
    let (mut engine, db) = engine(vec![ryanair(&server.uri())]).await;
    let into_march = Query {
        origins: vec!["MXP".into()],
        latest_return: date!(2027 - 03 - 14),
        ..february()
    };

    // February and March, out and back.
    assert_eq!(check(&mut engine, &into_march).await.calls, 4);
    age(&db, 2 * 3600).await;
    assert_eq!(check(&mut engine, &into_march).await.calls, 2);
    // A day on, March is asked again in case it went on sale.
    age(&db, 23 * 3600).await;
    assert_eq!(check(&mut engine, &into_march).await.calls, 4);
}
