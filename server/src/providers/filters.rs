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
    /// Whether a round trip passes. Every airline its source names for it
    /// is checked; the ones it does not name are checked by the source when
    /// it vouches.
    pub fn passes(&self, quote: &Quote, vouched: bool) -> bool {
        let out = Way {
            date: quote.departure_date,
            stops: quote.stops_out,
            minutes: quote.duration_out_minutes,
        };
        let back = Way {
            date: quote.return_date,
            stops: quote.stops_back,
            minutes: quote.duration_back_minutes,
        };
        let mut airlines = quote.other_airlines.iter().map(String::as_str);
        self.way_passes(self.departure_weekdays, &out, vouched)
            && self.way_passes(self.return_weekdays, &back, vouched)
            && self.airline_passes(quote.airline.as_deref(), vouched)
            && airlines.all(|code| self.airline_passes(Some(code), vouched))
    }

    /// Whether a one-way fare passes, before it is paired: `outbound` when it
    /// leaves from one of the trip's origins. A fare with clock times only
    /// is timed once paired (`pairing`).
    pub fn leg_passes(&self, leg: &Leg, outbound: bool, vouched: bool) -> bool {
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
        let timed_later = leg.duration_minutes.is_none() && leg.clock_minutes.is_some();
        self.way_passes(weekdays, &way, vouched || timed_later)
            && self.airline_passes(leg.airline.as_deref(), vouched)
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
mod tests {
    use time::macros::date;

    use super::*;
    use crate::{money::Currency, providers::Source};

    /// Thursday 4 February to Thursday 11 February 2027.
    fn quote() -> Quote {
        Quote {
            origin: "MXP".into(),
            destination: "FNC".into(),
            departure_date: date!(2027 - 02 - 04),
            return_date: date!(2027 - 02 - 11),
            price: 13_100,
            currency: Currency::Eur,
            airline: Some("TP".into()),
            other_airlines: Vec::new(),
            flight_number: None,
            stops_out: Some(1),
            stops_back: None,
            duration_out_minutes: Some(330),
            duration_back_minutes: None,
            observed_at: 0,
            expires_at: 0,
            source: Source::Serpapi,
            booking_url: None,
        }
    }

    #[test]
    fn no_filter_lets_everything_through() {
        assert!(Filters::default().passes(&quote(), false));
    }

    #[test]
    fn known_values_are_compared_and_unknown_ones_pass_only_when_vouched() {
        let direct = Filters {
            max_stops: Some(0),
            ..Filters::default()
        };
        assert!(!direct.passes(&quote(), true), "one stop out");
        let one_stop = Filters {
            max_stops: Some(1),
            ..Filters::default()
        };
        assert!(!one_stop.passes(&quote(), false), "stops back unknown");
        assert!(one_stop.passes(&quote(), true));
        let short = Filters {
            max_travel_minutes: Some(300),
            ..Filters::default()
        };
        assert!(!short.passes(&quote(), true), "330 minutes out");
    }

    #[test]
    fn weekdays_are_the_local_dates_of_each_way() {
        let thursdays = Weekdays::of(&[Weekday::Thursday]);
        let filters = Filters {
            departure_weekdays: thursdays,
            return_weekdays: thursdays,
            ..Filters::default()
        };
        assert!(filters.passes(&quote(), false));
        let friday_back = Filters {
            return_weekdays: Weekdays::of(&[Weekday::Friday, Weekday::Saturday]),
            ..filters
        };
        assert!(!friday_back.passes(&quote(), false));
        assert_eq!(
            Weekdays::of(&[Weekday::Sunday, Weekday::Monday]).list(),
            [Weekday::Monday, Weekday::Sunday]
        );
    }

    #[test]
    fn a_blocked_airline_or_an_unknown_one_is_left_out() {
        let blocked = |codes: &[&str]| Filters {
            blocked_airlines: codes.iter().map(|code| (*code).to_owned()).collect(),
            ..Filters::default()
        };
        assert!(!blocked(&["TP"]).passes(&quote(), true));
        assert!(blocked(&["FR"]).passes(&quote(), false));
        let unknown = Quote {
            airline: None,
            ..quote()
        };
        assert!(!blocked(&["FR"]).passes(&unknown, false));
        assert!(blocked(&["FR"]).passes(&unknown, true));
        let mixed = Quote {
            other_airlines: vec!["u2".into()],
            ..quote()
        };
        assert!(
            !blocked(&["U2"]).passes(&mixed, true),
            "any airline, any case"
        );
        assert_eq!(Weekdays::of(&Weekday::ALL), Weekdays::default());
    }
}
