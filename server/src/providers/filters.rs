//! A trip's filters (stops, travel time, weekdays) and its owner's blocked
//! airlines, applied to every option before it is saved. A value a source
//! does not give passes a filter only when the source applied that filter on
//! its side (`Provider::vouches`); otherwise the option is left out while
//! the filter is set, and counted, so the trip can say why it has no price.

use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

use super::{Leg, Quote};

/// What a trip filters on. The default lets everything through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    /// Most stops each way.
    pub max_stops: Option<u8>,
    /// Longest travel time each way, first departure to last arrival.
    pub max_travel_minutes: Option<u32>,
    pub departure_weekdays: Weekdays,
    pub return_weekdays: Weekdays,
    /// IATA codes of the airlines the trip's owner never wants, sorted.
    pub blocked_airlines: Vec<String>,
}

/// A day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];
}

/// Days of the week as bits, Monday the lowest, as stored. None set: any day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weekdays(pub u8);

impl Weekdays {
    /// Every day is no restriction, stored as none.
    pub fn of(days: &[Weekday]) -> Self {
        let bits = days.iter().map(|day| 1 << (*day as u8));
        let all = bits.fold(0, |all, bit| all | bit);
        Self(if all == 0b111_1111 { 0 } else { all })
    }

    pub fn list(self) -> Vec<Weekday> {
        let set = |day: &Weekday| self.0 & (1 << (*day as u8)) != 0;
        Weekday::ALL.into_iter().filter(set).collect()
    }

    pub fn allows(self, date: Date) -> bool {
        self.0 == 0 || self.0 & (1 << date.weekday().number_days_from_monday()) != 0
    }
}

/// One way of an option, as far as its source described it.
struct Way {
    date: Date,
    stops: Option<u8>,
    minutes: Option<u32>,
}

impl Filters {
    /// Whether an option passes, each way on its own. Every airline its
    /// source names for it is checked; the ones it does not name are checked
    /// by the source when it vouches.
    pub fn passes(&self, quote: &Quote, vouched: bool) -> bool {
        let out = Way {
            date: quote.departure_date,
            stops: quote.stops_out,
            minutes: quote.duration_out_minutes,
        };
        let back = quote.return_date.map(|date| Way {
            date,
            stops: quote.stops_back,
            minutes: quote.duration_back_minutes,
        });
        let back_airline = quote.return_airline.iter();
        let mut airlines = quote
            .other_airlines
            .iter()
            .chain(back_airline)
            .map(String::as_str);
        self.way_passes(self.departure_weekdays, &out, vouched)
            && back.is_none_or(|back| self.way_passes(self.return_weekdays, &back, vouched))
            && self.airline_passes(quote.airline.as_deref(), vouched)
            && airlines.all(|code| self.airline_passes(Some(code), vouched))
    }

    /// Whether a one-way fare passes, before it is paired: `outbound` when it
    /// is on the trip's way out. With `timed_later`, a fare with clock times
    /// only is timed once paired (`pairing`, round trips only).
    pub fn leg_passes(&self, leg: &Leg, outbound: bool, timed_later: bool, vouched: bool) -> bool {
        let weekdays = if outbound {
            self.departure_weekdays
        } else {
            self.return_weekdays
        };
        let way = Way {
            date: leg.date,
            stops: leg.stops,
            minutes: leg.duration_minutes,
        };
        let timed_later =
            timed_later && leg.duration_minutes.is_none() && leg.clock_minutes.is_some();
        let mut airlines = leg.other_airlines.iter().map(String::as_str);
        self.way_passes(weekdays, &way, vouched || timed_later)
            && self.airline_passes(leg.airline.as_deref(), vouched)
            && airlines.all(|code| self.airline_passes(Some(code), vouched))
    }

    fn way_passes(&self, weekdays: Weekdays, way: &Way, vouched: bool) -> bool {
        weekdays.allows(way.date)
            && within(self.max_stops, way.stops, vouched)
            && within(self.max_travel_minutes, way.minutes, vouched)
    }

    /// Codes in any case: the list is upper case, a source may not be.
    fn airline_passes(&self, airline: Option<&str>, vouched: bool) -> bool {
        match airline {
            _ if self.blocked_airlines.is_empty() => true,
            Some(code) => !self
                .blocked_airlines
                .iter()
                .any(|blocked| blocked.eq_ignore_ascii_case(code)),
            None => vouched,
        }
    }
}

/// Whether `value` is at most `max`; an unknown value only when vouched.
fn within<T: PartialOrd>(max: Option<T>, value: Option<T>, vouched: bool) -> bool {
    match (max, value) {
        (None, _) => true,
        (Some(max), Some(value)) => value <= max,
        (Some(_), None) => vouched,
    }
}

#[cfg(test)]
mod tests;
