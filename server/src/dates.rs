//! Calendar dates and instants. A trip's dates are calendar dates with no
//! time zone; the server's clock (checks, history) is UTC, stored as Unix
//! seconds.

use time::{Date, Month, OffsetDateTime};

/// Now, in Unix seconds.
pub fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

/// Today's date in UTC.
pub fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

/// Unix seconds as an instant, for the API. Every stored time is one we
/// wrote, so the fallback is never reached.
pub fn instant(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(seconds).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Whole days from `from` to `to`, negative when `to` comes first.
pub fn days_between(from: Date, to: Date) -> i64 {
    i64::from(to.to_julian_day()) - i64::from(from.to_julian_day())
}

/// `date` moved by `days`; None outside the dates `time` supports.
pub fn add_days(date: Date, days: i64) -> Option<Date> {
    let day = i32::try_from(i64::from(date.to_julian_day()) + days).ok()?;
    Date::from_julian_day(day).ok()
}

/// The last day a stay of `min_stay_days` can start and still end by
/// `latest_return`.
pub fn last_departure(latest_return: Date, min_stay_days: u16) -> Option<Date> {
    add_days(latest_return, -i64::from(min_stay_days))
}

/// The first day of the month `date` is in.
pub fn month_start(date: Date) -> Date {
    date.replace_day(1).unwrap_or(date)
}

/// The first day of the month after `date`'s.
pub fn next_month(date: Date) -> Option<Date> {
    let year = match date.month() {
        Month::December => date.year() + 1,
        _ => date.year(),
    };
    Date::from_calendar_date(year, date.month().next(), 1).ok()
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    #[test]
    fn day_arithmetic_crosses_months_and_years() {
        assert_eq!(
            days_between(date!(2027 - 02 - 23), date!(2027 - 03 - 02)),
            7
        );
        assert_eq!(
            add_days(date!(2027 - 03 - 28), -5),
            Some(date!(2027 - 03 - 23))
        );
        assert_eq!(month_start(date!(2027 - 02 - 23)), date!(2027 - 02 - 01));
        assert_eq!(
            next_month(date!(2026 - 12 - 22)),
            Some(date!(2027 - 01 - 01))
        );
        assert_eq!(instant(0), OffsetDateTime::UNIX_EPOCH);
    }
}
