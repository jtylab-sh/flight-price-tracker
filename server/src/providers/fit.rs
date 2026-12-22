//! Which date pairs a trip can take once its weekdays are counted: what a
//! source is asked for, and whether any is asked at all.

use super::{DatePair, Query, TripType};
use crate::dates;

impl Query {
    /// Whether a trip on these dates fits the window, the stay range and the
    /// trip's weekdays.
    pub fn fits_dates(&self, dates: DatePair) -> bool {
        let filters = &self.filters;
        self.accepts_dates(dates)
            && filters.departure_weekdays.allows(dates.departure)
            && dates
                .back
                .is_none_or(|back| filters.return_weekdays.allows(back))
    }

    /// A stay with dates that fit, the one nearest the middle of the stay
    /// range (the shorter between two); None when no dates fit at all. A
    /// one-way's is 0 when a day of its window fits.
    pub fn stay_that_fits(&self) -> Option<u16> {
        let middle = u32::from(self.min_stay_days) + u32::from(self.max_stay_days);
        let mut stays: Vec<u16> = (self.min_stay_days..=self.max_stay_days).collect();
        stays.sort_by_key(|stay| (u32::from(*stay) * 2).abs_diff(middle));
        stays.into_iter().find(|stay| self.fits_with(*stay))
    }

    fn fits_with(&self, stay: u16) -> bool {
        let Some(last) = dates::last_departure(self.latest_return, stay) else {
            return false;
        };
        let mut departure = self.earliest_departure;
        while departure <= last {
            let back = match self.trip_type {
                TripType::OneWay => None,
                _ => dates::add_days(departure, i64::from(stay)),
            };
            if self.fits_dates(DatePair { departure, back }) {
                return true;
            }
            let Some(next) = dates::add_days(departure, 1) else {
                return false;
            };
            departure = next;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use crate::providers::{Filters, Query, Weekday, Weekdays, testing::madeira};

    fn weekend(out: &[Weekday], back: &[Weekday]) -> Query {
        Query {
            filters: Filters {
                departure_weekdays: Weekdays::of(out),
                return_weekdays: Weekdays::of(back),
                ..Filters::default()
            },
            ..madeira()
        }
    }

    #[test]
    fn the_stay_lands_on_an_allowed_return_day() {
        assert_eq!(madeira().stay_that_fits(), Some(6));
        // Out on Friday, back on Sunday: 2 days, or 9; 5 to 7 makes none.
        let friday_sunday = weekend(&[Weekday::Friday], &[Weekday::Sunday]);
        assert_eq!(friday_sunday.stay_that_fits(), None);
        // Out on Friday, back on Wednesday (5 days) or Thursday (6, the middle).
        let friday = weekend(&[Weekday::Friday], &[Weekday::Wednesday, Weekday::Thursday]);
        assert_eq!(friday.stay_that_fits(), Some(6));
        let later = weekend(&[Weekday::Friday], &[Weekday::Wednesday]);
        assert_eq!(later.stay_that_fits(), Some(5));
    }

    #[test]
    fn a_window_without_an_allowed_day_fits_nothing() {
        // Back by Thursday 11 February: the last departure is Saturday 6,
        // so no Sunday to leave on.
        let short = Query {
            earliest_departure: date!(2027 - 02 - 01),
            latest_return: date!(2027 - 02 - 11),
            ..weekend(&[Weekday::Sunday], &[])
        };
        assert_eq!(short.stay_that_fits(), None);
        let longer = Query {
            latest_return: date!(2027 - 02 - 14),
            ..short
        };
        // Sunday 7 February, back on the 13th.
        assert_eq!(longer.stay_that_fits(), Some(6));
    }
}
