//! The weekly summary's text: a block per active trip.

use time::Date;

use super::{Message, Texts, format, texts};
use crate::{auth::Locale, money::Currency};

/// What a digest tells of one active trip.
pub struct TripSummary {
    pub title: String,
    /// The best price now and its dates; none without a price.
    pub best: Option<(i64, Date, Option<Date>)>,
    /// The best price is two separate tickets.
    pub two_tickets: bool,
    /// The best price a week ago (`trips::recent_prices`).
    pub week_ago: Option<i64>,
    /// No price is a week old yet.
    pub is_new: bool,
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
    /// The trip's first week of prices.
    New,
}

/// None for a trip that is not new but has no price from a week ago: it was
/// paused for long, or its checks fail.
pub fn week_change(now: i64, week_ago: Option<i64>, is_new: bool) -> Option<WeekChange> {
    match week_ago {
        None => is_new.then_some(WeekChange::New),
        Some(before) if now < before => Some(WeekChange::Lower(before - now)),
        Some(before) if now > before => Some(WeekChange::Higher(now - before)),
        Some(_) => Some(WeekChange::Same),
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
        let back = back.map(|date| format::date(locale, date));
        let departure = format::date(locale, departure);
        let mut best = texts.best_now(&each, &departure, back.as_deref());
        if trip.two_tickets {
            best = format!("{best}, {}", texts.two_tickets());
        }
        lines.push(best);
        let change = week_change(price, trip.week_ago, trip.is_new);
        lines.extend(change.map(|change| match change {
            WeekChange::Lower(difference) => texts.lower_than_week_ago(&money(difference)),
            WeekChange::Higher(difference) => texts.higher_than_week_ago(&money(difference)),
            WeekChange::Same => texts.same_as_week_ago(),
            WeekChange::New => texts.new_this_week(),
        }));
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
