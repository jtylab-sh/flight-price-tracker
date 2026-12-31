//! Searches cost money: a check never sends one twice, and each one sent
//! counts against the caps, whatever became of it.

use std::{collections::HashSet, time::Duration};

use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::{FLIGHTS, provider};
use crate::{
    dates,
    providers::{
        CheckFailure, Source,
        testing::{calls, losing, madeira},
        tests::{check, engine},
        usage,
    },
    testing::{assert_about, away_from_midnight},
};

#[tokio::test]
async fn a_lost_search_is_not_sent_again() {
    away_from_midnight(async || {
        let dropped: &[_] = &[(Duration::ZERO, 0)];
        let halfway: &[_] = &[(Duration::ZERO, 200)];
        for lost in [dropped, halfway] {
            let (source, got) = losing(lost, FLIGHTS).await;
            let (mut engine, db) = engine(vec![Box::new(provider(&source))]).await;
            let checked = check(&mut engine, &madeira()).await;
            assert_eq!(checked.failure(), Some(CheckFailure::Unreachable));
            assert_eq!((checked.calls, calls(&got)), (1, 1));
            let used = usage::used(&db, dates::today()).await.unwrap();
            assert_eq!(used[&Source::Serpapi].today, 1);
        }
    })
    .await;
}

#[tokio::test]
async fn a_failed_search_is_not_sent_again_and_counts_against_the_caps() {
    away_from_midnight(async || {
        let error = r#"{"search_metadata": {"status": "Error"}}"#;
        // A refused search (400, or 200 with that error) is that search's alone:
        // the check's other one is sent.
        let single = [500, 502, 503, 429, 401].map(|status| (status, 1));
        for (status, searches) in single.into_iter().chain([(400, 2), (200, 2)]) {
            let server = MockServer::start().await;
            let failed = ResponseTemplate::new(status).insert_header("retry-after", "0");
            let failed = failed.set_body_string(error);
            let search = Mock::given(method("GET")).respond_with(failed);
            search.mount(&server).await;
            let (mut engine, db) = engine(vec![Box::new(provider(&server.uri()))]).await;

            let checked = check(&mut engine, &madeira()).await;
            assert!(checked.failure().is_some(), "{status}");
            let sent = server.received_requests().await.unwrap();
            let different: HashSet<_> = sent.iter().map(|search| &search.url).collect();
            assert_eq!(
                (sent.len(), different.len()),
                (searches, searches),
                "{status}"
            );
            let used = usage::used(&db, dates::today()).await.unwrap();
            assert_eq!(used[&Source::Serpapi].today, checked.calls, "{status}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_used_up_plan_waits_a_day_and_an_error_as_long_as_it_asked() {
    // A 429 may mean the month's searches are used up: asked again after
    // the few seconds it names, every trip would spend a search on it.
    for (status, asked, held) in [(429, "5", 24 * 3600), (503, "7200", 2 * 3600)] {
        let server = MockServer::start().await;
        let failed = ResponseTemplate::new(status).insert_header("retry-after", asked);
        let search = Mock::given(method("GET")).respond_with(failed);
        search.expect(1).mount(&server).await;
        let (mut engine, _) = engine(vec![Box::new(provider(&server.uri()))]).await;

        let checked = check(&mut engine, &madeira()).await;
        let hold = checked.report[0].hold.expect("held for the whole server");
        assert_about(hold.until.unix_timestamp() - dates::now(), held);
        // The next trip does not ask it.
        assert_eq!(check(&mut engine, &madeira()).await.calls, 0, "{status}");
    }
}
