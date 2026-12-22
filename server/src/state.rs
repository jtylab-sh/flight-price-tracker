use std::sync::Arc;

use axum::extract::FromRef;
use sqlx::SqlitePool;
use tokio::sync::Notify;
use url::Url;

use crate::{alerts::Notifier, auth::Auth, trips::TripSettings};

/// What request handlers can reach.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub auth: Arc<Auth>,
    pub trips: Arc<TripSettings>,
    /// Wakes the price checker when a trip is due sooner than it planned.
    pub checker: Arc<Notify>,
    /// Sends alerts; none without `APPRISE_URL`.
    pub notifier: Option<Arc<Notifier>>,
}

impl AppState {
    pub fn new(db: SqlitePool, public_url: Option<&Url>) -> Self {
        Self {
            db,
            auth: Arc::new(Auth::new(public_url)),
            trips: Arc::default(),
            checker: Arc::default(),
            notifier: None,
        }
    }

    pub fn with_trips(self, trips: TripSettings) -> Self {
        Self {
            trips: Arc::new(trips),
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
