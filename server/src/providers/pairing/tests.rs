use time::macros::date;

use super::*;
use crate::providers::{
    Source,
    testing::{madeira, tokyo},
};

fn leg(from: &str, to: &str, date: Date, price: i64) -> Leg {
    Leg {
        origin: from.into(),
        destination: to.into(),
        date,
        price,
        currency: crate::money::Currency::Eur,
        airline: Some("FR".into()),
        other_airlines: Vec::new(),
        flight_number: None,
        stops: Some(0),
        duration_minutes: None,
        clock_minutes: None,
        observed_at: 100,
        expires_at: 200,
        source: Source::Ryanair,
        booking_url: Some(format!("https://book.example/{from}-{to}-{date}")),
    }
}

#[test]
fn each_departure_gets_the_cheapest_return_inside_the_stay_range() {
    let legs = [
        leg("MXP", "FNC", date!(2027 - 02 - 04), 8_032),
        // 4 days: too short. 5 and 7 days fit; 8 days: too long.
        leg("FNC", "MXP", date!(2027 - 02 - 08), 1_000),
        leg("FNC", "MXP", date!(2027 - 02 - 09), 9_999),
        leg("FNC", "MXP", date!(2027 - 02 - 11), 5_131),
        leg("FNC", "MXP", date!(2027 - 02 - 12), 1_000),
        // A dearer fare the same day is not the one used.
        leg("FNC", "MXP", date!(2027 - 02 - 11), 7_000),
    ];
    let quotes = options(&legs, &madeira(), None);
    assert_eq!(quotes.len(), 1);
    let quote = &quotes[0];
    assert_eq!(quote.return_date, Some(date!(2027 - 02 - 11)));
    assert_eq!(
        (quote.way_back(), &quote.return_ticket),
        (Some(("FNC", "MXP")), &None)
    );
    assert_eq!(quote.price, 8_032 + 5_131);
    assert_eq!((quote.stops_out, quote.stops_back), (Some(0), Some(0)));
    assert_eq!((quote.observed_at, quote.expires_at), (100, 200));
}

#[test]
fn no_pair_without_a_return_inside_the_window_or_on_the_route() {
    let legs = [
        // Back on the 30th: after the window ends on the 28th.
        leg("MXP", "FNC", date!(2027 - 03 - 23), 5_000),
        leg("FNC", "MXP", date!(2027 - 03 - 30), 5_000),
        // Back to Bergamo, not to Linate.
        leg("LIN", "FNC", date!(2027 - 02 - 04), 5_000),
        leg("FNC", "BGY", date!(2027 - 02 - 10), 5_000),
        // Turin is not one of the trip's airports.
        leg("TRN", "FNC", date!(2027 - 02 - 04), 5_000),
        leg("FNC", "TRN", date!(2027 - 02 - 10), 5_000),
    ];
    assert!(options(&legs, &madeira(), None).is_empty());
}

#[test]
fn a_one_way_takes_each_fare_out_as_it_is() {
    let one_way = Query {
        trip_type: TripType::OneWay,
        min_stay_days: 0,
        max_stay_days: 0,
        ..madeira()
    };
    let legs = [
        leg("MXP", "FNC", date!(2027 - 02 - 04), 8_032),
        leg("MXP", "FNC", date!(2027 - 02 - 04), 9_000),
        leg("FNC", "MXP", date!(2027 - 02 - 11), 5_131),
    ];
    let quotes = options(&legs, &one_way, None);
    assert_eq!(quotes.len(), 1);
    let quote = &quotes[0];
    assert_eq!((quote.price, quote.return_date), (8_032, None));
    assert_eq!(quote.way_back(), None);
    let link = "https://book.example/MXP-FNC-2027-02-04";
    assert_eq!(quote.booking_url.as_deref(), Some(link));
}

#[test]
fn an_open_jaw_is_two_tickets_back_from_any_of_its_airports() {
    let legs = [
        leg("MXP", "NRT", date!(2027 - 04 - 06), 41_700),
        // 10 days later from Itami, 12 days later from Kansai: cheaper.
        leg("ITM", "MXP", date!(2027 - 04 - 16), 60_000),
        leg("KIX", "MXP", date!(2027 - 04 - 18), 49_300),
        // Back from Tokyo is not this trip, and 15 days is too long.
        leg("NRT", "MXP", date!(2027 - 04 - 16), 10_000),
        leg("KIX", "MXP", date!(2027 - 04 - 21), 10_000),
    ];
    let quotes = options(&legs, &tokyo(), None);
    assert_eq!(quotes.len(), 1);
    let quote = &quotes[0];
    assert_eq!(quote.price, 41_700 + 49_300);
    assert_eq!(quote.way_back(), Some(("KIX", "MXP")));
    assert_eq!(quote.return_date, Some(date!(2027 - 04 - 18)));
    let out = "https://book.example/MXP-NRT-2027-04-06";
    assert_eq!(quote.booking_url.as_deref(), Some(out));
    let ticket = quote.return_ticket.as_ref().unwrap();
    assert_eq!(ticket.price, 49_300);
    let back = "https://book.example/KIX-MXP-2027-04-18";
    assert_eq!(ticket.booking_url.as_deref(), Some(back));
    assert!(tokyo().accepts(quote));
}
