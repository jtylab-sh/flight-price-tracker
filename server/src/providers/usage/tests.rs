use std::time::Duration;

use time::{Month, macros::date};

use super::*;
use crate::db;

const TWO_A_MONTH: Option<Limits> = Some(Limits {
    monthly: 2,
    trip_interval: Duration::from_secs(3600),
    per_check: 1,
});

#[tokio::test]
async fn caps_count_by_utc_day_and_start_over_each_month() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let reserve = |day| reserve(&db, Source::Serpapi, TWO_A_MONTH, day);

    // Two a month is one a day at most.
    assert_eq!(reserve(date!(2027 - 01 - 30)).await.unwrap(), Ok(()));
    let again = reserve(date!(2027 - 01 - 30)).await.unwrap();
    assert_eq!(again, Err(SkipReason::DailyShare));
    assert_eq!(reserve(date!(2027 - 01 - 31)).await.unwrap(), Ok(()));
    let month = reserve(date!(2027 - 01 - 31)).await.unwrap();
    assert_eq!(month, Err(SkipReason::MonthlyCap));
    // A new month, a new count.
    assert_eq!(reserve(date!(2027 - 02 - 01)).await.unwrap(), Ok(()));
    let january = used(&db, date!(2027 - 01 - 31)).await.unwrap();
    let used_then = Used { month: 2, today: 1 };
    assert_eq!(january[&Source::Serpapi], used_then);
    let february = used(&db, date!(2027 - 02 - 01)).await.unwrap();
    assert_eq!(february[&Source::Serpapi], Used { month: 1, today: 1 });

    // A call that was not made is given back.
    refund(&db, Source::Serpapi, date!(2027 - 02 - 01))
        .await
        .unwrap();
    let february = used(&db, date!(2027 - 02 - 01)).await.unwrap();
    assert_eq!(february[&Source::Serpapi], Used::default());
    // Only this month and the last are kept.
    reserve(date!(2027 - 03 - 15)).await.unwrap().unwrap();
    assert!(used(&db, date!(2027 - 01 - 31)).await.unwrap().is_empty());
}

#[tokio::test]
async fn readings_have_a_month_of_their_own() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let read = |day| reserve_reading(&db, 2, day);
    assert_eq!(read(date!(2027 - 01 - 30)).await.unwrap(), Some(1));
    assert_eq!(read(date!(2027 - 01 - 31)).await.unwrap(), Some(2));
    assert_eq!(read(date!(2027 - 01 - 31)).await.unwrap(), None);
    assert_eq!(read(date!(2027 - 02 - 01)).await.unwrap(), Some(1));
    // Only this month and the last are kept.
    assert_eq!(read(date!(2027 - 03 - 01)).await.unwrap(), Some(1));
    let first: Date = sqlx::query_scalar("SELECT MIN(day) FROM source_usage")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(first, date!(2027 - 02 - 01));
}

#[tokio::test]
async fn sources_without_a_quota_are_counted_but_never_stopped() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let day = date!(2027 - 02 - 01);
    for _ in 0..5 {
        let taken = reserve(&db, Source::Ryanair, None, day).await.unwrap();
        assert_eq!(taken, Ok(()));
    }
    let today = used(&db, day).await.unwrap()[&Source::Ryanair];
    assert_eq!(today, Used { month: 5, today: 5 });
}

#[tokio::test]
async fn a_sources_calls_are_not_taken_from_anothers_share() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let today = date!(2027 - 01 - 30);
    // Ryanair's calls alone pass SerpApi's month, before today and today.
    for day in [date!(2027 - 01 - 29), today] {
        for _ in 0..3 {
            let taken = reserve(&db, Source::Ryanair, None, day).await.unwrap();
            assert_eq!(taken, Ok(()));
        }
    }
    let serpapi = || reserve(&db, Source::Serpapi, TWO_A_MONTH, today);
    assert_eq!(serpapi().await.unwrap(), Ok(()));
    assert_eq!(serpapi().await.unwrap(), Err(SkipReason::DailyShare));
}

