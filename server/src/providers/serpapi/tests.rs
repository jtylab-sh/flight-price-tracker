//! SerpApi was never called: the answers are written from the examples in
//! its documentation (Google Flights and Google Flights Calendar engines).

mod filters;
mod trip_types;

use time::{Date, macros::date};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, query_param},
};

use super::*;
use crate::providers::{
    CheckFailure, SourceCheck,
    testing::madeira,
    tests::{check, engine},
    usage,
};

const FLIGHTS: &str = include_str!("../../../tests/fixtures/serpapi/flights.json");
const CALENDAR: &str = include_str!("../../../tests/fixtures/serpapi/calendar.json");
const NO_RESULTS: &str = include_str!("../../../tests/fixtures/serpapi/no-results.json");
/// Not a real key.
const KEY: &str = "test-key";

fn provider(base_url: &str) -> Serpapi {
    let capabilities = capabilities(250, Duration::from_secs(24 * 3600));
    Serpapi::new(KEY, &Url::parse(base_url).unwrap(), capabilities).unwrap()
}

fn pair(departure: Date, back: Date) -> DatePair {
    DatePair {
        departure,
        back: Some(back),
    }
}

/// The values of these query parameters of a request.
fn values(request: &Request, keys: &[&str]) -> Vec<String> {
    let value = |key: &str| {
        let pairs = request.url.query_pairs();
        let found = pairs.into_owned().find(|(name, _)| name == key);
        found.map(|(_, value)| value).unwrap_or_default()
    };
    keys.iter().copied().map(value).collect()
}

#[test]
fn the_madeira_trip_spends_two_searches_first_then_three_per_check() {
    let provider = provider("http://localhost/");

    // Nothing known yet: a coarse calendar, Malpensa to Madeira for 6 days.
    let grid = provider.plan(&madeira(), &[]);
    let ranges: Vec<_> = grid
        .iter()
        .map(|request| values(request, &["date_range_start", "date_range_end"]))
        .collect();
    assert_eq!(
        ranges,
        [["2027-01-01", "2027-03-01"], ["2027-03-02", "2027-03-22"]]
    );
    let keys = ["engine", "departure_id", "arrival_id", "round_trip_days"];
    let expected = ["google_flights_calendar", "MXP", "FNC", "6"];
    assert_eq!(values(&grid[0], &keys), expected);

    // Round trips known: the three cheapest dates, every airport at once.
    let known = [
        pair(date!(2027 - 02 - 04), date!(2027 - 02 - 11)),
        pair(date!(2027 - 02 - 09), date!(2027 - 02 - 16)),
        pair(date!(2027 - 01 - 12), date!(2027 - 01 - 18)),
        pair(date!(2027 - 03 - 02), date!(2027 - 03 - 09)),
    ];
    let searches = provider.plan(&madeira(), &known);
    assert_eq!(searches.len(), plan::SEARCHES_PER_CHECK as usize);
    let keys = [
        "engine",
        "departure_id",
        "arrival_id",
        "outbound_date",
        "return_date",
    ];
    let expected = [
        "google_flights",
        "BGY,LIN,MXP",
        "FNC",
        "2027-02-04",
        "2027-02-11",
    ];
    assert_eq!(values(&searches[0], &keys), expected);
    assert_eq!(
        searches[0].cache_key,
        "serpapi:flights:BGY,LIN,MXP:FNC:2027-02-04:2027-02-11:EUR"
    );
    // The key is added when a search is sent, never kept with it.
    let all = || searches.iter().chain(&grid);
    assert!(all().all(|request| !request.url.as_str().contains(KEY)));
    assert!(all().all(|request| !request.cache_key.contains(KEY)));
}

#[tokio::test]
async fn answers_are_read_and_the_key_is_sent_with_each_search() {
    let server = MockServer::start().await;
    let answers = [
        ("google_flights", FLIGHTS),
        ("google_flights_calendar", CALENDAR),
    ];
    for (name, body) in answers {
        let answer = ResponseTemplate::new(200).set_body_string(body);
        let search = Mock::given(query_param("engine", name)).and(query_param("api_key", KEY));
        search.respond_with(answer).mount(&server).await;
    }
    let provider = provider(&server.uri());
    let known = [pair(date!(2027 - 02 - 04), date!(2027 - 02 - 11))];

    let search = &provider.plan(&madeira(), &known)[0];
    let quotes = provider.fetch(search).await.unwrap().quotes;
    let found: Vec<_> = quotes
        .iter()
        .map(|quote| {
            (
                quote.origin.as_str(),
                quote.price,
                quote.flight_number.as_deref(),
            )
        })
        .collect();
    // The fourth result has no price: skipped.
    let expected = [
        ("MXP", 13_100, Some("FR6672")),
        ("BGY", 18_900, Some("TP827")),
        ("LIN", 24_500, Some("TP819")),
    ];
    assert_eq!(found, expected);
    let direct = &quotes[0];
    let dates = (direct.departure_date, direct.return_date);
    assert_eq!(dates, (date!(2027 - 02 - 04), Some(date!(2027 - 02 - 11))));
    let details = (
        direct.airline.as_deref(),
        direct.stops_out,
        direct.duration_out_minutes,
    );
    assert_eq!(details, (Some("FR"), Some(0), Some(225)));
    assert_eq!(
        (quotes[1].stops_out, direct.source),
        (Some(1), Source::Serpapi)
    );
    assert_eq!(direct.expires_at - direct.observed_at, 36 * 3600);
    let link = direct.booking_url.as_deref().unwrap();
    let search = "https://www.google.com/travel/flights?q=Flights+to+FNC+from+MXP+on+2027-02-04";
    assert!(link.starts_with(search), "{link}");

    let calendar = &provider.plan(&madeira(), &[])[0];
    let days = provider.fetch(calendar).await.unwrap().quotes;
    assert_eq!(days.len(), 4);
    let day = (
        days[2].origin.as_str(),
        days[2].destination.as_str(),
        days[2].price,
    );
    assert_eq!(day, ("MXP", "FNC", 13_100));
}

