//! Sources for tests: the real ones at a mock server's address, and a fake.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use sqlx::SqlitePool;
use time::Date;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::sleep,
};
use url::Url;

use super::{
    Answer, BoxFuture, Capabilities, CheckFailure, DatePair, FetchError, Limits, Provider, Query,
    Quote, Request, Source, TripType,
};
pub use super::{
    explore::checked_quote,
    query::tests::{madeira, tokyo},
    travelpayouts::tests::{SAMPLE, quotes as travelpayouts_quotes},
};
use crate::{dates, money::Currency};

/// `query` as a one-way trip.
pub fn one_way(query: Query) -> Query {
    Query {
        trip_type: TripType::OneWay,
        min_stay_days: 0,
        max_stay_days: 0,
        ..query
    }
}

/// The searches counted for SerpApi from the day `started` to today: midnight
/// may fall between a search and this.
pub async fn searches_since(db: &SqlitePool, started: Date) -> i64 {
    let sql = "SELECT COALESCE(SUM(calls), 0) FROM source_usage
        WHERE source = 'serpapi' AND day BETWEEN ?1 AND ?2";
    let counted = sqlx::query_scalar(sql).bind(started).bind(dates::today());
    counted.fetch_one(db).await.unwrap()
}

/// The dates of a round trip.
pub fn pair(departure: Date, back: Date) -> DatePair {
    DatePair {
        departure,
        back: Some(back),
    }
}

/// A round trip from Malpensa to Madeira that says nothing but its price.
pub fn quote(source: Source, out: Date, back: Date, price: i64) -> Quote {
    Quote {
        origin: "MXP".into(),
        destination: "FNC".into(),
        departure_date: out,
        return_date: Some(back),
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price,
        currency: Currency::Eur,
        airline: None,
        other_airlines: Vec::new(),
        flight_number: None,
        stops_out: None,
        stops_back: None,
        duration_out_minutes: None,
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source,
        booking_url: None,
    }
}

/// Travelpayouts at a mock server's address.
pub fn travelpayouts(base_url: &str) -> Box<dyn Provider> {
    let base_url = Url::parse(base_url).unwrap();
    Box::new(super::travelpayouts::Travelpayouts::new("test-token", &base_url).unwrap())
}

/// Ryanair at a mock server's address.
pub fn ryanair(base_url: &str) -> Box<dyn Provider> {
    let base_url = Url::parse(base_url).unwrap();
    Box::new(super::ryanair::Ryanair::new(&base_url).unwrap())
}

/// The address of a source that loses its first calls, and the calls it got.
/// For each of `lost` it waits, sends that many bytes of its answer and
/// closes the connection. Later calls get all of `body`.
pub async fn losing(lost: &'static [(Duration, usize)], body: &str) -> (String, Arc<AtomicU32>) {
    let source = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", source.local_addr().unwrap());
    let length = body.len();
    let answer = format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\n\r\n{body}");
    let calls = Arc::new(AtomicU32::new(0));
    let got = Arc::clone(&calls);
    tokio::spawn(async move {
        let whole = (Duration::ZERO, answer.len());
        for (wait, sent) in lost.iter().copied().chain(std::iter::repeat(whole)) {
            let (mut connection, _) = source.accept().await.unwrap();
            assert_ne!(connection.read(&mut [0; 4096]).await.unwrap(), 0);
            got.fetch_add(1, Ordering::SeqCst);
            sleep(wait).await;
            let answer = &answer.as_bytes()[..sent];
            connection.write_all(answer).await.unwrap();
        }
    });
    (address, calls)
}

/// A source that answers every request the same way, without a cache,
/// counting its calls and keeping the round trips it was told are promising.
pub struct Fake {
    pub source: Source,
    pub limits: Option<Limits>,
    /// Requests per check, with cache keys starting with `key`.
    pub requests: usize,
    pub key: String,
    pub reply: Result<Vec<Quote>, FetchError>,
    pub calls: Arc<AtomicU32>,
    pub promising: Arc<Mutex<Vec<DatePair>>>,
    /// What its first answer waits for.
    pub meanwhile: Mutex<Option<BoxFuture<'static, ()>>>,
}

impl Fake {
    pub fn answering(source: Source, quotes: Vec<Quote>) -> Self {
        Self {
            source,
            limits: None,
            requests: 1,
            key: source.as_str().to_owned(),
            reply: Ok(quotes),
            calls: Arc::default(),
            promising: Arc::default(),
            meanwhile: Mutex::default(),
        }
    }

    /// The same, its first answer only once `meanwhile` is over.
    pub fn after(self, meanwhile: impl Future<Output = ()> + Send + 'static) -> Self {
        Self {
            meanwhile: Mutex::new(Some(Box::pin(meanwhile))),
            ..self
        }
    }

    pub fn failing(source: Source, failure: CheckFailure, retry_after: Option<Duration>) -> Self {
        let error = FetchError {
            retry_after,
            ..FetchError::new(failure, "fake failure")
        };
        Self::refusing(source, error)
    }

    pub fn refusing(source: Source, error: FetchError) -> Self {
        Self {
            reply: Err(error),
            ..Self::answering(source, Vec::new())
        }
    }

    /// Its calls so far, also once it is in an engine.
    pub fn counter(&self) -> Arc<AtomicU32> {
        Arc::clone(&self.calls)
    }
}

/// The calls a fake made.
pub fn calls(counter: &AtomicU32) -> u32 {
    counter.load(Ordering::SeqCst)
}

impl Provider for Fake {
    fn source(&self) -> Source {
        self.source
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            min_call_gap: Duration::ZERO,
            fresh_for: Duration::ZERO,
            no_data_for: Duration::ZERO,
            stale_after: Duration::from_secs(48 * 3600),
            limits: self.limits,
            open_jaw: true,
        }
    }

    fn plan(&self, query: &Query, promising: &[DatePair]) -> Vec<Request> {
        *self.promising.lock().unwrap() = promising.to_vec();
        let url = Url::parse("http://fake.invalid/").unwrap();
        (0..self.requests)
            .map(|index| Request {
                cache_key: format!("{}:{index}", self.key),
                url: url.clone(),
                currency: query.currency,
                dates_only: false,
            })
            .collect()
    }

    fn fetch<'a>(&'a self, _request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let meanwhile = self.meanwhile.lock().unwrap().take();
        Box::pin(async move {
            if let Some(meanwhile) = meanwhile {
                meanwhile.await;
            }
            self.reply.clone().map(|quotes| Answer {
                quotes,
                legs: Vec::new(),
            })
        })
    }
}
