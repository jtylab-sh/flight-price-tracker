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
//!   destination, over the window in slices, for the stay nearest the
//!   middle of the range that lands on the trip's weekdays. With a travel
//!   time filter, which the calendar cannot apply, one slice only chooses
//!   the dates (`dates_only`) and the rest of the check's searches price
//!   them (`run::gather`).
//!
//! Both engines are sent the trip's filters (`narrowed`), so a search is not
//! spent on itineraries the trip leaves out; flight searches its party too.

use time::Date;
use url::Url;

use crate::{
    dates,
    providers::{DatePair, Query, Request, TripType},
};

/// Searches per check at most. With one SerpApi check per trip a day (the
/// default trip interval), a trip spends at most this many a day.
pub const SEARCHES_PER_CHECK: u32 = 3;
/// In a cache key, in place of a return date or a stay.
const ONE_WAY: &str = "one_way";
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

/// Live round trips, or one-way trips (`type` 2), on these dates, from
/// every origin to every destination.
fn flights(endpoint: &Url, query: &Query, dates: DatePair) -> Request {
    let origins = sorted(&query.origins);
    let destinations = sorted(&query.destinations);
    let out = dates.departure.to_string();
    let back = dates
        .back
        .map_or_else(|| ONE_WAY.to_owned(), |back| back.to_string());
    let code = query.currency.code();
    let mut url = endpoint.clone();
    url.query_pairs_mut()
        .append_pair("engine", "google_flights")
        .append_pair("type", if dates.back.is_some() { "1" } else { "2" })
        .append_pair("departure_id", &origins)
        .append_pair("arrival_id", &destinations)
        .append_pair("outbound_date", &out);
    if dates.back.is_some() {
        url.query_pairs_mut().append_pair("return_date", &back);
    }
    url.query_pairs_mut()
        .append_pair("currency", &code)
        .append_pair("hl", "en");
    let cache_key = format!("serpapi:flights:{origins}:{destinations}:{out}:{back}:{code}");
    narrowed(url, cache_key, query, false)
}

/// The coarse grid, when nothing is known yet.
fn calendar(endpoint: &Url, query: &Query) -> Vec<Request> {
    let (Some(origin), Some(destination)) = (query.origins.first(), query.destinations.first())
    else {
        return Vec::new();
    };
    let Some(stay) = query.stay_that_fits() else {
        return Vec::new();
    };
    let Some(last) = dates::last_departure(query.latest_return, stay) else {
        return Vec::new();
    };
    let route = (origin.as_str(), destination.as_str());
    let most = if query.filters.max_travel_minutes.is_some() {
        1
    } else {
        SEARCHES_PER_CHECK as usize
    };
    let mut slices = Vec::new();
    let mut start = query.earliest_departure;
    while start <= last && slices.len() < most {
        let end = dates::add_days(start, CALENDAR_DAYS - 1).map_or(last, |end| end.min(last));
        slices.push(calendar_slice(endpoint, query, route, stay, (start, end)));
        let Some(next) = dates::add_days(end, 1) else {
            break;
        };
        start = next;
    }
    slices
}

/// A calendar slice of round trips of `stay` days, or of one-way trips.
fn calendar_slice(
    endpoint: &Url,
    query: &Query,
    (origin, destination): (&str, &str),
    stay: u16,
    (start, end): (Date, Date),
) -> Request {
    let one_way = query.trip_type == TripType::OneWay;
    let (start, end) = (start.to_string(), end.to_string());
    let stay = if one_way {
        ONE_WAY.to_owned()
    } else {
        stay.to_string()
    };
    let code = query.currency.code();
    let mut url = endpoint.clone();
    url.query_pairs_mut()
        .append_pair("engine", "google_flights_calendar")
        .append_pair("type", if one_way { "2" } else { "1" })
        .append_pair("departure_id", origin)
        .append_pair("arrival_id", destination);
    if !one_way {
        url.query_pairs_mut().append_pair("round_trip_days", &stay);
    }
    url.query_pairs_mut()
        .append_pair("date_range_start", &start)
        .append_pair("date_range_end", &end)
        .append_pair("currency", &code)
        .append_pair("hl", "en");
    let cache_key = format!("serpapi:calendar:{origin}:{destination}:{start}:{end}:{stay}:{code}");
    narrowed(url, cache_key, query, true)
}

/// The request with the trip's filters and party added to the URL and the
/// cache key. Nothing is added without them, so the keys of a trip without
/// filters stay as they were. The calendar engine takes no travel time, and
/// is not sent the party: nothing says it prices one, so its price is taken
/// for one adult, as the other sources'.
fn narrowed(mut url: Url, mut cache_key: String, query: &Query, calendar: bool) -> Request {
    let filters = &query.filters;
    let mut params: Vec<(&str, String)> = Vec::new();
    // 1 is direct only, 2 one stop at most, 3 two stops at most.
    if let Some(stops) = filters.max_stops {
        params.push(("stops", (stops + 1).to_string()));
    }
    if let Some(minutes) = filters.max_travel_minutes.filter(|_| !calendar) {
        params.push(("max_duration", minutes.to_string()));
    }
    if !filters.blocked_airlines.is_empty() {
        params.push(("exclude_airlines", filters.blocked_airlines.join(",")));
    }
    if query.passengers > 1 && !calendar {
        params.push(("adults", query.passengers.to_string()));
    }
    for (name, value) in params {
        url.query_pairs_mut().append_pair(name, &value);
        cache_key.push_str(&format!(":{name}={value}"));
    }
    Request {
        cache_key,
        url,
        currency: query.currency,
        dates_only: calendar && filters.max_travel_minutes.is_some(),
    }
}

/// Codes joined by commas, sorted so the order of a trip's airports does
/// not make another search.
fn sorted(codes: &[String]) -> String {
    let mut codes = codes.to_vec();
    codes.sort();
    codes.join(",")
}
