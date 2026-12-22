//! The ways of a trip, by its type: a round trip comes back the way it went,
//! an open jaw comes back from and to airports of its own, a one-way does
//! not come back.

use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

use super::{Leg, Query};

/// What kind of trip it is.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum TripType {
    /// Out and back between the same airports.
    #[default]
    RoundTrip,
    /// Out only: no return, no stay length.
    OneWay,
    /// Out from A to B, back from C to D: Milan to Lisbon, back from Porto.
    OpenJaw,
}

impl Query {
    /// The airports the way back leaves from and lands at; none for a one-way.
    pub fn way_back(&self) -> Option<(&[String], &[String])> {
        match self.trip_type {
            TripType::RoundTrip => Some((&self.destinations, &self.origins)),
            TripType::OpenJaw => Some((&self.return_origins, &self.return_destinations)),
            TripType::OneWay => None,
        }
    }

    /// Whether a one-way fare is on the way out (else it is on the way back).
    pub fn is_outbound(&self, leg: &Leg) -> bool {
        self.origins.contains(&leg.origin) && self.destinations.contains(&leg.destination)
    }

    /// The one-way calendars that answer the query, as from, to and month:
    /// every route out in each departure month, then every route back in
    /// each return month.
    pub fn one_way_months(&self) -> Vec<(&str, &str, Date)> {
        let out = (
            (&self.origins[..], &self.destinations[..]),
            self.departure_months(),
        );
        let back = self.way_back().map(|way| (way, self.return_months()));
        let mut calendars = Vec::new();
        for ((froms, tos), months) in std::iter::once(out).chain(back) {
            for (from, to) in froms
                .iter()
                .flat_map(|from| tos.iter().map(move |to| (from, to)))
            {
                calendars.extend(
                    months
                        .iter()
                        .map(|month| (from.as_str(), to.as_str(), *month)),
                );
            }
        }
        calendars
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;
    use crate::providers::testing::{madeira, tokyo};

    #[test]
    fn each_type_asks_its_own_ways() {
        let february = Query {
            origins: vec!["MXP".into()],
            earliest_departure: date!(2027 - 02 - 01),
            latest_return: date!(2027 - 02 - 28),
            ..madeira()
        };
        let feb = date!(2027 - 02 - 01);
        assert_eq!(
            february.one_way_months(),
            [("MXP", "FNC", feb), ("FNC", "MXP", feb)]
        );
        let one_way = Query {
            trip_type: TripType::OneWay,
            min_stay_days: 0,
            max_stay_days: 0,
            ..february
        };
        assert_eq!(one_way.one_way_months(), [("MXP", "FNC", feb)]);
        assert_eq!(one_way.way_back(), None);
        // Out to Tokyo in April, back from Osaka in April or May.
        let tokyo = tokyo();
        let calendars = tokyo.one_way_months();
        assert_eq!(calendars.len(), 2 + 2 * 2);
        assert!(calendars.contains(&("MXP", "HND", date!(2027 - 04 - 01))));
        assert!(calendars.contains(&("KIX", "MXP", date!(2027 - 05 - 01))));
        assert!(!calendars.contains(&("HND", "MXP", date!(2027 - 04 - 01))));
    }
}
