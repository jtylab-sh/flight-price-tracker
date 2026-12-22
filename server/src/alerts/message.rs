//! The text of alerts and digests, in the account's language. Each language implements
//! [`Texts`], so a message missing from one fails to compile; money and
//! dates come from `format`, with each locale's rules.

use time::Date;

pub mod digest;

pub use digest::{TripSummary, digest};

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
    /// The way back's date and airports; none for a one-way.
    pub return_date: Option<Date>,
    pub return_origin: Option<String>,
    pub return_destination: Option<String>,
    pub airline: Option<String>,
    /// The way back's, when its source names it.
    pub return_airline: Option<String>,
    pub stops_out: Option<u8>,
    pub stops_back: Option<u8>,
    pub trip_link: Option<String>,
    /// The way out's when the trip is two tickets.
    pub booking_url: Option<String>,
    /// The way back's ticket when the trip is two: its price, its link.
    pub return_price: Option<i64>,
    pub return_booking_url: Option<String>,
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
    /// An open jaw's way back, after its route.
    fn way_back(&self, origin: &str, destination: &str) -> String;
    /// No way back for a one-way.
    fn dates(&self, departure: &str, back: Option<&str>) -> String;
    /// The prices of the two tickets of an open jaw.
    fn separate_tickets(&self, out: &str, back: &str) -> String;
    /// An airline we know only by its code; a known one is just its name.
    fn airline(&self, code: &str) -> String;
    /// Two airlines, one each way.
    fn airlines(&self, out: &str, back: &str) -> String;
    /// None when neither is known.
    fn stops(&self, out: Option<u8>, back: Option<u8>) -> Option<String>;
    fn trip_link(&self, link: &str) -> String;
    fn booking_link(&self, link: &str) -> String;
    fn booking_links(&self, out: &str, back: &str) -> String;
    /// The price per person and about what the party pays, for more than
    /// one passenger.
    fn party(&self, per_person: &str, total: &str, passengers: u8) -> String;
    fn test(&self) -> Message;
    fn digest_title(&self) -> String;
    fn per_person(&self, price: &str) -> String;
    fn best_now(&self, price: &str, departure: &str, back: Option<&str>) -> String;
    fn two_tickets(&self) -> String;
    fn lower_than_week_ago(&self, difference: &str) -> String;
    fn higher_than_week_ago(&self, difference: &str) -> String;
    fn same_as_week_ago(&self) -> String;
    fn new_this_week(&self) -> String;
    fn lowest_so_far(&self, price: &str) -> String;
    fn no_price_yet(&self) -> String;
    /// A trip that had prices, all for dates that have passed.
    fn no_current_price(&self) -> String;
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
    let trip = trip_title(
        alert.trip_name.as_deref(),
        &alert.origins,
        &alert.destinations,
    );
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
    let back = alert.return_date.map(|date| format::date(locale, date));
    let mut route = texts.route(&alert.origin, &alert.destination);
    if let (Some(from), Some(to)) = (&alert.return_origin, &alert.return_destination)
        && (from, to) != (&alert.destination, &alert.origin)
    {
        route = format!("{route}, {}", texts.way_back(from, to));
    }
    let mut lines = vec![route, texts.dates(&departure, back.as_deref()), price_line];
    if let Some(back) = alert.return_price {
        let out = alert.price.saturating_sub(back);
        lines.push(texts.separate_tickets(&money(out), &money(back)));
    }
    if alert.passengers > 1 {
        let total = money(alert.price.saturating_mul(i64::from(alert.passengers)));
        lines.push(texts.party(&price, &total, alert.passengers));
    }
    let name = |code: &str| airline(texts, code);
    let airline = match (alert.airline.as_deref(), alert.return_airline.as_deref()) {
        (Some(out), Some(back)) if out != back => Some(texts.airlines(&name(out), &name(back))),
        (out, _) => out.map(name),
    };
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
    } else if let (Some(out), Some(back)) = (&alert.booking_url, &alert.return_booking_url) {
        lines.push(texts.booking_links(out, back));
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

/// The trip's name, or its airports when it has none.
pub fn trip_title(name: Option<&str>, origins: &[String], destinations: &[String]) -> String {
    name.map_or_else(
        || format!("{} → {}", origins.join(", "), destinations.join(", ")),
        str::to_owned,
    )
}
