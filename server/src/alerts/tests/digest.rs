use time::macros::date;

use super::super::message::{
    self, TripSummary,
    digest::{WeekChange, week_change},
};
use crate::{auth::Locale, money::Currency};

/// Three trips: one lower than a week ago for two people on two tickets, a
/// one-way new this week without a link, one without a price.
fn trips() -> Vec<TripSummary> {
    let madeira = TripSummary {
        title: "Madeira".to_owned(),
        best: Some((14_200, date!(2027 - 01 - 23), Some(date!(2027 - 01 - 30)))),
        two_tickets: true,
        week_ago: Some(15_400),
        is_new: false,
        lowest: Some(13_000),
        currency: Currency::Eur,
        passengers: 2,
        trip_link: Some("https://flights.example.com/trips/7".to_owned()),
    };
    let lisbon = TripSummary {
        title: message::trip_title(None, &["MXP".to_owned()], &["LIS".to_owned()]),
        best: Some((9_900, date!(2027 - 02 - 05), None)),
        two_tickets: false,
        week_ago: None,
        is_new: true,
        passengers: 1,
        trip_link: None,
        lowest: Some(9_900),
        ..madeira
    };
    let oslo = TripSummary {
        title: "Oslo".to_owned(),
        best: None,
        two_tickets: false,
        week_ago: None,
        is_new: true,
        lowest: None,
        passengers: 1,
        currency: Currency::Eur,
        trip_link: Some("https://flights.example.com/trips/9".to_owned()),
    };
    vec![madeira, lisbon, oslo]
}

#[test]
fn the_digest_in_english() {
    let digest = message::digest(Locale::En, &trips());
    assert_eq!(digest.title, "Your trips this week");
    let expected = "Madeira
Best now: €142 per person, Sat, Jan 23, 2027 to Sat, Jan 30, 2027, two separate tickets
€12 lower than a week ago
Lowest so far: €130
Trip: https://flights.example.com/trips/7

MXP → LIS
Best now: €99, Fri, Feb 5, 2027
New this week
Lowest so far: €99

Oslo
No price yet
Trip: https://flights.example.com/trips/9";
    assert_eq!(digest.body, expected);
}

#[test]
fn the_digest_in_italian() {
    let digest = message::digest(Locale::It, &trips());
    assert_eq!(digest.title, "I tuoi viaggi questa settimana");
    let expected = "Madeira
Miglior prezzo ora: 142\u{a0}€ a persona, dal sab 23 gen 2027 al sab 30 gen 2027, due biglietti separati
12\u{a0}€ in meno rispetto a una settimana fa
Minimo finora: 130\u{a0}€
Viaggio: https://flights.example.com/trips/7

MXP → LIS
Miglior prezzo ora: 99\u{a0}€, il ven 5 feb 2027
Nuovo questa settimana
Minimo finora: 99\u{a0}€

Oslo
Ancora nessun prezzo
Viaggio: https://flights.example.com/trips/9";
    assert_eq!(digest.body, expected);
}

#[test]
fn the_week_compares_with_the_price_a_week_ago() {
    let change = |now, week_ago| week_change(now, week_ago, false);
    assert_eq!(change(14_200, Some(15_400)), Some(WeekChange::Lower(1_200)));
    assert_eq!(
        change(15_400, Some(14_200)),
        Some(WeekChange::Higher(1_200))
    );
    assert_eq!(change(14_200, Some(14_200)), Some(WeekChange::Same));
    assert_eq!(change(14_200, None), None);
    assert_eq!(week_change(14_200, None, true), Some(WeekChange::New));
    let mut higher = trips();
    higher.truncate(1);
    higher[0].week_ago = Some(14_200);
    higher[0].passengers = 1;
    let english = message::digest(Locale::En, &higher).body;
    assert!(english.contains("\nSame as a week ago\n"), "{english}");
    higher[0].week_ago = Some(14_000);
    let italian = message::digest(Locale::It, &higher).body;
    assert!(
        italian.contains("\n2\u{a0}€ in più rispetto a una settimana fa\n"),
        "{italian}"
    );
}

#[test]
fn a_trip_whose_prices_have_all_left_says_so() {
    let mut passed = trips();
    passed.truncate(1);
    passed[0].best = None;
    let english = message::digest(Locale::En, &passed).body;
    let lines = "Madeira
No current price: the dates found have passed
Lowest so far: €130
Trip: https://flights.example.com/trips/7";
    assert_eq!(english, lines);
}
