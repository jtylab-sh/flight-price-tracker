use std::sync::Arc;

use axum::extract::FromRef;
use sqlx::SqlitePool;
use url::Url;

use crate::auth::Auth;

/// What request handlers can reach.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub auth: Arc<Auth>,
}

impl AppState {
    pub fn new(db: SqlitePool, public_url: Option<&Url>) -> Self {
        let auth = Arc::new(Auth::new(public_url));
        Self { db, auth }
    }
}

impl FromRef<AppState> for SqlitePool {
    fn from_ref(state: &AppState) -> Self {
        state.db.clone()
    }
}
