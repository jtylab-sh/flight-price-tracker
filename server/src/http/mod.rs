mod api;
mod body;
mod csrf;
pub mod etag;
mod health;
mod path;
mod query;
mod static_files;

use std::path::Path;

use axum::{
    Router,
    extract::Request,
    http::{HeaderName, HeaderValue, header},
    middleware::map_request,
};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};
use tracing::{Span, field::Empty};

pub use api::write_spec;
pub use body::JsonBody;
pub use path::Id;
pub use query::QueryParams;

use crate::state::AppState;

const REQUEST_ID: &str = "x-request-id";

/// The whole HTTP app: the API under `/api`, the web app everywhere else.
/// The request id layers are outermost so the id exists before the span reads it.
/// Failures are logged once, by `AppError`, so the trace layer stays quiet about them.
pub fn app(state: AppState, web_dist: &Path) -> Router {
    api::router(state)
        .merge(static_files::router(web_dist))
        .layer(security_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(security_header(header::REFERRER_POLICY, "no-referrer"))
        .layer(security_header(
            header::CONTENT_SECURITY_POLICY,
            "frame-ancestors 'none'",
        ))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(request_span)
                .on_failure(()),
        )
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(map_request(drop_client_request_id))
}

// A client-sent id is not trusted: it would land in our logs unchecked.
async fn drop_client_request_id(mut request: Request) -> Request {
    request.headers_mut().remove(REQUEST_ID);
    request
}

fn security_header(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

// The path only: query strings may carry secrets. `user_id` is filled in
// once the session is known.
fn request_span(request: &Request) -> Span {
    let request_id = request
        .headers()
        .get(REQUEST_ID)
        .and_then(|id| id.to_str().ok())
        .unwrap_or_default();
    tracing::info_span!(
        "request",
        method = %request.method(),
        path = request.uri().path(),
        request_id,
        user_id = Empty,
    )
}
