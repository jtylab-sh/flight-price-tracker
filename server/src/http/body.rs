use std::time::Duration;

use axum::{
    Json,
    extract::{FromRequest, Request},
    http::StatusCode,
};
use serde::de::DeserializeOwned;
use tokio::time::timeout;

use crate::error::AppError;

/// How long a client may take to send a body. The largest is 32 KB, and the
/// web app itself gives up after 25 seconds. For the whole body, not for each
/// piece: one byte now and then would keep the connection for hours.
const BODY_TIME: Duration = Duration::from_secs(30);

/// A JSON request body whose rejections are problem responses too.
pub struct JsonBody<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, AppError> {
        let Json(value) = timeout(BODY_TIME, Json::<T>::from_request(request, state))
            .await
            .map_err(|_| AppError::BadBody {
                status: StatusCode::REQUEST_TIMEOUT,
                detail: "the request body took too long to arrive".to_owned(),
            })?
            .map_err(|rejection| AppError::BadBody {
                status: rejection.status(),
                detail: rejection.body_text(),
            })?;
        Ok(Self(value))
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use axum::{body::Body, http::header, response::IntoResponse};
    use futures_util::stream;
    use serde_json::Value;
    use tokio::time::sleep;

    use super::*;

    /// The answer to a body that comes one byte every `pause`.
    async fn dribbled(text: &'static str, pause: Duration) -> Result<Value, StatusCode> {
        let bytes = stream::unfold(text, move |left| async move {
            sleep(pause).await;
            let (byte, rest) = left.split_at_checked(1)?;
            Some((Ok::<_, Infallible>(byte), rest))
        });
        let request = Request::post("/")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from_stream(bytes))
            .unwrap();
        let read = JsonBody::from_request(request, &()).await;
        read.map(|JsonBody(value)| value)
            .map_err(|error| error.into_response().status())
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_that_dribbles_in_is_given_up() {
        let slow = dribbled("[1, 2]", Duration::from_secs(4)).await;
        assert_eq!(slow, Ok(serde_json::json!([1, 2])));
        let too_slow = dribbled("[1, 2]", Duration::from_secs(10)).await;
        assert_eq!(too_slow, Err(StatusCode::REQUEST_TIMEOUT));
    }
}
