//! An option of a trip, as the API shows it.

use serde::Serialize;
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;

use crate::{
    airlines, dates,
    money::{Currency, Money},
    providers::{Quote, Source},
};

/// A trip a source offered: a round trip, a one-way or an open jaw.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceOption {
    pub origin: String,
    pub destination: String,
    /// Local date of the outbound flight.
    pub departure_date: Date,
    /// Local date of the return flight; null for a one-way.
    #[schema(required = true)]
    pub return_date: Option<Date>,
    /// The airport the return flight leaves from: the destination for a
    /// round trip, one of an open jaw's own; null for a one-way.
    #[schema(required = true)]
    pub return_origin: Option<String>,
    /// The airport the return flight lands at; null for a one-way.
    #[schema(required = true)]
    pub return_destination: Option<String>,
    /// Every ticket together, per person.
    pub price: Money,
    /// IATA code of the outbound airline.
    #[schema(required = true)]
    pub airline: Option<String>,
    /// The airline's name; null when the code is missing or unknown.
    #[schema(required = true)]
    pub airline_name: Option<String>,
    /// Outbound flight, for example `FR6672`.
    #[schema(required = true)]
    pub flight_number: Option<String>,
    /// The way back's airline and flight, when its source names them (a
    /// way back paired from a one-way fare); null otherwise.
    #[schema(required = true)]
    pub return_airline: Option<String>,
    #[schema(required = true)]
    pub return_airline_name: Option<String>,
    #[schema(required = true)]
    pub return_flight_number: Option<String>,
    #[schema(required = true)]
    pub stops_out: Option<u8>,
    #[schema(required = true)]
    pub stops_back: Option<u8>,
    #[schema(required = true)]
    pub duration_out_minutes: Option<u32>,
    #[schema(required = true)]
    pub duration_back_minutes: Option<u32>,
    /// The price source that found it. A Ryanair round trip is two one-way
    /// fares this server paired, not a fare Ryanair sells as a round trip.
    pub source: Source,
    /// Where to book it; when the trip is two tickets, the way out only.
    #[schema(required = true)]
    pub booking_url: Option<String>,
    /// Set when the trip is two separate tickets (an open jaw made of two
    /// one-way fares): the way back's own ticket. Null when one ticket
    /// covers the trip.
    #[schema(required = true)]
    pub return_ticket: Option<ReturnTicket>,
    /// When this server last fetched this price from the source.
    #[serde(with = "time::serde::rfc3339")]
    pub observed_at: OffsetDateTime,
}

/// The way back's ticket of a trip bought as two.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnTicket {
    /// Its part of the option's `price`.
    pub price: Money,
    /// Where to book it.
    #[schema(required = true)]
    pub booking_url: Option<String>,
}

impl ReturnTicket {
    pub fn new(
        price: Option<i64>,
        currency: Currency,
        booking_url: Option<String>,
    ) -> Option<Self> {
        Some(Self {
            price: Money {
                amount: price?,
                currency,
            },
            booking_url,
        })
    }
}

impl From<Quote> for PriceOption {
    fn from(quote: Quote) -> Self {
        let airline_name = quote.airline.as_deref().and_then(airlines::name);
        let return_airline_name = quote.return_airline.as_deref().and_then(airlines::name);
        let way_back = quote
            .way_back()
            .map(|(from, to)| (from.to_owned(), to.to_owned()));
        let (return_origin, return_destination) = way_back.unzip();
        let return_ticket = quote.return_ticket.and_then(|ticket| {
            ReturnTicket::new(Some(ticket.price), quote.currency, ticket.booking_url)
        });
        Self {
            origin: quote.origin,
            destination: quote.destination,
            departure_date: quote.departure_date,
            return_date: quote.return_date,
            return_origin,
            return_destination,
            price: Money {
                amount: quote.price,
                currency: quote.currency,
            },
            airline: quote.airline,
            airline_name: airline_name.map(str::to_owned),
            flight_number: quote.flight_number,
            return_airline: quote.return_airline,
            return_airline_name: return_airline_name.map(str::to_owned),
            return_flight_number: quote.return_flight_number,
            stops_out: quote.stops_out,
            stops_back: quote.stops_back,
            duration_out_minutes: quote.duration_out_minutes,
            duration_back_minutes: quote.duration_back_minutes,
            source: quote.source,
            booking_url: quote.booking_url,
            return_ticket,
            observed_at: dates::instant(quote.observed_at),
        }
    }
}
