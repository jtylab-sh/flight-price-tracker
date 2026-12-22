//! When the weekly summary is due: one weekday and hour in the server's time
//! zone, the same for every account. Times are Unix seconds, and `now` is
//! always given.

use jiff::{
    Timestamp, ToSpan,
    civil::Date,
    tz::{TimeZone, TimeZoneDatabase},
};

use crate::providers::Weekday;

const DAY: i64 = 24 * 3600;
/// A server that was down at the hour sends when it is back within this long.
const LATE: i64 = DAY;
/// Two summaries of an account are at least this far apart. Less than a
/// week, as summer time moves the hour; enough that a weekday changed to a
/// later one does not send a second summary in the same week.
pub const GAP: i64 = 6 * DAY;

/// The server's time zone, as `TZ` gives it.
#[derive(Debug, Clone)]
pub struct Zone {
    pub name: String,
    rules: TimeZone,
}

impl Zone {
    pub fn utc() -> Self {
        Self {
            name: "UTC".to_owned(),
            rules: TimeZone::UTC,
        }
    }

    /// What `TZ` may hold, as libc reads it, with or without a leading `:`:
    /// nothing (UTC); a zone name such as `Europe/Rome`, from the time zone
    /// database built into the server (the same on every host); a POSIX TZ
    /// string such as `CET-1CEST,M3.5.0,M10.5.0/3`; or the path of a zone
    /// file such as `/etc/localtime`. A path under a `zoneinfo` folder is
    /// taken as the zone name after it. Anything else is refused, so a typo
    /// stops the server instead of moving the hour.
    pub fn parse(tz: &str) -> Result<Self, String> {
        let name = tz.trim_start_matches(':');
        if name.is_empty() {
            return Ok(Self::utc());
        }
        let db = TimeZoneDatabase::bundled();
        let rules = if name.starts_with('/') {
            name.rsplit_once("zoneinfo/")
                .and_then(|(_, zone)| db.get(zone).ok())
                .or_else(|| {
                    let data = std::fs::read(name).ok()?;
                    TimeZone::tzif(name, &data).ok()
                })
        } else {
            db.get(name).or_else(|_| TimeZone::posix(name)).ok()
        };
        let rules = rules.ok_or_else(|| {
            format!(
                "TZ={tz} cannot be read: use a zone name such as Europe/Rome, a POSIX TZ \
                 string such as CET-1CEST,M3.5.0,M10.5.0/3, the path of a zone file, \
                 or leave it empty for UTC"
            )
        })?;
        let name = name.to_owned();
        Ok(Self { name, rules })
    }
}

/// The summary's weekday and hour, in the server's time zone.
#[derive(Debug, Clone)]
pub struct Schedule {
    pub weekday: Weekday,
    pub hour: u8,
    pub zone: Zone,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            weekday: Weekday::Monday,
            hour: 8,
            zone: Zone::utc(),
        }
    }
}

impl Schedule {
    /// The summary times around `now`: the last one at or before it, and
    /// the next one. An hour that summer time skips comes at the end of the
    /// gap; an hour that happens twice is the first one. None only for a
    /// `now` outside the years a calendar can hold.
    pub fn around(&self, now: i64) -> Option<(i64, i64)> {
        let at = |day: Date| {
            let local = day.at(i8::try_from(self.hour).ok()?, 0, 0, 0);
            Some(self.zone.rules.to_timestamp(local).ok()?.as_second())
        };
        let today = self
            .zone
            .rules
            .to_datetime(Timestamp::from_second(now).ok()?);
        let today = today.date();
        let back = (today.weekday().to_monday_zero_offset() - self.weekday as i8).rem_euclid(7);
        let mut day = today.checked_sub(i64::from(back).days()).ok()?;
        if at(day)? > now {
            day = day.checked_sub(7.days()).ok()?;
        }
        Some((at(day)?, at(day.checked_add(7.days()).ok()?)?))
    }

