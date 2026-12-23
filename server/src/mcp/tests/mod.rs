mod at_once;
mod tools;

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;
use url::Url;

use super::{BODY_LIMIT, PATH};
use crate::{
    airports, db,
    http::app,
    state::AppState,
    testing::{body_json, new_key, send, signed_in},
    trips::TripSettings,
};

/// A server with a price source, and Ada signed in.
async fn ada() -> (Router, SqlitePool, String) {
    ada_at("sqlite::memory:").await
}

/// The same with the database at `url`.
async fn ada_at(url: &str) -> (Router, SqlitePool, String) {
    airports::init().unwrap();
    let db = db::connect(url).await.unwrap();
    let settings = TripSettings {
        price_source: true,
        ..TripSettings::default()
    };
    let public_url = Url::parse("https://flights.example.com").unwrap();
    let state = AppState::new(db.clone(), Some(&public_url)).with_trips(settings);
    let app = app(state, Path::new("missing"));
    let cookie = signed_in(&app, &db, "ada").await;
    (app, db, cookie)
}

/// A request as a client sends it, with these headers besides the usual.
async fn post(app: &Router, headers: &[(&str, &str)], message: Value) -> Response {
    let mut request = Request::post(PATH)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::HOST, "flights.example.com");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::from(message.to_string())).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

/// One request of the 2026-07-28 protocol: no handshake, everything it
/// needs in it.
async fn ask(app: &Router, key: &str, method: &str, mut params: Value) -> Value {
    let version = "2026-07-28";
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let bearer = format!("Bearer {key}");
    let name = params["name"].as_str().unwrap_or_default().to_owned();
    let mut headers = vec![
        ("authorization", bearer.as_str()),
        ("mcp-protocol-version", version),
        ("mcp-method", method),
    ];
    if !name.is_empty() {
        headers.push(("mcp-name", &name));
    }
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    body_json(post(app, &headers, message).await).await
}

/// Calls a tool: its data, once it worked, which its text holds too.
pub async fn call(app: &Router, key: &str, name: &str, arguments: Value) -> Value {
    let params = json!({ "name": name, "arguments": arguments });
    let result = ask(app, key, "tools/call", params).await["result"].take();
    assert_eq!(result["isError"], false, "{name}: {result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    let data = result["structuredContent"].clone();
    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), data);
    data
}

/// Calls a tool that must refuse: its words.
async fn refused(app: &Router, key: &str, name: &str, arguments: Value) -> String {
    let params = json!({ "name": name, "arguments": arguments });
    let result = ask(app, key, "tools/call", params).await["result"].take();
    assert_eq!(result["isError"], true, "{name}: {result}");
    result["content"][0]["text"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn clients_of_both_protocol_eras_connect() {
    let (app, _, ada) = ada().await;
    let key = new_key(&app, &ada, "read").await;

    let discovered = ask(&app, &key, "server/discover", json!({})).await;
    let discovered = &discovered["result"];
    assert_eq!(discovered["resultType"], "complete", "{discovered}");
    let versions = discovered["supportedVersions"].as_array().unwrap();
    assert!(versions.contains(&json!("2026-07-28")));

    let bearer = format!("Bearer {key}");
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": { "name": "test", "version": "1" },
    }});
    let auth = [("authorization", bearer.as_str())];
    let welcome = post(&app, &auth, hello).await;
    assert_eq!(welcome.status(), StatusCode::OK);
    assert_eq!(welcome.headers()[header::CACHE_CONTROL], "no-store");
    assert!(!welcome.headers().contains_key("mcp-session-id"));
    let welcome = body_json(welcome).await["result"].take();
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["name"], "flight-price-tracker");
    assert!(welcome["instructions"].as_str().unwrap().contains("trip"));
    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let legacy = [auth[0], ("mcp-protocol-version", "2025-06-18")];
    let accepted = post(&app, &legacy, ready).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let listed = body_json(post(&app, &legacy, list).await).await;
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_key_sees_the_tools_of_its_kind() {
    let (app, _, ada) = ada().await;
    let reads = ["find_airports", "list_trips", "get_trip"];
    let writes = ["create_trip", "change_trip", "check_trip"];
    for (kind, expected) in [
        ("read", reads.to_vec()),
        ("change", [reads, writes].concat()),
    ] {
        let key = new_key(&app, &ada, kind).await;
        let listed = ask(&app, &key, "tools/list", json!({})).await["result"].take();
        let tools = listed["tools"].as_array().unwrap();
        let names: Vec<_> = tools.iter().map(|tool| &tool["name"]).collect();
        assert_eq!(names, expected);
        assert_eq!(listed["cacheScope"], "private");
        for tool in tools {
            let reading = reads.contains(&tool["name"].as_str().unwrap());
            assert_eq!(tool["annotations"]["readOnlyHint"], reading, "{tool}");
            assert_eq!(tool["inputSchema"]["type"], "object");
            // Every object in it says that it refuses unknown fields.
            let schema = tool["inputSchema"].to_string();
            let count = |part| schema.matches(part).count();
            let (objects, closed) = (r#""type":"object""#, r#""additionalProperties":false"#);
            assert_eq!(count(objects), count(closed), "{schema}");
            // On its own: nothing points into the OpenAPI document.
            assert!(!tool.to_string().contains("$ref"), "{tool}");
        }
    }
}

#[tokio::test]
async fn a_body_over_the_limit_is_refused() {
    let (app, _, ada) = ada().await;
    let bearer = format!("Bearer {}", new_key(&app, &ada, "read").await);
    let auth = [("authorization", bearer.as_str())];
    let id = "x".repeat(BODY_LIMIT);
    let big = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/list" });
    let refused = post(&app, &auth, big).await;
    assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn it_takes_a_key_and_nothing_else() {
    let (app, _, ada) = ada().await;
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    for sent in [
        vec![],
        vec![("cookie", ada.as_str())],
        vec![("authorization", "Bearer fpt_wrong")],
    ] {
        let response = post(&app, &sent, list.clone()).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{sent:?}");
        assert_eq!(response.headers()[header::WWW_AUTHENTICATE], "Bearer");
    }
    let bearer = format!("Bearer {}", new_key(&app, &ada, "read").await);
    let auth = ("authorization", bearer.as_str());
    let evil = post(
        &app,
        &[auth, ("origin", "https://evil.example")],
        list.clone(),
    )
    .await;
    assert_eq!(evil.status(), StatusCode::FORBIDDEN);
    let ours = [auth, ("origin", "https://flights.example.com")];
    assert_eq!(post(&app, &ours, list).await.status(), StatusCode::OK);

    // No stream to listen on: older clients ask, and go on without one.
    let stream = Request::get(PATH)
        .header(header::AUTHORIZATION, &bearer)
        .body(Body::empty())
        .unwrap();
    let stream = app.clone().oneshot(stream).await.unwrap();
    assert_eq!(stream.status(), StatusCode::METHOD_NOT_ALLOWED);

    let server = send(&app, "GET", "/api/server", &ada, Value::Null).await;
    let url = "https://flights.example.com/api/mcp";
    assert_eq!(body_json(server).await["mcpUrl"], url);
}
