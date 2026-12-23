use std::sync::Arc;

use axum::extract::FromRef;
use sqlx::SqlitePool;
use tokio::sync::Notify;
use url::Url;

use crate::{
    alerts::{Notifier, Schedule},
    auth::Auth,
    describe::Describer,
    providers::Explorer,
    trips::{MadeTrips, TripSettings},
};

/// What request handlers can reach.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub auth: Arc<Auth>,
    pub trips: Arc<TripSettings>,
    /// The trips made lately, for a request that comes again.
    pub made_trips: Arc<MadeTrips>,
    /// Wakes the price checker when a trip is due sooner than it planned.
    pub checker: Arc<Notify>,
    /// Sends alerts; none without `APPRISE_URL`.
    pub notifier: Option<Arc<Notifier>>,
    /// When the weekly summary goes out.
    pub digest: Arc<Schedule>,
    /// Explore's prices; none without Travelpayouts.
    pub explorer: Option<Arc<Explorer>>,
    /// Reads what people type about a trip; none without `DESCRIBE_API_KEY`.
    pub describer: Option<Arc<Describer>>,
}

impl AppState {
    pub fn new(db: SqlitePool, public_url: Option<&Url>) -> Self {
        Self {
            db,
            auth: Arc::new(Auth::new(public_url)),
            trips: Arc::default(),
            made_trips: Arc::default(),
            checker: Arc::default(),
            notifier: None,
            digest: Arc::default(),
            explorer: None,
            describer: None,
        }
    }

    pub fn with_trips(self, trips: TripSettings) -> Self {
        Self {
            trips: Arc::new(trips),
            ..self
        }
    }

    pub fn with_digest(self, digest: Schedule) -> Self {
        Self {
            digest: Arc::new(digest),
            ..self
        }
    }

    pub fn with_explorer(self, explorer: Option<Explorer>) -> Self {
        Self {
            explorer: explorer.map(Arc::new),
            ..self
        }
    }

    pub fn with_describer(self, describer: Option<Describer>) -> Self {
        Self {
            describer: describer.map(Arc::new),
            ..self
        }
    }

    pub fn with_notifier(self, notifier: Notifier) -> Self {
        Self {
            notifier: Some(Arc::new(notifier)),
            ..self
        }
    }
}

impl FromRef<AppState> for SqlitePool {
    fn from_ref(state: &AppState) -> Self {
        state.db.clone()
    }
}
