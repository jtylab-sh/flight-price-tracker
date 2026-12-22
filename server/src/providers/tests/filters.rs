//! Filters on real answers: Ryanair's fares are filtered before they are
//! paired, what the filters leave out is counted, and Travelpayouts is asked
//! for direct flights when the trip wants only those.

use time::macros::date;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

use super::{check, engine};
use crate::providers::{
    Filters, Query, Source, SourceCheck, Weekday, Weekdays,
    testing::{madeira, ryanair, travelpayouts},
};

const MXP_FNC: &str = include_str!("../../../tests/fixtures/ryanair/mxp-fnc-2027-02.json");
const FNC_MXP: &str = include_str!("../../../tests/fixtures/ryanair/fnc-mxp-2027-02.json");

/// Malpensa to Madeira in the first fortnight of February 2027, filtered.
fn february(filters: Filters) -> Query {
    Query {
        origins: vec!["MXP".into()],
        earliest_departure: date!(2027 - 02 - 01),
        latest_return: date!(2027 - 02 - 14),
        filters,
        ..madeira()
    }
}

/// The round trips Ryanair's fares make under `filters`, and its report.
async fn ryanair_with(filters: Filters) -> (Vec<(i64, i64, i64)>, SourceCheck) {
    let server = MockServer::start().await;
    for (route, body) in [("MXP/FNC", MXP_FNC), ("FNC/MXP", FNC_MXP)] {
        let path = path(format!("/farfnd/v4/oneWayFares/{route}/cheapestPerDay"));
        let answer = ResponseTemplate::new(200).set_body_string(body);
        Mock::given(path).respond_with(answer).mount(&server).await;
    }
    let (mut engine, _) = engine(vec![ryanair(&server.uri())]).await;
    let checked = check(&mut engine, &february(filters)).await;
    let days = |date: time::Date| i64::from(date.day());
    let found = checked
        .quotes
        .iter()
        .map(|quote| {
            (
                days(quote.departure_date),
                quote.return_date.map_or(0, days),
                quote.price,
            )
        })
        .collect();
    (found, checked.report[0].clone())
}

/// With the fares that passed: out on the 2nd, 4th and 9th (the 11th is too
/// late for the stay), back on the 9th and 11th (the others too early).
fn report(prices: u32, left_out: u32, (fares_out, fares_back): (u32, u32)) -> SourceCheck {
    SourceCheck {
        prices,
        left_out,
        fares_out,
        fares_back,
        ..SourceCheck::answered(Source::Ryanair, 0)
    }
}

#[tokio::test]
async fn a_return_weekday_picks_the_cheapest_return_that_passes() {
    // Out Tuesday 2nd and Thursday 4th; back Tuesday 9th or Thursday 11th.
    let (all, _) = ryanair_with(Filters::default()).await;
    assert_eq!(all, [(2, 9, 11_699 + 9_999), (4, 11, 8_032 + 5_131)]);
    let tuesdays = Filters {
        return_weekdays: Weekdays::of(&[Weekday::Tuesday]),
        ..Filters::default()
    };
    let (found, checked) = ryanair_with(tuesdays).await;
    assert_eq!(found, [(2, 9, 11_699 + 9_999), (4, 9, 8_032 + 9_999)]);
    assert_eq!(checked, report(2, 0, (3, 1)));
    let thursdays = Filters {
        departure_weekdays: Weekdays::of(&[Weekday::Thursday]),
        ..Filters::default()
    };
    let (found, checked) = ryanair_with(thursdays).await;
    assert_eq!(found, [(4, 11, 8_032 + 5_131)]);
    assert_eq!(checked, report(1, 1, (1, 2)));
}

#[tokio::test]
async fn ryanair_times_are_estimated_and_blocked_airlines_leave_everything_out() {
    // Ryanair flies direct only: any stop filter passes.
    let direct = Filters {
        max_stops: Some(0),
        ..Filters::default()
    };
    assert_eq!(ryanair_with(direct).await.1, report(2, 0, (3, 2)));
    // Out 19:05 to 22:15 and back 14:00 to 18:40, local times: 190 and 280
    // minutes on the clocks, so about 235 each way, 295 with the margin.
    let within = |minutes| Filters {
        max_travel_minutes: Some(minutes),
        ..Filters::default()
    };
    // A fare's travel time is estimated once paired: it passes on its own.
    let all_fares = (3, 2);
    assert_eq!(ryanair_with(within(295)).await.1, report(2, 0, all_fares));
    let too_long = report(0, 2, all_fares);
    assert_eq!(ryanair_with(within(294)).await, (Vec::new(), too_long));
    let no_ryanair = Filters {
        blocked_airlines: vec!["FR".into()],
        ..Filters::default()
    };
    let nothing = report(0, 2, (0, 0));
    assert_eq!(ryanair_with(no_ryanair).await, (Vec::new(), nothing));
}

#[test]
fn travelpayouts_is_asked_for_direct_flights_only_when_the_trip_wants_them() {
    let provider = travelpayouts("http://localhost/");
    let direct = Filters {
        max_stops: Some(0),
        ..Filters::default()
    };
    let asked = &provider.plan(&february(direct), &[])[0];
    assert!(asked.url.as_str().ends_with("&direct=true"));
    assert_eq!(
        asked.cache_key,
        "travelpayouts:grouped_prices:MXP:FNC:2027-02:5-7:eur:direct"
    );
    let one_stop = Filters {
        max_stops: Some(1),
        ..Filters::default()
    };
    let asked = &provider.plan(&february(one_stop), &[])[0];
    assert!(!asked.url.as_str().contains("direct"));
}
