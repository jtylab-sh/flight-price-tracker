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
        travelpayouts::Travelpayouts,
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
    // One airport: fewer calls, a second apart.
    let mut query = madeira();
    query.origins.truncate(1);
    for (provider, body) in cases {
        server.reset().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let (mut engine, _) = engine(vec![provider]).await;
        let log = Log::capture();
        check(&mut engine, &query).await;
        let log = log.text();
        assert!(log.contains("No more"), "{log:.2000}");
        assert!(!log.contains('\u{1b}'), "{log:.2000}");
        for line in log.lines() {
            assert!(!line.starts_with("FORGED"), "{log:.2000}");
            assert!(line.len() < 1000, "{line:.2000}");
        }
    }
}

#[tokio::test]
async fn a_key_a_source_repeats_is_never_logged() {
    const KEY: &str = "SECRET0123456789abcdef";
    let server = MockServer::start().await;
    let day = Duration::from_secs(24 * 3600);
    let url = Url::parse(&server.uri()).unwrap();
    let serpapi = Serpapi::new(KEY, &url, capabilities(250, day)).unwrap();
    let travelpayouts = Travelpayouts::new(KEY, &url).unwrap();
    // Twice at the start, then where the cut at 200 characters splits it.
    let twice = format!("Invalid {KEY}, not {KEY}");
    let cut = [155, 160, 165, 170].map(|before| format!("{}{KEY}", "x".repeat(before)));
    for words in cut.into_iter().chain([twice]) {
        let failed = json!({ "search_metadata": { "status": "Error" }, "error": words });
        let currency = json!({ "success": true, "currency": words, "data": [] });
        let cases: [(&dyn Provider, _); 2] = [(&serpapi, failed), (&travelpayouts, currency)];
        for (provider, body) in cases {
            server.reset().await;
            Mock::given(method("GET"))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .mount(&server)
                .await;
            let request = &provider.plan(&madeira(), &[])[0];
            let error = provider.fetch(request).await.unwrap_err();
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains("SECRET"), "{shown}");
            assert!(shown.contains("[key]"), "{shown}");
        }
    }
}
