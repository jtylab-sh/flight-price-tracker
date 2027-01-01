//! The MCP server: a few tools that let an agent (Claude, or any MCP
//! client) find airports and work with its person's trips. One endpoint,
//! Streamable HTTP without sessions, an API key instead of a sign-in. The
//! protocol itself is rmcp's, the official SDK.

mod schema;
mod tools;

#[cfg(test)]
pub mod tests;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    extract::{Request, State},
    http::StatusCode,
    response::Response,
    routing::{MethodRouter, post},
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListToolsResult,
        PaginatedRequestParams, ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use tower_http::timeout::TimeoutLayer;

use crate::{auth::KeyHolder, error::AppError, state::AppState};

pub const PATH: &str = "/api/mcp";
/// The largest call is a trip: a few short lists and strings.
const BODY_LIMIT: usize = 64 * 1024;
/// Every tool answers in moments, from the database, and rmcp answers for
/// one that panics. Without a limit a tool that hangs, or a body that never
/// arrives in full, would hold its connection for ever.
const TIME_LIMIT: Duration = Duration::from_secs(30);

/// What a client tells its model about the server as a whole.
const INSTRUCTIONS: &str = "\
Flight Price Tracker watches the flight prices of trips a person wants to take and alerts them \
when a price drops. A trip has airports (IATA codes), a window of dates and a length of stay; \
the server checks its prices every few hours and keeps the cheapest options. To add a trip: \
find_airports for the codes, create_trip, then get_trip a minute or two later for the first \
prices. Times are UTC. Nothing here books a flight or deletes a trip: tickets are bought at an \
option's bookingUrl, trips are deleted in the app.";

/// Where agents connect, when the server knows its address.
pub fn url(state: &AppState) -> Option<String> {
    let origin = state.auth.public_origin.as_ref()?;
    Some(format!("{origin}{PATH}"))
}

pub fn endpoint() -> MethodRouter<AppState> {
    let limit = TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, TIME_LIMIT);
    post(serve)
        .fallback(async || AppError::MethodNotAllowed)
        .layer(limit)
}

/// Answers one MCP request. `Origin` was checked before, as for every
/// write (`http/csrf.rs`). The SDK's own list of allowed hosts is off: a
/// self-hosted server has whatever name its owner gave it, and a page that
/// got here by DNS rebinding has no key.
async fn serve(State(state): State<AppState>, holder: KeyHolder, request: Request) -> Response {
    let agent = Agent { state, holder };
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(BODY_LIMIT)
        .disable_allowed_hosts();
    let sessions = Arc::new(NeverSessionManager::default());
    let service = StreamableHttpService::new(move || Ok(agent.clone()), sessions, config);
    service.handle(request).await.map(Body::new)
}

/// The server as one key sees it.
#[derive(Clone)]
struct Agent {
    state: AppState,
    holder: KeyHolder,
}

impl ServerHandler for Agent {
    fn get_info(&self) -> ServerConfig {
        let server = Implementation::new("flight-price-tracker", env!("CARGO_PKG_VERSION"))
            .with_title("Flight Price Tracker");
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(server)
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let open = tools::all()
            .into_iter()
            .filter(|(kind, _)| *kind <= self.holder.kind);
        let tools = open.map(|(_, tool)| tool).collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let known = tools::all()
            .into_iter()
            .find(|(_, tool)| tool.name == request.name);
        let Some((kind, _)) = known else {
            return Err(ErrorData::invalid_params("no such tool", None));
        };
        let arguments = request.arguments.unwrap_or_default();
        let answer = if self.holder.kind < kind {
            Err(AppError::ReadOnlyKey)
        } else {
            tools::call(&self.state, self.holder.user.id, &request.name, arguments).await
        };
        let result = answer.map_or_else(|error| tools::refusal(&error), CallToolResult::structured);
        Ok(result.into())
    }
}
