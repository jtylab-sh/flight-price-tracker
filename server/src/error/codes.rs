//! Stable codes in problem answers, so the web app can word them in every
//! language; `detail` stays the English fallback.

use serde::Serialize;
use utoipa::ToSchema;

/// Why a valid request was refused (`409`, `429`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// No configured price source prices the trip's type (none at all, or
    /// an open jaw with SerpApi only), so it is not checked.
    NoPriceSource,
    TripPaused,
    /// No departure of the trip can still happen.
    TripOver,
    /// The account has as many trips as the server allows.
    TooManyTrips,
    /// The trip was checked less than the check-now gap ago.
    CheckedRecently,
    /// The trip's last checks failed; the next try is scheduled.
    RetryScheduled,
    /// The account's immediate checks for this hour are used up.
    HourlyChecksUsed,
    /// The account's Explore searches asked the price source too often this
    /// hour.
    ExploreCallsUsed,
    /// The server has no Apprise (`APPRISE_URL`), so it sends no alerts.
    AlertsOff,
    /// The account has no notification URLs to send to.
    NoNotificationUrls,
    /// The account sent a test message or its digest a moment ago.
    TestSentRecently,
    /// No active trip of the account (not paused, not over) has the weekly
    /// digest on.
    NoActiveTrips,
    /// Another account has this username.
    UsernameTaken,
    /// The server needs at least one admin.
    LastAdmin,
    /// Passkeys need `PUBLIC_URL` set to the server's https address.
    PasskeysOff,
    /// The account has as many API keys as the server allows.
    TooManyApiKeys,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoPriceSource => "no price source on this server prices this trip",
            Self::TripPaused => "the trip is paused",
            Self::TripOver => "the trip is over: no departure can still happen",
            Self::TooManyTrips => "the account has as many trips as the server allows",
            Self::CheckedRecently => "the trip was checked a moment ago, try again later",
            Self::RetryScheduled => "the last checks failed and a retry is scheduled",
            Self::HourlyChecksUsed => "the immediate checks of this hour are used up",
            Self::ExploreCallsUsed => "too many searches this hour, try again later",
            Self::AlertsOff => "this server sends no alerts: it has no Apprise",
            Self::NoNotificationUrls => "the account has no notification URLs",
            Self::TestSentRecently => "a message was sent a moment ago, try again later",
            Self::NoActiveTrips => "no active trip has the weekly summary on",
            Self::UsernameTaken => "another account has this username",
            Self::LastAdmin => "the last admin cannot be removed",
            Self::PasskeysOff => {
                "passkeys are off: they need PUBLIC_URL set to the server's https address"
            }
            Self::TooManyApiKeys => "the account has as many API keys as the server allows",
        }
    }
}

/// A value that breaks a rule (`422`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct Violation {
    pub field: Field,
    pub code: Rule,
}

/// The request property a broken rule is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    TripType,
    Origins,
    Destinations,
    /// An open jaw's way back.
    ReturnOrigins,
    ReturnDestinations,
    EarliestDeparture,
    LatestReturn,
    MinStayDays,
    MaxStayDays,
    Name,
    CheckIntervalMinutes,
    MaxStops,
    MaxTravelMinutes,
    DepartureWeekdays,
    ReturnWeekdays,
    Passengers,
    /// The notification URLs.
    Urls,
    /// The blocked airlines.
    Airlines,
    /// Explore's month.
    Month,
    /// Explore's highest price.
    MaxPrice,
    /// An account's username: at setup, sign-in and with an invite.
    Username,
}

/// The rules of `/api/server`'s limits and of the trip rules in `docs/api.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// Empty, but at least one is needed.
    Required,
    UnknownAirport,
    /// The same airport is an origin and a destination.
    Overlap,
    /// More origin and destination pairs than the server allows.
    TooMany,
    /// Not one of the server's choices.
    NotAChoice,
    /// Longer than the server allows.
    TooLong,
    ControlCharacters,
    /// The last return day is not after the first departure day.
    ReturnBeforeDeparture,
    WindowTooLong,
    /// Outside the stay lengths the server allows.
    OutOfRange,
    /// The longest stay is shorter than the shortest.
    ShorterThanMin,
    /// The shortest stay does not fit in the window.
    StayLongerThanWindow,
    /// No trip of the shortest stay leaves today or later.
    InThePast,
    /// No dates in the window fit the trip's weekdays and stay.
    NoDates,
    /// The window starts further ahead than the server allows.
    TooFarAhead,
    /// Not of the form `scheme://...`, too long, or with spaces in it.
    NotAnAppriseUrl,
    /// A kind of Apprise URL this server refuses (generic webhooks).
    SchemeNotAllowed,
    /// More notification URLs than the server allows.
    TooManyUrls,
    /// Not the IATA code of an airline in service.
    UnknownAirline,
    /// The trip's type does not take it: a one-way's stay or return
    /// weekdays, return airports of a trip that is not an open jaw.
    NotForTripType,
    /// No price source on this server prices this kind of trip.
    NoPriceSource,
    /// A username with a character other than ASCII letters, digits, dot,
    /// underscore and hyphen.
    NotAllowedCharacters,
    /// A username that starts or ends with a dot, underscore or hyphen.
    PunctuationAtEnds,
}