    /// The summary time due at `now`: the last one, unless it passed a day
    /// ago or more.
    pub fn due(&self, now: i64) -> Option<i64> {
        let (last, _) = self.around(now)?;
        (now - last < LATE).then_some(last)
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const WEEK: i64 = 7 * DAY;

    fn at(weekday: Weekday, hour: u8, tz: &str) -> Schedule {
        let zone = Zone::parse(tz).unwrap();
        Schedule {
            weekday,
            hour,
            zone,
        }
    }

    fn unix(at: time::OffsetDateTime) -> i64 {
        at.unix_timestamp()
    }

    #[test]
    fn the_summary_is_due_for_a_day_after_its_hour() {
        let schedule = Schedule::default();
        let hour = unix(datetime!(2027-01-04 08:00 UTC));
        let week_before = unix(datetime!(2026-12-28 08:00 UTC));
        assert_eq!(schedule.around(hour), Some((hour, hour + WEEK)));
        assert_eq!(schedule.around(hour - 1), Some((week_before, hour)));
        assert_eq!(schedule.due(hour - 1), None);
        assert_eq!(schedule.due(hour), Some(hour));
        assert_eq!(schedule.due(hour + DAY - 1), Some(hour));
        assert_eq!(schedule.due(hour + DAY), None);
    }

    #[test]
    fn the_hour_is_local_and_follows_summer_time() {
        // Central Europe: UTC+1, UTC+2 from 28 March 2027. The name and the
        // POSIX string say the same, and so does a path under zoneinfo.
        let now = unix(datetime!(2027-03-25 12:00 UTC));
        let winter_monday = unix(datetime!(2027-03-22 07:00 UTC));
        let summer_monday = unix(datetime!(2027-03-29 06:00 UTC));
        for tz in [
            "Europe/Rome",
            ":Europe/Rome",
            "CET-1CEST,M3.5.0,M10.5.0/3",
            "/usr/share/zoneinfo/Europe/Rome",
        ] {
            let schedule = at(Weekday::Monday, 8, tz);
            assert_eq!(
                schedule.around(now),
                Some((winter_monday, summer_monday)),
                "{tz}"
            );
        }
    }

    #[test]
    fn a_skipped_hour_comes_after_the_gap_and_a_repeated_one_first() {
        // Rome skips 02:00 to 03:00 on 28 March 2027 and has 02:00 twice on
        // 31 October 2027.
        let schedule = at(Weekday::Sunday, 2, "Europe/Rome");
        let spring = unix(datetime!(2027-03-28 12:00 UTC));
        let after_the_gap = unix(datetime!(2027-03-28 01:00 UTC));
        assert_eq!(schedule.due(spring), Some(after_the_gap));
        let autumn = unix(datetime!(2027-10-31 12:00 UTC));
        let first_two_o_clock = unix(datetime!(2027-10-31 00:00 UTC));
        assert_eq!(schedule.due(autumn), Some(first_two_o_clock));
    }

    #[test]
    fn the_local_day_decides_the_weekday() {
        // UTC-5: Monday 03:30 UTC is still Sunday 22:30 there.
        let schedule = at(Weekday::Sunday, 23, "EST5");
        let now = unix(datetime!(2027-01-04 03:30 UTC));
        let last = unix(datetime!(2026-12-28 04:00 UTC));
        let next = unix(datetime!(2027-01-04 04:00 UTC));
        assert_eq!(schedule.around(now), Some((last, next)));
        assert_eq!(schedule.due(now), None);
    }

    #[test]
    fn a_zone_that_cannot_be_read_is_refused() {
        for tz in ["Europe/Roma", "nowhere", "/nowhere/localtime"] {
            let error = Zone::parse(tz).unwrap_err();
            assert!(
                error.contains(tz) && error.contains("Europe/Rome"),
                "{error}"
            );
        }
    }

    #[test]
    fn an_empty_zone_is_utc() {
        for tz in ["", ":"] {
            assert_eq!(Zone::parse(tz).unwrap().name, "UTC");
        }
    }
}
