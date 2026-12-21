use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::{Connection, SqlitePool};
use utoipa::ToSchema;

use crate::error::{AppError, Problem};

#[derive(Serialize, ToSchema)]
pub struct Health {
    status: &'static str,
}

/// Answers when the server is up and the database responds.
#[utoipa::path(
    get,
    path = "/api/health",
    tag = "system",
    responses(
        (status = OK, description = "The server and its database are up", body = Health),
        (status = INTERNAL_SERVER_ERROR, description = "The database does not answer", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub async fn health(State(db): State<SqlitePool>) -> Result<Json<Health>, AppError> {
    db.acquire().await?.ping().await?;
    Ok(Json(Health { status: "ok" }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
    };
    use sqlx::SqlitePool;
    use tower::ServiceExt;

    use crate::{db, http::app, state::AppState};

    async fn get_health(db: SqlitePool) -> axum::response::Response {
        let request = Request::get("/api/health").body(Body::empty()).unwrap();
        app(AppState::new(db, None), Path::new("missing"))
            .oneshot(request)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn healthy_when_database_answers() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        let response = get_health(db).await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "private");
        assert!(response.headers().contains_key("x-request-id"));
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(&body[..], br#"{"status":"ok"}"#);
    }

    #[tokio::test]
    async fn problem_when_database_is_gone() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db.close().await;
        let response = get_health(db).await;

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
    }
}
