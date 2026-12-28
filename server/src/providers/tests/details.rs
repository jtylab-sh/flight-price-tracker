//! A source's own words in the log: short, and on our line.

use std::time::Duration;

use serde_json::json;
use url::Url;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::{check, engine};
use crate::{
    providers::{
        Provider,
        serpapi::{Serpapi, capabilities},
        testing::{madeira, travelpayouts},
    },
    testing::Log,
};

#[tokio::test]
async fn what_a_source_writes_is_cut_and_cannot_forge_a_log_line() {
    let server = MockServer::start().await;
    let day = Duration::from_secs(24 * 3600);
    let url = Url::parse(&server.uri()).unwrap();
    let serpapi = || Serpapi::new("test-key", &url, capabilities(250, day)).unwrap();
    let words = format!("No more\nFORGED line\u{1b}[2J{}", "x".repeat(100_000));
    let failed = json!({ "search_metadata": { "status": "Error" }, "error": words });
    let currency = json!({ "success": true, "currency": words, "data": [] });
    let shape = json!({ "success": words });
    let cases: [(Box<dyn Provider>, _); 3] = [
        (Box::new(serpapi()), failed),
        (travelpayouts(&server.uri()), currency),
        (travelpayouts(&server.uri()), shape),
    ];
    for (provider, body) in cases {
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let (mut engine, _) = engine(vec![provider]).await;
        let log = Log::capture();
        check(&mut engine, &madeira()).await;
        let log = log.text();
        assert!(log.contains("No more"), "{log:.2000}");
        assert!(!log.contains('\u{1b}'), "{log:.2000}");
        for line in log.lines() {
            assert!(!line.starts_with("FORGED"), "{log:.2000}");
            assert!(line.len() < 1000, "{line:.2000}");
        }
    }
}
