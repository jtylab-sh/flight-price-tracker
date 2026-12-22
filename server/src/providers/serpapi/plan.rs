//! How a check spends SerpApi searches. A search answers one date pair (the
//! Google Flights engine, every origin and destination of the trip at once)
//! or one calendar slice (the calendar engine, one route and one stay
//! length), and the free plan has 250 a month, so a check makes at most
//! `SEARCHES_PER_CHECK`:
//!
//! - when round trips are known for the trip (from earlier checks, or from
//!   the sources asked before SerpApi in this check), a live search of each
//!   of the cheapest date pairs;
//! - otherwise a coarse grid: the calendar of the first origin and
//!   destination, for the middle stay length, over the window in slices.

use time::Date;
use url::Url;

use crate::{
    dates,
    providers::{DatePair, Query, Request},
};

/// Searches per check at most. With one SerpApi check per trip a day (the
/// default trip interval), a trip spends at most this many a day.
pub const SEARCHES_PER_CHECK: u32 = 3;
/// Departure days per calendar slice. Their documentation gives no maximum;
/// their default range (to the end of next month) is about this long.
const CALENDAR_DAYS: i64 = 60;

pub fn plan(endpoint: &Url, query: &Query, promising: &[DatePair]) -> Vec<Request> {
    if promising.is_empty() {
        return calendar(endpoint, query);
    }
    promising
        .iter()
        .take(SEARCHES_PER_CHECK as usize)
        .map(|dates| flights(endpoint, query, *dates))
        .collect()
}

/// Live round trips on these dates, from every origin to every destination.
fn flights(endpoint: &Url, query: &Query, dates: DatePair) -> Request {
    let origins = sorted(&query.origins);
    let destinations = sorted(&query.destinations);
    let (out, back) = (dates.departure.to_string(), dates.back.to_string());
    let code = query.currency.code();
    let mut url = endpoint.clone();
    url.query_pairs_mut()
        .append_pair("engine", "google_flights")
        .append_pair("type", "1")
        .append_pair("departure_id", &origins)
        .append_pair("arrival_id", &destinations)
        .append_pair("outbound_date", &out)
        .append_pair("return_date", &back)
        .append_pair("currency", &code)
        .append_pair("hl", "en");
    Request {
        cache_key: format!("serpapi:flights:{origins}:{destinations}:{out}:{back}:{code}"),
        url,
        currency: query.currency,
    }
}

/// The coarse grid, when nothing is known yet.
fn calendar(endpoint: &Url, query: &Query) -> Vec<Request> {
    let (Some(origin), Some(destination)) = (query.origins.first(), query.destinations.first())
    else {
        return Vec::new();
    };
    let stay = (query.min_stay_days + query.max_stay_days) / 2;
    let Some(last) = dates::last_departure(query.latest_return, stay) else {
        return Vec::new();
    };
    let route = (origin.as_str(), destination.as_str());
    let mut slices = Vec::new();
    let mut start = query.earliest_departure;
    while start <= last && slices.len() < SEARCHES_PER_CHECK as usize {
        let end = dates::add_days(start, CALENDAR_DAYS - 1).map_or(last, |end| end.min(last));
        slices.push(calendar_slice(endpoint, query, route, stay, (start, end)));
        let Some(next) = dates::add_days(end, 1) else {
            break;
        };
        start = next;
    }
    slices
}

fn calendar_slice(
    endpoint: &Url,
    query: &Query,
    (origin, destination): (&str, &str),
    stay: u16,
    (start, end): (Date, Date),
) -> Request {
    let (start, end, stay) = (start.to_string(), end.to_string(), stay.to_string());
    let code = query.currency.code();
    let mut url = endpoint.clone();
    url.query_pairs_mut()
        .append_pair("engine", "google_flights_calendar")
        .append_pair("type", "1")
        .append_pair("departure_id", origin)
        .append_pair("arrival_id", destination)
        .append_pair("round_trip_days", &stay)
        .append_pair("date_range_start", &start)
        .append_pair("date_range_end", &end)
        .append_pair("currency", &code)
        .append_pair("hl", "en");
    Request {
        cache_key: format!("serpapi:calendar:{origin}:{destination}:{start}:{end}:{stay}:{code}"),
        url,
        currency: query.currency,
    }
}

/// Codes joined by commas, sorted so the order of a trip's airports does
/// not make another search.
fn sorted(codes: &[String]) -> String {
    let mut codes = codes.to_vec();
    codes.sort();
    codes.join(",")
}
