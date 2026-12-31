//! The trip's filters go with each search, its party with flight searches;
//! prices come back per person.

use std::time::Duration;

use time::macros::date;
use url::Url;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, query_param},
};

use super::{CALENDAR, FLIGHTS, KEY, answer, provider, values};
use crate::{
    dates,
    money::Currency,
    providers::{
        Filters, Provider, Query, SkipReason, Source, SourceCheck, SourceOutcome, Weekday,
        Weekdays,
        serpapi::{Serpapi, capabilities},
        testing::{madeira, pair},
        tests::{check, engine},
        usage,
    },
    testing::away_from_midnight,
};

/// One stop at most, 10 hours at most, no Ryanair or Wizz Air, for two.
fn filtered() -> Query {
    let filters = Filters {
        max_stops: Some(1),
        max_travel_minutes: Some(600),
        blocked_airlines: vec!["FR".into(), "W4".into()],
        ..Filters::default()
    };
    Query {
        filters,
        passengers: 2,
        ..madeira()
    }
}

fn any_time() -> Query {
    let mut query = filtered();
    query.filters.max_travel_minutes = None;
    query
}

/// Madeira, leaving on Friday and back on `back`.
fn from_friday(back: Weekday) -> Query {
    let filters = Filters {
        departure_weekdays: Weekdays::of(&[Weekday::Friday]),
        return_weekdays: Weekdays::of(&[back]),
        ..Filters::default()
    };
    Query {
        filters,
        ..madeira()
    }
}

/// Madeira, 5 hours each way at most.
fn short() -> Query {
    let filters = Filters {
        max_travel_minutes: Some(300),
        ..Filters::default()
    };
    Query {
        filters,
        ..madeira()
    }
}

const NARROWING: [&str; 4] = ["stops", "max_duration", "exclude_airlines", "adults"];

#[test]
fn searches_carry_the_filters_and_flight_searches_the_party() {
    let provider = provider("http://localhost/");
    let known = [pair(date!(2027 - 02 - 04), date!(2027 - 02 - 11))];
    let search = &provider.plan(&filtered(), &known)[0];
    assert_eq!(values(search, &NARROWING), ["2", "600", "FR,W4", "2"]);
    let key = "serpapi:flights:BGY,LIN,MXP:FNC:2027-02-04:2027-02-11:EUR\
        :stops=2:max_duration=600:exclude_airlines=FR,W4:adults=2";
    assert_eq!(search.cache_key, key);
    assert!(!search.dates_only);
    // The calendar takes no travel time, and nothing says it prices a party.
    let grid = provider.plan(&any_time(), &[]);
    assert_eq!(values(&grid[0], &NARROWING), ["2", "", "FR,W4", ""]);
    assert!(grid.iter().all(|request| !request.dates_only));
    // With a travel time, one slice only chooses the dates.
    let choosing = provider.plan(&filtered(), &[]);
    assert_eq!(choosing.len(), 1);
    assert!(choosing[0].dates_only);
    // Without filters the keys stay as they were.
    let plain = &provider.plan(&madeira(), &known)[0];
    assert!(plain.cache_key.ends_with(":EUR"));
}

#[test]
fn the_calendar_stay_lands_on_the_trip_weekdays() {
    let provider = provider("http://localhost/");
    // Friday to Wednesday is 5 days, not the middle 6.
    let grid = provider.plan(&from_friday(Weekday::Wednesday), &[]);
    assert_eq!(values(&grid[0], &["round_trip_days"]), ["5"]);
    // Friday to Sunday: no stay of 5 to 7 days fits, nothing is asked.
    assert!(provider.plan(&from_friday(Weekday::Sunday), &[]).is_empty());
}

#[tokio::test]
async fn no_dates_that_fit_ask_no_source() {
    let server = MockServer::start().await;
    let (mut engine, _) = engine(vec![Box::new(provider(&server.uri()))]).await;
    let checked = check(&mut engine, &from_friday(Weekday::Sunday)).await;
    let skipped = SourceCheck::skipped(Source::Serpapi, SkipReason::NoDates);
    assert_eq!(checked.failure(), None);
    assert_eq!((checked.report, checked.calls), (vec![skipped], 0));
}