impl Violation {
    /// The English text of the rule, for `detail`.
    pub fn message(self) -> &'static str {
        match (self.field, self.code) {
            (Field::MaxStops, Rule::NotAChoice) => "the most stops must be 0, 1 or 2",
            (Field::MaxTravelMinutes, Rule::OutOfRange) => {
                "the longest travel time must be 60 to 2880 minutes"
            }
            (Field::Passengers, Rule::OutOfRange) => "a trip is for 1 to 9 passengers",
            (Field::Origins, Rule::TooMany) => "explore takes at most 12 origins",
            (Field::ReturnOrigins, Rule::Required) => {
                "an open jaw needs the airports its way back leaves from"
            }
            (Field::ReturnOrigins, Rule::TooMany) => {
                "an open jaw can have at most 12 airport pairs out and back together"
            }
            (Field::ReturnOrigins, Rule::Overlap) => {
                "the way back cannot leave from one of the trip's origins"
            }
            (Field::ReturnDestinations, Rule::Overlap) => {
                "the way back cannot land at a destination or where it leaves"
            }
            (Field::MinStayDays | Field::MaxStayDays, Rule::Required) => {
                "a round trip or an open jaw needs a stay length"
            }
            (Field::MinStayDays | Field::MaxStayDays, Rule::NotForTripType) => {
                "a one-way has no stay length"
            }
            (Field::ReturnWeekdays, Rule::NotForTripType) => "a one-way has no return days",
            (Field::Month, Rule::InThePast) => "the month is over",
            (Field::Month, Rule::TooFarAhead) => "the month must start within 365 days",
            (Field::MaxPrice, Rule::OutOfRange) => "the highest price must be above 0",
            (Field::Username, Rule::Required) => "the username is empty",
            (Field::Username, Rule::TooLong) => "the username can have at most 64 characters",
            _ => self.code.message(),
        }
    }
}

impl Rule {
    fn message(self) -> &'static str {
        match self {
            Self::Required => "a trip needs at least one origin and one destination",
            Self::UnknownAirport => "unknown airport code",
            Self::Overlap => "an airport cannot be both an origin and a destination",
            Self::TooMany => "a trip can have at most 12 origin and destination pairs",
            Self::NotAChoice => "the check interval must be one of the server's choices",
            Self::TooLong => "the name can have at most 100 characters",
            Self::ControlCharacters => "the name cannot contain control characters",
            Self::ReturnBeforeDeparture => {
                "the last return day must come after the first departure day"
            }
            Self::WindowTooLong => "the window can be at most 186 days",
            Self::OutOfRange => "a stay must be 1 to 30 days",
            Self::ShorterThanMin => "the longest stay cannot be shorter than the shortest",
            Self::StayLongerThanWindow => "the shortest stay does not fit in the window",
            Self::InThePast => {
                "the window is over: no trip of the shortest stay leaves today or later"
            }
            Self::NoDates => "no dates in the window fit the weekdays and the stay",
            Self::TooFarAhead => "the window must start within 365 days",
            Self::NotAnAppriseUrl => "not an Apprise URL of the form scheme://...",
            Self::SchemeNotAllowed => "generic webhook URLs (json, xml, form, apprise) are refused",
            Self::TooManyUrls => "at most 10 notification URLs",
            Self::UnknownAirline => "unknown airline code",
            Self::NotForTripType => "only an open jaw has return airports",
            Self::NoPriceSource => "no price source on this server prices this kind of trip",
            Self::NotAllowedCharacters => {
                "a username has only letters a to z, digits, dots, underscores and hyphens"
            }
            Self::PunctuationAtEnds => "a username starts and ends with a letter or digit",
        }
    }
}

/// The messages of the rules broken, each once, for `detail`.
pub fn messages(violations: &[Violation]) -> String {
    let mut messages: Vec<&str> = Vec::new();
    for violation in violations {
        let message = violation.message();
        if !messages.contains(&message) {
            messages.push(message);
        }
    }
    messages.join("; ")
}
