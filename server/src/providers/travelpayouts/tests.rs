use std::collections::HashSet;

use time::macros::date;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path, query_param},
};

use super::*;
use crate::{
    airports,
    money::Currency,
    providers::{Cause, CheckFailure, Quote, http::MAX_BODY_BYTES, testing::madeira},
};

mod links;
mod one_way;

pub const SAMPLE: &str = include_str!("../../../tests/fixtures/travelpayouts/grouped_prices.json");

/// The quotes of a Travelpayouts answer, read as `fetch` reads it.
pub fn quotes(body: &str, currency: Currency) -> Vec<Quote> {
    round_trips(body.as_bytes(), currency, 0).unwrap()
}

fn round_trips(body: &[u8], currency: Currency, at: i64) -> Result<Vec<Quote>, FetchError> {
    answer::read(body, currency, at, false).map(|answer| answer.quotes)
}

fn provider(base_url: &str) -> Travelpayouts {
    Travelpayouts::new("test-token", &Url::parse(base_url).unwrap()).unwrap()
}

#[test]
fn the_example_trip_needs_nine_requests() {
    let requests = provider("https://api.travelpayouts.com/").plan(&madeira(), &[]);

    assert_eq!(requests.len(), 9);
    let keys: HashSet<_> = requests.iter().map(|request| &request.cache_key).collect();
    assert_eq!(keys.len(), 9);
    let first = &requests[0];
    assert_eq!(
        first.cache_key,
        "travelpayouts:grouped_prices:MXP:FNC:2027-01:5-7:eur"
    );
    let query: Vec<(String, String)> = first.url.query_pairs().into_owned().collect();
    let expected = [
        ("origin", "MXP"),
        ("destination", "FNC"),
        ("departure_at", "2027-01"),
        ("group_by", "departure_at"),
        ("min_trip_duration", "5"),
        ("max_trip_duration", "7"),
        ("currency", "eur"),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    assert_eq!(query, expected);
    assert_eq!(first.url.path(), "/aviasales/v3/grouped_prices");
}

#[test]
fn explore_asks_every_destination_of_a_month() {
    let provider = provider("https://api.travelpayouts.com/");
    let request = provider.anywhere("MXP", date!(2027 - 02 - 01), Currency::Gbp, true);

    let query: Vec<(String, String)> = request.url.query_pairs().into_owned().collect();
    let pairs: Vec<(&str, &str)> = query
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let expected = [
        ("origin", "MXP"),
        ("departure_at", "2027-02"),
        ("one_way", "false"),
        ("sorting", "price"),
        ("limit", "1000"),
        ("currency", "gbp"),
        ("direct", "true"),
    ];
    assert_eq!(pairs, expected);
    assert_eq!(request.url.path(), "/aviasales/v3/prices_for_dates");
    let key = "travelpayouts:prices_for_dates:MXP:2027-02:gbp:direct";
    assert_eq!(request.cache_key, key);
}

#[test]
fn the_real_sample_answer_parses() {
    airports::init().unwrap();
    let quotes = round_trips(SAMPLE.as_bytes(), Currency::Eur, 42).unwrap();

    assert_eq!(quotes.len(), 4);
    let quote = quotes
        .iter()
        .find(|quote| quote.departure_date == date!(2027 - 02 - 23))
        .unwrap();
    assert_eq!(
        (quote.origin.as_str(), quote.destination.as_str()),
        ("MXP", "FNC")
    );
    assert_eq!(quote.return_date, Some(date!(2027 - 03 - 02)));
    assert_eq!((quote.price, quote.currency), (14_200, Currency::Eur));
    assert_eq!(quote.airline.as_deref(), Some("W4"));
    // The link's first flight is easyJet's (`t=U2...`).
    assert_eq!(quote.other_airlines, ["U2"]);
    assert_eq!(quote.flight_number.as_deref(), Some("W46301"));
    assert_eq!((quote.stops_out, quote.stops_back), (Some(1), Some(1)));
    assert_eq!(quote.duration_out_minutes, Some(360));
    assert_eq!(quote.duration_back_minutes, Some(270));
    assert_eq!(quote.source.as_str(), "travelpayouts");
    assert_eq!((quote.observed_at, quote.expires_at), (42, 42 + 48 * 3600));
    let link = quote.booking_url.as_deref().unwrap();
    assert!(
        link.starts_with("https://www.aviasales.com/search/MXP2302FNC02031?"),
        "{link}"
    );
    let direct = quotes
        .iter()
        .find(|quote| quote.airline.as_deref() == Some("FR"));
    assert!(
        direct.unwrap().other_airlines.is_empty(),
        "the same carrier"
    );
    // Every stay in the sample is 5 to 7 days, as asked.
    assert!(quotes.iter().all(|quote| madeira().accepts(quote)));
}

#[test]
fn an_answer_in_another_currency_or_unreadable_is_refused() {
    let usd = round_trips(SAMPLE.as_bytes(), Currency::Usd, 0).unwrap_err();
    assert_eq!(usd.failure, CheckFailure::BadAnswer);
    // A page in place of JSON: blocked or moved, held like a rate limit.
    let html = round_trips(b"<html>", Currency::Eur, 0).unwrap_err();
    assert_eq!(
        (html.failure, html.cause),
        (CheckFailure::RateLimited, Cause::Blocked)
    );
    // A changed format: entries, but none readable.
    let changed = br#"{"success":true,"data":{"2027-02-13":{"cost":410}}}"#;
    let changed = round_trips(changed, Currency::Eur, 0).unwrap_err();
    assert_eq!(changed.failure, CheckFailure::BadAnswer);
    // Another shape, no data, or an empty body (a 204, say).
    for body in [
        r#"{"success":"yes","data":[]}"#,
        r#"{"success":true}"#,
        r#"{"success":true,"data":null}"#,
        r#"{"success":true,"data":"maintenance"}"#,
        "",
    ] {
        let bad = round_trips(body.as_bytes(), Currency::Eur, 0).unwrap_err();
        let expected = (CheckFailure::BadAnswer, Cause::Plain);
        assert_eq!((bad.failure, bad.cause), expected, "{body}");
    }
    let empty = round_trips(br#"{"success":true,"data":[]}"#, Currency::Eur, 0).unwrap();
    assert!(empty.is_empty());
}

#[tokio::test]
async fn fetch_sends_the_token_as_a_header_and_reads_the_answer() {
    airports::init().unwrap();
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/aviasales/v3/grouped_prices"))
        .and(query_param("origin", "MXP"))
        .and(header("x-access-token", "test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SAMPLE))
        .expect(1)
        .mount(&server)
        .await;
    let provider = provider(&server.uri());
    let requests = provider.plan(&madeira(), &[]);

    let answer = provider.fetch(&requests[0]).await.unwrap();
    assert_eq!(answer.quotes.len(), 4);
    // Linate: no mock answers it, so wiremock's 404.
    let refused = provider.fetch(&requests[3]).await.unwrap_err();
    assert_eq!(refused.failure, CheckFailure::BadAnswer);
}

#[tokio::test]
async fn statuses_map_to_failures() {
    let server = MockServer::start().await;
    let cases = [
        (401, CheckFailure::TokenRefused),
        (429, CheckFailure::RateLimited),
        (503, CheckFailure::SourceError),
    ];
    let provider = provider(&server.uri());
    for (status, failure) in cases {
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let error = provider
            .fetch(&provider.plan(&madeira(), &[])[0])
            .await
            .unwrap_err();
        assert_eq!(error.failure, failure, "{status}");
    }
}

#[test]
fn dates_are_the_local_dates_as_written() {
    let body = br#"{"success": true, "currency": "EUR", "data": {"2027-02-13": {
        "origin_airport": "MXP", "destination_airport": "JFK", "price": 410,
        "departure_at": "2027-02-13T00:30:00+01:00", "return_at": "2027-02-19T23:30:00-05:00"
    }}}"#;
    let quotes = round_trips(body, Currency::Eur, 0).unwrap();
    // In UTC it leaves on the 12th and comes back on the 20th.
    let dates = (quotes[0].departure_date, quotes[0].return_date);
    assert_eq!(dates, (date!(2027 - 02 - 13), Some(date!(2027 - 02 - 19))));
}

#[tokio::test]
async fn redirects_are_not_followed_and_huge_answers_are_refused() {
    let server = MockServer::start().await;
    let elsewhere = format!("{}/elsewhere", server.uri());
    let redirect = ResponseTemplate::new(302).insert_header("location", elsewhere);
    let padded = format!("{SAMPLE}{}", " ".repeat(MAX_BODY_BYTES));
    let huge = ResponseTemplate::new(200).set_body_string(padded);
    let provider = provider(&server.uri());
    let request = &provider.plan(&madeira(), &[])[0];
    Mock::given(path("/elsewhere"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SAMPLE))
        .mount(&server)
        .await;

    // A redirect: the source moved or blocks us, held like a rate limit.
    let cases = [
        (redirect, CheckFailure::RateLimited),
        (huge, CheckFailure::BadAnswer),
    ];
    for (answer, failure) in cases {
        Mock::given(path("/aviasales/v3/grouped_prices"))
            .respond_with(answer)
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let error = provider.fetch(request).await.unwrap_err();
        assert_eq!(error.failure, failure);
    }
}
