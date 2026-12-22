use serde::{Deserialize, Serialize};
use time::Date;

use super::{DatePair, Filters, Source, TripType};
use crate::{dates, money::Currency};

/// What a trip asks the sources: trips of its type between these airports,
/// inside the window, with a stay in range, that pass its filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub trip_type: TripType,
    /// IATA airport codes.
    pub origins: Vec<String>,
    pub destinations: Vec<String>,
    /// An open jaw's way back: the airports it leaves from and lands at.
    /// Empty for the other types (see `way_back`).
    pub return_origins: Vec<String>,
    pub return_destinations: Vec<String>,
    /// The first day a trip may leave.
    pub earliest_departure: Date,
    /// The last day a trip may come back; for a one-way, the last day it
    /// may leave.
    pub latest_return: Date,
    /// Days from departure to the return's departure; 0 for a one-way.
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub filters: Filters,
    /// Prices stay per person; a source that prices a party is asked for
    /// this many adults. Not part of the search: see `same_as`.
    pub passengers: u8,
}

/// One price a source gave for a trip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub origin: String,
    pub destination: String,
    /// Local date of the outbound flight.
    pub departure_date: Date,
    /// Local date of the return flight; none for a one-way.
    pub return_date: Option<Date>,
    /// Where the way back leaves from and lands, when it is not the way out
    /// reversed (an open jaw).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_route: Option<(String, String)>,
    /// The way back's own ticket, when the trip is two separate tickets
    /// (an open jaw of two one-way fares): `price` is both, `booking_url`
    /// books the way out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_ticket: Option<Ticket>,
    /// The way back's airline and flight, when the source names them (the
    /// fare paired as the way back); the way out's are `airline` and
    /// `flight_number`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_airline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_flight_number: Option<String>,
    /// In minor units of `currency`.
    pub price: i64,
    pub currency: Currency,
    /// IATA code of the outbound airline.
    pub airline: Option<String>,
    /// Other airlines the source names for it (a later flight, the ticket's
    /// first carrier), checked against the blocked airlines too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_airlines: Vec<String>,
    /// Outbound flight, for example `FR6672`.
    pub flight_number: Option<String>,
    pub stops_out: Option<u8>,
    pub stops_back: Option<u8>,
    pub duration_out_minutes: Option<u32>,
    pub duration_back_minutes: Option<u32>,
    /// When this server fetched it from the source, in Unix seconds.
    pub observed_at: i64,
    /// Until when it is kept without the source offering it again: the
    /// observation plus the source's staleness age, in Unix seconds.
    pub expires_at: i64,
    pub source: Source,
    pub booking_url: Option<String>,
}

/// A ticket of its own within a trip: its price and where to book it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    /// In minor units of the quote's currency.
    pub price: i64,
    pub booking_url: Option<String>,
}

impl Query {
    /// The first day of every month a departure can fall in: from the
    /// earliest departure to the last one that still leaves room for the
    /// shortest stay. Empty when no trip fits any more.
    pub fn departure_months(&self) -> Vec<Date> {
        match dates::last_departure(self.latest_return, self.min_stay_days) {
            Some(last) => months(self.earliest_departure, last),
            None => Vec::new(),
        }
    }

    /// The first day of every month a return can fall in: from the earliest
    /// departure plus the shortest stay to the latest return. None for a
    /// one-way.
    pub fn return_months(&self) -> Vec<Date> {
        if self.trip_type == TripType::OneWay {
            return Vec::new();
        }
        let first = dates::add_days(self.earliest_departure, i64::from(self.min_stay_days));
        match first {
            Some(first) => months(first, self.latest_return),
            None => Vec::new(),
        }
    }

    /// Whether both ask the same; the order of the airports does not matter,
    /// and neither does the number of passengers, since prices are per person.
    pub fn same_as(&self, other: &Self) -> bool {
        self.sorted() == other.sorted()
    }

    fn sorted(&self) -> Self {
        let mut query = self.clone();
        query.origins.sort();
        query.destinations.sort();
        query.return_origins.sort();
        query.return_destinations.sort();
        query.filters.blocked_airlines.sort();
        query.passengers = 1;
        query
    }

    /// Whether a trip on these dates fits the window and the stay range: a
    /// one-way leaves inside the window, the others come back inside it.
    pub fn accepts_dates(&self, dates: DatePair) -> bool {
        let one_way = self.trip_type == TripType::OneWay;
        let last = match dates.back {
            None if one_way => dates.departure,
            Some(back) if !one_way => back,
            _ => return false,
        };
        let stay = dates::days_between(dates.departure, last);
        let stays = i64::from(self.min_stay_days)..=i64::from(self.max_stay_days);
        dates.departure >= self.earliest_departure
            && last <= self.latest_return
            && stays.contains(&stay)
    }

    /// Whether a quote answers this query. Sources answer for whole months
    /// and, for a city, for its other airports too.
    pub fn accepts(&self, quote: &Quote) -> bool {
        let way_back = match (self.way_back(), quote.way_back()) {
            (None, None) => true,
            (Some((from, to)), Some((origin, destination))) => {
                from.iter().any(|code| code == origin) && to.iter().any(|code| code == destination)
            }
            _ => false,
        };
        self.origins.contains(&quote.origin)
            && self.destinations.contains(&quote.destination)
            && way_back
            && self.accepts_dates(quote.dates())
            && quote.currency == self.currency
    }
}

impl Quote {
    pub fn dates(&self) -> DatePair {
        DatePair {
            departure: self.departure_date,
            back: self.return_date,
        }
    }

    /// The airports the way back leaves from and lands at; none for a one-way.
    pub fn way_back(&self) -> Option<(&str, &str)> {
        self.return_date?;
        Some(match &self.return_route {
            Some((origin, destination)) => (origin, destination),
            None => (&self.destination, &self.origin),
        })
    }
}

/// The first day of every month from `first`'s to `last`'s; empty when
/// `last` comes first.
fn months(first: Date, last: Date) -> Vec<Date> {
    let mut months = Vec::new();
    if last < first {
        return months;
    }
    let mut month = Some(dates::month_start(first));
    while let Some(start) = month.filter(|start| *start <= last) {
        months.push(start);
        month = dates::next_month(start);
    }
    months
}

#[cfg(test)]
pub mod tests;
