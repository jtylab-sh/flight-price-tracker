use serde::{Deserialize, Serialize};
use time::Date;

use super::{DatePair, Filters, Source};
use crate::{dates, money::Currency};

/// What a trip asks the sources: round trips between these airports, inside
/// the window, with a stay in range, that pass its filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    /// IATA airport codes.
    pub origins: Vec<String>,
    pub destinations: Vec<String>,
    /// The first day a trip may leave.
    pub earliest_departure: Date,
    /// The last day a trip may come back.
    pub latest_return: Date,
    /// Days from departure to return.
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub filters: Filters,
    /// Prices stay per person; a source that prices a party is asked for
    /// this many adults. Not part of the search: see `same_as`.
    pub passengers: u8,
}

/// One price a source gave for a round trip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub origin: String,
    pub destination: String,
    /// Local date of the outbound flight.
    pub departure_date: Date,
    /// Local date of the return flight.
    pub return_date: Date,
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
    /// departure plus the shortest stay to the latest return.
    pub fn return_months(&self) -> Vec<Date> {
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
        query.filters.blocked_airlines.sort();
        query.passengers = 1;
        query
    }

    /// Whether a round trip on these dates fits the window and the stay range.
    pub fn accepts_dates(&self, dates: DatePair) -> bool {
        let stay = dates::days_between(dates.departure, dates.back);
        let stays = i64::from(self.min_stay_days)..=i64::from(self.max_stay_days);
        dates.departure >= self.earliest_departure
            && dates.back <= self.latest_return
            && stays.contains(&stay)
    }

    /// Whether a quote answers this query. Sources answer for whole months
    /// and, for a city, for its other airports too.
    pub fn accepts(&self, quote: &Quote) -> bool {
        self.origins.contains(&quote.origin)
            && self.destinations.contains(&quote.destination)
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
pub mod tests {
    use time::macros::date;

    use super::*;

    /// Milan (three airports) to Madeira, January to March 2027, 5 to 7 days.
    pub fn madeira() -> Query {
        Query {
            origins: vec!["MXP".into(), "LIN".into(), "BGY".into()],
            destinations: vec!["FNC".into()],
            earliest_departure: date!(2027 - 01 - 01),
            latest_return: date!(2027 - 03 - 28),
            min_stay_days: 5,
            max_stay_days: 7,
            currency: Currency::Eur,
            filters: Filters::default(),
            passengers: 1,
        }
    }

    fn quote(origin: &str, departure_date: Date, return_date: Date) -> Quote {
        Quote {
            origin: origin.into(),
            destination: "FNC".into(),
            departure_date,
            return_date,
            price: 14_500,
            currency: Currency::Eur,
            airline: None,
            other_airlines: Vec::new(),
            flight_number: None,
            stops_out: None,
            stops_back: None,
            duration_out_minutes: None,
            duration_back_minutes: None,
            observed_at: 0,
            expires_at: 0,
            source: Source::Travelpayouts,
            booking_url: None,
        }
    }

    #[test]
    fn departure_months_stop_where_the_shortest_stay_still_fits() {
        let query = madeira();
        let months = [
            date!(2027 - 01 - 01),
            date!(2027 - 02 - 01),
            date!(2027 - 03 - 01),
        ];
        assert_eq!(query.departure_months(), months);
        assert_eq!(query.return_months(), months);

        let march_only = Query {
            earliest_departure: date!(2027 - 03 - 20),
            ..madeira()
        };
        assert_eq!(march_only.departure_months(), [date!(2027 - 03 - 01)]);
        let too_short = Query {
            earliest_departure: date!(2027 - 03 - 24),
            ..madeira()
        };
        assert!(too_short.departure_months().is_empty());
        let into_april = Query {
            earliest_departure: date!(2027 - 03 - 29),
            latest_return: date!(2027 - 04 - 10),
            ..madeira()
        };
        assert_eq!(into_april.return_months(), [date!(2027 - 04 - 01)]);
    }

    #[test]
    fn accepts_only_the_window_the_stay_range_and_the_airports() {
        let query = madeira();
        assert!(query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
        assert!(query.accepts(&quote("BGY", date!(2027 - 03 - 23), date!(2027 - 03 - 28))));
        // A stay of 4 and of 8 days.
        assert!(!query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 08))));
        assert!(!query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 12))));
        // Back after the window, leaving before it.
        assert!(!query.accepts(&quote("MXP", date!(2027 - 03 - 25), date!(2027 - 03 - 30))));
        assert!(!query.accepts(&quote("MXP", date!(2026 - 12 - 30), date!(2027 - 01 - 05))));
        // Linate is in Milan, but Turin is not part of the trip.
        assert!(query.accepts(&quote("LIN", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
        assert!(!query.accepts(&quote("TRN", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
    }

    #[test]
    fn the_order_of_the_airports_is_not_a_new_search() {
        let mut reordered = madeira();
        reordered.origins.reverse();
        assert!(reordered.same_as(&madeira()));
        reordered.passengers = 3;
        assert!(
            reordered.same_as(&madeira()),
            "passengers are not the search"
        );
        reordered.filters.max_stops = Some(0);
        assert!(!reordered.same_as(&madeira()), "filters are");
        reordered.filters.max_stops = None;
        reordered.origins.pop();
        assert!(!reordered.same_as(&madeira()));
    }
}