#[tokio::test]
async fn failed_searches_are_free_and_no_results_is_no_data() {
    let server = MockServer::start().await;
    let provider = provider(&server.uri());
    let known = [pair(date!(2027 - 02 - 04), date!(2027 - 02 - 11))];
    let search = &provider.plan(&madeira(), &known)[0];
    let answer = |status: u16, body: &str| {
        let answer = ResponseTemplate::new(status).set_body_string(body.to_owned());
        Mock::given(method("GET")).respond_with(answer)
    };
    let error = r#"{"error": "Fixture error."}"#;
    let failures = [
        (429, CheckFailure::RateLimited),
        (401, CheckFailure::TokenRefused),
        (503, CheckFailure::SourceError),
        (400, CheckFailure::BadAnswer),
    ];
    for (status, failure) in failures {
        server.reset().await;
        answer(status, error).mount(&server).await;
        let refused = provider.fetch(search).await.unwrap_err();
        assert_eq!((refused.failure, refused.free), (failure, true), "{status}");
        // A 429 (the plan's or the hour's searches used up): held a day.
        let held = (status == 429).then_some(Duration::from_secs(24 * 3600));
        assert_eq!(refused.retry_after, held, "{status}");
    }
    // A search that failed on their side.
    server.reset().await;
    let failed = r#"{"search_metadata": {"status": "Error"}, "error": "Fixture error."}"#;
    answer(200, failed).mount(&server).await;
    let refused = provider.fetch(search).await.unwrap_err();
    assert_eq!(
        (refused.failure, refused.free),
        (CheckFailure::BadAnswer, true)
    );

    server.reset().await;
    answer(200, NO_RESULTS).mount(&server).await;
    assert!(provider.fetch(search).await.unwrap().quotes.is_empty());
}

#[tokio::test]
async fn searches_that_failed_do_not_count_against_the_caps() {
    let server = MockServer::start().await;
    let busy = ResponseTemplate::new(503).insert_header("retry-after", "0");
    let search = Mock::given(method("GET")).respond_with(busy).expect(3);
    search.mount(&server).await;
    let (mut engine, db) = engine(vec![Box::new(provider(&server.uri()))]).await;

    let checked = check(&mut engine, &madeira()).await;
    let failed = SourceCheck::failed(Source::Serpapi, CheckFailure::SourceError);
    assert_eq!((checked.report, checked.calls), (vec![failed], 3));
    let used = usage::used(&db, dates::today()).await.unwrap();
    assert_eq!(used[&Source::Serpapi], usage::Used::default());
}

#[tokio::test]
async fn the_key_never_shows_in_an_error() {
    let server = MockServer::start().await;
    let serpapi = provider(&server.uri());
    let search = &serpapi.plan(&madeira(), &[])[0];
    let elsewhere = Url::parse_with_params("https://example.invalid/", [("api_key", KEY)]);
    let to = elsewhere.unwrap().to_string();
    let moved = ResponseTemplate::new(302).insert_header("location", to);
    let invalid = format!(r#"{{"error": "Invalid API key {KEY}."}}"#);
    let refused = ResponseTemplate::new(401).set_body_string(invalid);
    let shown = |error: FetchError| format!("{error} {error:?}");
    for answer in [refused, moved] {
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(answer)
            .mount(&server)
            .await;
        let error = shown(serpapi.fetch(search).await.unwrap_err());
        assert!(!error.contains(KEY), "{error}");
    }
    // Nothing listens there: the connection fails.
    let closed = provider("http://127.0.0.1:1/");
    let search = &closed.plan(&madeira(), &[])[0];
    let error = closed.fetch(search).await.unwrap_err();
    assert_eq!(error.failure, CheckFailure::Unreachable);
    let error = shown(error);
    assert!(!error.contains(KEY), "{error}");
}
