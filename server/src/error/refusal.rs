//! Stable codes for why a valid request was refused, so the web app can word
//! them in every language; `detail` stays the English fallback.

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
    /// The server read as many texts as it may: for the account in a day, or
    /// for everybody this month.
    ReadingsUsed,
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
            Self::ReadingsUsed => "no readings left for now, try again later",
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
