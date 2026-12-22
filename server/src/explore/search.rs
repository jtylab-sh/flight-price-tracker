//! What Explore asks, its rules, and the cheapest round trip per
//! destination among what the source gave.

use std::collections::HashSet;

use serde::{Deserialize, Deserializer, de::Error as _};
use time::{Date, Month};
use utoipa::IntoParams;

use crate::{
    dates,
    error::{AppError, Field, Rule},
    providers::{Filters, Quote},
    trips::validate::{MAX_AIRPORT_PAIRS, MAX_DAYS_AHEAD, MAX_STAY_DAYS, add, known_airports},
};

/// Where to, from these airports, in this month, for this stay.
#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct ExploreParams {
    /// IATA codes of the airports to leave from, any case, joined by
    /// commas: `MXP,LIN,BGY`. At most 12.
    #[param(example = "MXP,LIN,BGY")]
    origins: String,
    /// The month to leave in, `YYYY-MM`: not over, and starting within 365
    /// days. The way back may be in the next month.
    #[serde(deserialize_with = "month")]
    #[param(value_type = String, pattern = r"^\d{4}-\d{2}$", example = "2027-02")]
    month: Date,
    /// Days from departure to return, 1 to 30.
    #[param(minimum = 1, maximum = 30)]
    min_stay_days: u16,
    /// The longest stay, 1 to 30 days, not shorter than `minStayDays`.
    #[param(minimum = 1, maximum = 30)]
    max_stay_days: u16,
    /// The most a round trip may cost per person, in minor units of the
    /// server's currency (cents: 15000 is 150.00 EUR).
    #[param(minimum = 1)]
    max_price: Option<i64>,
    /// Direct flights only, both ways.
    #[serde(default)]
    direct: bool,
}

/// `YYYY-MM` as the first day of that month.
fn month<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Date, D::Error> {
    let text = String::deserialize(deserializer)?;
    let parsed = text.split_once('-').and_then(|(year, month)| {
        let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
        let year = year.parse().ok().filter(|_| text.len() == 7)?;
        Date::from_calendar_date(year, month, 1).ok()
    });
    parsed.ok_or_else(|| D::Error::custom("month: expected YYYY-MM"))
}

/// An Explore search that meets the rules.
#[derive(Debug)]
pub struct Search {
    pub origins: Vec<String>,
    /// The first day of the month.
    pub month: Date,
    /// The first day a trip may leave: the month's first, or today.
    first_departure: Date,
    /// The month's last day.
    last_departure: Date,
    min_stay_days: u16,
    max_stay_days: u16,
    max_price: Option<i64>,
    pub direct: bool,
}

impl Search {
    /// Checks the parameters, every broken rule at once.
    pub fn check(params: ExploreParams, today: Date) -> Result<Self, AppError> {
        let mut broken = Vec::new();
        let codes: Vec<String> = params
            .origins
            .split(',')
            .filter(|code| !code.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let origins = known_airports(Field::Origins, &codes, &mut broken);
        if origins.len() > MAX_AIRPORT_PAIRS {
            add(&mut broken, Field::Origins, Rule::TooMany);
        }
        let stays = 1..=MAX_STAY_DAYS;
        let (min, max) = (params.min_stay_days, params.max_stay_days);
        if !stays.contains(&min) {
            add(&mut broken, Field::MinStayDays, Rule::OutOfRange);
        }
        if !stays.contains(&max) {
            add(&mut broken, Field::MaxStayDays, Rule::OutOfRange);
        } else if stays.contains(&min) && max < min {
            add(&mut broken, Field::MaxStayDays, Rule::ShorterThanMin);
        }
        let last_departure = dates::next_month(params.month)
            .and_then(|next| dates::add_days(next, -1))
            .unwrap_or(params.month);
        if last_departure < today {
            add(&mut broken, Field::Month, Rule::InThePast);
        } else if dates::days_between(today, params.month) > MAX_DAYS_AHEAD {
            add(&mut broken, Field::Month, Rule::TooFarAhead);
        }
        if params.max_price.is_some_and(|price| price < 1) {
            add(&mut broken, Field::MaxPrice, Rule::OutOfRange);
        }
        if !broken.is_empty() {
            return Err(AppError::Rules(broken));
        }
        Ok(Self {
            origins,
            month: params.month,
            first_departure: params.month.max(today),
            last_departure,
            min_stay_days: min,
            max_stay_days: max,
            max_price: params.max_price,
            direct: params.direct,
        })
    }

    /// The cheapest round trip to each destination that fits the search and
    /// passes the account's blocked airlines (`left_out`), cheapest first;
    /// at the same price, the earlier departure, then the destination code.
    pub fn cheapest(&self, quotes: Vec<Quote>, left_out: Vec<String>) -> Vec<Quote> {
        let filters = Filters {
            max_stops: self.direct.then_some(0),
            blocked_airlines: left_out,
            ..Filters::default()
        };
        let stays = i64::from(self.min_stay_days)..=i64::from(self.max_stay_days);
        let mut fitting: Vec<Quote> = quotes
            .into_iter()
            .filter(|quote| {
                let stay = quote
                    .return_date
                    .map(|back| dates::days_between(quote.departure_date, back));
                self.origins.contains(&quote.origin)
                    && !self.origins.contains(&quote.destination)
                    && (self.first_departure..=self.last_departure).contains(&quote.departure_date)
                    && stay.is_some_and(|stay| stays.contains(&stay))
                    && self.max_price.is_none_or(|max| quote.price <= max)
                    && filters.passes(quote, false)
            })
            .collect();
        fitting.sort_by(|a, b| {
            let key = |quote: &Quote| (quote.price, quote.departure_date, quote.return_date);
            key(a)
                .cmp(&key(b))
                .then_with(|| a.destination.cmp(&b.destination))
        });
        let mut seen = HashSet::new();
        fitting.retain(|quote| seen.insert(quote.destination.clone()));
        fitting
    }
}
