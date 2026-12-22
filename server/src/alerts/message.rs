//! The text of alerts and digests, in the account's language. Each language implements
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
    fn digest_title(&self) -> String;
    fn per_person(&self, price: &str) -> String;
    fn best_now(&self, price: &str, departure: &str, back: &str) -> String;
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

/// The trip's name, or its airports when it has none.
pub fn trip_title(name: Option<&str>, origins: &[String], destinations: &[String]) -> String {
    name.map_or_else(
        || format!("{} → {}", origins.join(", "), destinations.join(", ")),
        str::to_owned,
    )
}

/// What a digest tells of one active trip.
pub struct TripSummary {
    pub title: String,
    /// The best price now and its dates; none without a price.
    pub best: Option<(i64, Date, Date)>,
    /// The best price at the last check at least a week ago.
    pub week_ago: Option<i64>,
    /// The lowest price since the search last changed.
    pub lowest: Option<i64>,
    pub currency: Currency,
    pub passengers: u8,
    pub trip_link: Option<String>,
}

/// How the best price compares with a week ago.
#[derive(Debug, PartialEq, Eq)]
pub enum WeekChange {
    Lower(i64),
    Higher(i64),
    Same,
    /// No price a week ago.
    New,
}

pub fn week_change(now: i64, week_ago: Option<i64>) -> WeekChange {
    match week_ago {
        None => WeekChange::New,
        Some(before) if now < before => WeekChange::Lower(before - now),
        Some(before) if now > before => WeekChange::Higher(now - before),
        Some(_) => WeekChange::Same,
    }
}

/// The weekly summary: a block per trip, in the order given.
pub fn digest(locale: Locale, trips: &[TripSummary]) -> Message {
    let texts = texts(locale);
    let blocks: Vec<String> = trips
        .iter()
        .map(|trip| digest_block(texts, locale, trip))
        .collect();
    Message {
        title: texts.digest_title(),
        body: blocks.join("\n\n"),
    }
}

fn digest_block(texts: &dyn Texts, locale: Locale, trip: &TripSummary) -> String {
    let money = |amount| format::money(locale, amount, trip.currency);
    let mut lines = vec![trip.title.clone()];
    if let Some((price, departure, back)) = trip.best {
        let mut each = money(price);
        if trip.passengers > 1 {
            each = texts.per_person(&each);
        }
        let dates = (format::date(locale, departure), format::date(locale, back));
        lines.push(texts.best_now(&each, &dates.0, &dates.1));
        lines.push(match week_change(price, trip.week_ago) {
            WeekChange::Lower(difference) => texts.lower_than_week_ago(&money(difference)),
            WeekChange::Higher(difference) => texts.higher_than_week_ago(&money(difference)),
            WeekChange::Same => texts.same_as_week_ago(),
            WeekChange::New => texts.new_this_week(),
        });
        if let Some(lowest) = trip.lowest {
            lines.push(texts.lowest_so_far(&money(lowest)));
        }
    } else if let Some(lowest) = trip.lowest {
        lines.push(texts.no_current_price());
        lines.push(texts.lowest_so_far(&money(lowest)));
    } else {
        lines.push(texts.no_price_yet());
    }
    if let Some(link) = &trip.trip_link {
        lines.push(texts.trip_link(link));
    }
    lines.join("\n")
}
