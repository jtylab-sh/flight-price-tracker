//! The text of alerts, in the account's language. Each language implements
//! [`Texts`], so a message missing from one fails to compile; money and
//! dates come from `format`, with each locale's rules.

use time::Date;

use super::{AlertKind, en, format, it};
use crate::{airlines, auth::Locale, money::Currency};

/// A message as Apprise sends it: a short title and a plain text body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub body: String,
}

/// What an alert tells: the option the check found, and the trip.
pub struct Alert {
    pub kind: AlertKind,
    pub trip_name: Option<String>,
    pub origins: Vec<String>,
    pub destinations: Vec<String>,
    pub price: i64,
    /// The lowest price before this one.
    pub previous: Option<i64>,
    pub currency: Currency,
    pub origin: String,
    pub destination: String,
    pub departure_date: Date,
    pub return_date: Date,
    pub airline: Option<String>,
    pub stops_out: Option<u8>,
    pub stops_back: Option<u8>,
    pub trip_link: Option<String>,
    pub booking_url: Option<String>,
    /// How many people travel: the price is per person.
    pub passengers: u8,
}

/// Every text of a message in one language. Prices and dates arrive
/// formatted.
pub trait Texts {
    fn first_price_title(&self, trip: &str, price: &str) -> String;
    fn new_low_title(&self, trip: &str, price: &str) -> String;
    fn best_so_far(&self, price: &str) -> String;
    fn lower_than_before(&self, price: &str, difference: &str, previous: &str) -> String;
    fn route(&self, origin: &str, destination: &str) -> String;
    fn dates(&self, departure: &str, back: &str) -> String;
    /// An airline we know only by its code; a known one is just its name.
    fn airline(&self, code: &str) -> String;
    /// None when neither is known.
    fn stops(&self, out: Option<u8>, back: Option<u8>) -> Option<String>;
    fn trip_link(&self, link: &str) -> String;
    fn booking_link(&self, link: &str) -> String;
    /// The price per person and about what the party pays, for more than
    /// one passenger.
    fn party(&self, per_person: &str, total: &str, passengers: u8) -> String;
    fn test(&self) -> Message;
}

fn texts(locale: Locale) -> &'static dyn Texts {
    match locale {
        Locale::En => &en::En,
        Locale::It => &it::It,
    }
}

/// The test message of the Settings screen.
pub fn test(locale: Locale) -> Message {
    texts(locale).test()
}

pub fn alert(locale: Locale, alert: &Alert) -> Message {
    let texts = texts(locale);
    let money = |amount| format::money(locale, amount, alert.currency);
    let price = money(alert.price);
    let trip = alert.trip_name.clone().unwrap_or_else(|| {
        let (origins, destinations) = (alert.origins.join(", "), alert.destinations.join(", "));
        format!("{origins} → {destinations}")
    });
    let (title, price_line) = match (alert.kind, alert.previous) {
        (AlertKind::NewLow, Some(previous)) => (
            texts.new_low_title(&trip, &price),
            texts.lower_than_before(&price, &money(previous - alert.price), &money(previous)),
        ),
        _ => (
            texts.first_price_title(&trip, &price),
            texts.best_so_far(&price),
        ),
    };
    let departure = format::date(locale, alert.departure_date);
    let back = format::date(locale, alert.return_date);
    let mut lines = vec![
        texts.route(&alert.origin, &alert.destination),
        texts.dates(&departure, &back),
        price_line,
    ];
    if alert.passengers > 1 {
        let total = money(alert.price.saturating_mul(i64::from(alert.passengers)));
        lines.push(texts.party(&price, &total, alert.passengers));
    }
    let airline = alert.airline.as_deref().map(|code| airline(texts, code));
    let details: Vec<String> = [airline, texts.stops(alert.stops_out, alert.stops_back)]
        .into_iter()
        .flatten()
        .collect();
    if !details.is_empty() {
        lines.push(details.join(", "));
    }
    // One link: the trip page (it has the Book button and fresher prices),
    // or without `PUBLIC_URL` the booking link, long enough to fill a phone
    // notification.
    if let Some(link) = &alert.trip_link {
        lines.push(texts.trip_link(link));
    } else if let Some(link) = &alert.booking_url {
        lines.push(texts.booking_link(link));
    }
    Message {
        title,
        body: lines.join("\n"),
    }
}

/// The airline's name, or its code in words when the name is unknown.
fn airline(texts: &dyn Texts, code: &str) -> String {
    match airlines::name(code) {
        Some(name) => name.to_owned(),
        None => texts.airline(code),
    }
}