#[test]
fn a_days_share_is_what_is_left_spread_over_the_days_left() {
    let none = Used::default();
    assert_eq!(daily_share(250, none, date!(2027 - 01 - 01)), 9);
    assert_eq!(daily_share(1000, none, date!(2027 - 04 - 01)), 34);
    // Days nobody used leave more for the days after; today's calls do not
    // change today's share.
    assert_eq!(daily_share(250, none, date!(2027 - 01 - 30)), 125);
    let used = Used {
        month: 20,
        today: 5,
    };
    assert_eq!(daily_share(250, used, date!(2027 - 01 - 15)), 14);
    assert_eq!(daily_share(2, used, date!(2027 - 01 - 15)), 0);

    // Each day using its whole share spends the cap exactly by the last day.
    for (monthly, month) in [
        (250, Month::January),
        (250, Month::February),
        (100, Month::April),
    ] {
        let mut spent = 0;
        let mut day = Date::from_calendar_date(2027, month, 1).unwrap();
        while day.month() == month {
            let share = daily_share(
                monthly,
                Used {
                    month: spent,
                    today: 0,
                },
                day,
            );
            assert!(share > 0, "{day}");
            spent += share;
            day = day.next_day().unwrap();
        }
        assert_eq!(spent, monthly, "{month}");
    }
}

#[tokio::test]
async fn a_day_gets_its_share_of_calls_and_the_last_day_what_is_left() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let limits = TWO_A_MONTH.map(|limits| Limits {
        monthly: 250,
        ..limits
    });
    // A share spread over a day too many leaves paid searches unused when
    // the month ends; over a day too few, the last days get none.
    for (day, share) in [
        (date!(2027 - 01 - 01), 9),
        (date!(2027 - 01 - 30), 121),
        (date!(2027 - 01 - 31), 120),
    ] {
        for call in 1..=share {
            let taken = reserve(&db, Source::Serpapi, limits, day).await.unwrap();
            assert_eq!(taken, Ok(()), "{day}, call {call} of {share}");
        }
        let more = reserve(&db, Source::Serpapi, limits, day).await.unwrap();
        assert!(more.is_err(), "{day}, more than {share}");
    }
}

#[tokio::test]
async fn a_trip_interval_stretches_until_every_trip_gets_its_turn() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let day = date!(2027 - 01 - 01);
    let limits = Limits {
        monthly: 250,
        trip_interval: Duration::from_secs(24 * 3600),
        per_check: 3,
    };
    let stretched = || stretch(&db, Source::Serpapi, (limits, false), day);
    assert_eq!(stretched().await.unwrap(), Duration::ZERO);
    sqlx::query("INSERT INTO users (username, password_hash, locale) VALUES ('ada', 'x', 'en')")
        .execute(&db)
        .await
        .unwrap();
    let trip = |sources: Option<&'static str>, paused: bool| {
        sqlx::query(
            "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
                latest_return, min_stay_days, max_stay_days, currency, sources, paused)
            VALUES (1, 'round_trip', 'MXP', 'FNC', '2999-01-01', '2999-02-01', 3, 7, 'EUR',
                ?1, ?2)",
        )
        .bind(sources)
        .bind(paused)
        .execute(&db)
    };
    // Three trips, 3 searches each: the 9 of a January day cover them.
    for sources in [None, Some("serpapi"), Some("ryanair,serpapi")] {
        trip(sources, false).await.unwrap();
    }
    assert_eq!(stretched().await.unwrap(), Duration::ZERO);
    // A fourth: each trip's turn comes every 32 hours. Paused trips and
    // trips without the source do not count.
    trip(None, false).await.unwrap();
    trip(Some("ryanair"), false).await.unwrap();
    trip(None, true).await.unwrap();
    // Nor do open jaws, for a source that does not price them.
    let open_jaw = "INSERT INTO trips (user_id, trip_type, origins, destinations,
            return_origins, return_destinations, earliest_departure, latest_return,
            min_stay_days, max_stay_days, currency)
        VALUES (1, 'open_jaw', 'MXP', 'LIS', 'OPO', 'MXP', '2999-01-01', '2999-02-01', 3, 7,
            'EUR')";
    sqlx::query(open_jaw).execute(&db).await.unwrap();
    assert_eq!(stretched().await.unwrap(), Duration::from_secs(8 * 3600));
}