#[tokio::test]
async fn with_a_travel_time_the_calendar_chooses_and_flight_searches_price() {
    let server = MockServer::start().await;
    for (engine, body) in [
        ("google_flights_calendar", CALENDAR),
        ("google_flights", FLIGHTS),
    ] {
        let answer = ResponseTemplate::new(200).set_body_string(body);
        let search = Mock::given(query_param("engine", engine)).respond_with(answer);
        search.mount(&server).await;
    }
    let (mut engine, _) = engine(vec![Box::new(provider(&server.uri()))]).await;

    let checked = check(&mut engine, &short()).await;
    // One calendar search, then the two cheapest of its days.
    assert_eq!(checked.calls, 3);
    let dates: Vec<_> = checked.quotes.iter().map(|quote| quote.dates()).collect();
    assert_eq!(dates, [pair(date!(2027 - 02 - 04), date!(2027 - 02 - 10))]);
    assert_eq!(checked.quotes[0].airline.as_deref(), Some("FR"));
    // Bergamo and Linate take more than 5 hours.
    let report = SourceCheck {
        prices: 1,
        left_out: 2,
        ..SourceCheck::answered(Source::Serpapi, 0)
    };
    assert_eq!(checked.report, [report]);
}

#[tokio::test]
async fn the_calendar_is_not_spent_on_dates_that_cannot_be_priced() {
    away_from_midnight(async || {
        let server = MockServer::start().await;
        let calendar = ResponseTemplate::new(200).set_body_string(CALENDAR);
        let never = Mock::given(method("GET")).respond_with(calendar).expect(0);
        never.mount(&server).await;
        // Two searches a month: never the three the path needs.
        let url = Url::parse(&server.uri()).unwrap();
        let day = Duration::from_secs(24 * 3600);
        let capped = Serpapi::new(KEY, &url, capabilities(2, day)).unwrap();
        let (mut engine, db) = engine(vec![Box::new(capped)]).await;

        let checked = check(&mut engine, &short()).await;
        assert_eq!(checked.calls, 0);
        assert_eq!(checked.report[0].outcome, SourceOutcome::Skipped);
        let used = usage::used(&db, dates::today()).await.unwrap();
        assert_eq!(used[&Source::Serpapi], usage::Used::default(), "given back");
    })
    .await;
}

#[tokio::test]
async fn prices_for_a_party_are_divided_per_person_and_rounded_up() {
    let server = MockServer::start().await;
    let answer = ResponseTemplate::new(200).set_body_string(FLIGHTS);
    Mock::given(method("GET"))
        .respond_with(answer)
        .mount(&server)
        .await;
    let provider = provider(&server.uri());
    let known = [pair(date!(2027 - 02 - 04), date!(2027 - 02 - 11))];
    let three = Query {
        passengers: 3,
        ..filtered()
    };
    let search = &provider.plan(&three, &known)[0];
    let quotes = provider.fetch(search).await.unwrap().quotes;
    // 131 for three is 43.67 each, never 43.66.
    assert_eq!(quotes[0].price, 4_367);
    assert!(provider.vouches());
}

#[test]
fn every_flight_of_a_result_names_its_airline() {
    let body = r#"{"search_metadata": {"status": "Success"}, "best_flights": [{
        "price": 200,
        "flights": [
            {"departure_airport": {"id": "MXP", "time": "2027-02-04 06:00"},
             "arrival_airport": {"id": "LIS", "time": "2027-02-04 08:00"},
             "flight_number": "TP 827"},
            {"departure_airport": {"id": "LIS", "time": "2027-02-04 10:00"},
             "arrival_airport": {"id": "FNC", "time": "2027-02-04 12:00"},
             "flight_number": "u2 1234"}
        ]}]}"#;
    let asked = "http://localhost/?engine=google_flights&return_date=2027-02-11";
    let url = Url::parse(asked).unwrap();
    let quotes = answer::quotes(body.as_bytes(), &url, Currency::Eur, (0, 0)).unwrap();
    assert_eq!(quotes[0].other_airlines, ["U2"]);
    let no_easyjet = Filters {
        blocked_airlines: vec!["U2".into()],
        ..Filters::default()
    };
    assert!(!no_easyjet.passes(&quotes[0], true));

    // Text that is no airline or flight number is not kept, however long.
    let odd = body.replace("TP", &"T".repeat(1500)).replace("u2", "<i>");
    let odd = answer::quotes(odd.as_bytes(), &url, Currency::Eur, (0, 0)).unwrap();
    assert_eq!((&odd[0].airline, &odd[0].flight_number), (&None, &None));
    assert!(odd[0].other_airlines.is_empty());
}
