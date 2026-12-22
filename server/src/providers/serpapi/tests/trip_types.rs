//! One-way trips are searched as such (`type` 2); open jaws are left to the
//! other sources.

use time::macros::date;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{path, query_param},
};

use super::{CALENDAR, FLIGHTS, KEY, provider, values};
use crate::providers::{
    CheckFailure, DatePair, Provider, Query, Source, TripType,
    testing::{madeira, tokyo, travelpayouts},
    tests::{check, engine},
};

fn one_way() -> Query {
    Query {
        trip_type: TripType::OneWay,
        min_stay_days: 0,
        max_stay_days: 0,
        ..madeira()
    }
}

#[tokio::test]
async fn a_one_way_trip_is_searched_one_way() {
    let server = MockServer::start().await;
    let one_way_days = r#"{"search_metadata": {"status": "Success"}, "prices": [
        {"outbound_date": "2027-02-02", "price": 81}, {"outbound_date": "2027-02-04", "price": 64}
    ]}"#;
    let answers = [
        ("google_flights", "2027-02-04", FLIGHTS),
        ("google_flights_calendar", "2027-01-01", one_way_days),
        // Round trip days where one-way days were asked: a changed format.
        ("google_flights_calendar", "2027-03-02", CALENDAR),
    ];
    for (engine, day, body) in answers {
        let date = if engine == "google_flights" {
            "outbound_date"
        } else {
            "date_range_start"
        };
        let search = Mock::given(query_param("type", "2")).and(query_param("engine", engine));
        let search = search.and(query_param(date, day));
        let answer = ResponseTemplate::new(200).set_body_string(body);
        search.respond_with(answer).mount(&server).await;
    }
    let provider = provider(&server.uri());

    let grid = provider.plan(&one_way(), &[]);
    let keys = ["engine", "type", "round_trip_days", "date_range_start"];
    let expected = ["google_flights_calendar", "2", "", "2027-01-01"];
    assert_eq!(values(&grid[0], &keys), expected);
    let key = "serpapi:calendar:MXP:FNC:2027-01-01:2027-03-01:one_way:EUR";
    assert_eq!(grid[0].cache_key, key);
    let days = provider.fetch(&grid[0]).await.unwrap().quotes;
    let found: Vec<_> = days
        .iter()
        .map(|day| (day.price, day.return_date))
        .collect();
    assert_eq!(found, [(8_100, None), (6_400, None)]);
    let changed = provider.fetch(&grid[1]).await.unwrap_err();
    assert_eq!(changed.failure, CheckFailure::BadAnswer);

    let known = [DatePair {
        departure: date!(2027 - 02 - 04),
        back: None,
    }];
    let search = &provider.plan(&one_way(), &known)[0];
    let keys = ["engine", "type", "outbound_date", "return_date"];
    let expected = ["google_flights", "2", "2027-02-04", ""];
    assert_eq!(values(search, &keys), expected);
    let key = "serpapi:flights:BGY,LIN,MXP:FNC:2027-02-04:one_way:EUR";
    assert_eq!(search.cache_key, key);
    let quotes = provider.fetch(search).await.unwrap().quotes;
    assert!(!quotes.is_empty());
    assert!(quotes.iter().all(|quote| quote.return_date.is_none()));
}

#[tokio::test]
async fn an_open_jaw_is_never_searched_on_serpapi() {
    let server = MockServer::start().await;
    let none = ResponseTemplate::new(200).set_body_string(r#"{"success":true,"data":[]}"#);
    let one_way = Mock::given(path("/aviasales/v3/prices_for_dates"));
    one_way.respond_with(none).mount(&server).await;
    let searches = Mock::given(query_param("api_key", KEY));
    let searches = searches.respond_with(ResponseTemplate::new(200)).expect(0);
    searches.mount(&server).await;
    let serpapi = Box::new(provider(&server.uri()));
    let (mut engine, _) = engine(vec![serpapi, travelpayouts(&server.uri())]).await;

    let checked = check(&mut engine, &tokyo()).await;
    let asked: Vec<Source> = checked.report.iter().map(|check| check.source).collect();
    assert_eq!(asked, [Source::Travelpayouts]);
    assert_eq!(checked.calls, 6);
}
