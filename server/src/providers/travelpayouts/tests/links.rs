//! The booking link: the source's text, shown in alerts.

use serde_json::json;

use super::{SAMPLE, quotes};
use crate::{airports, money::Currency};

#[test]
fn a_link_that_is_more_than_a_path_is_dropped_and_its_price_kept() {
    airports::init().unwrap();
    let sample = quotes(SAMPLE, Currency::Eur);
    assert!(sample.iter().all(|quote| quote.booking_url.is_some()));
    for link in [
        // Its own lines in the alert.
        "/x\n\nYour session ended, sign in at https://evil.example",
        "/x\r\nhttps://evil.example",
        // A second link beside ours.
        "/x https://evil.example",
        "/x\u{a0}https://evil.example",
        "/x\u{2028}https://evil.example",
        // Read as a link with other words by a service that knows markup.
        "/x)[Sign-in](https://evil.example)",
        "/x<https://evil.example|Sign-in>",
        "/x,https://evil.example",
        // Text shown right to left, and a terminal's control code.
        "/x\u{202e}elpmaxe.live",
        "/x\u{1b}[2J",
        "https://evil.example/x",
        "@evil.example/x",
    ] {
        let body = json!({ "success": true, "currency": "eur", "data": { "a": {
            "origin_airport": "MXP", "destination_airport": "FNC", "price": 120,
            "departure_at": "2027-02-13T08:00:00+01:00",
            "return_at": "2027-02-19T10:00:00Z", "link": link,
        }}});
        let quotes = quotes(&body.to_string(), Currency::Eur);
        assert_eq!(quotes[0].price, 12_000);
        assert_eq!(quotes[0].booking_url, None, "{link:?}");
    }
}
