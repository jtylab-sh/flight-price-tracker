//! Searches cost money: a check never sends one twice, whatever became of it.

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
};

#[tokio::test]
async fn a_lost_search_is_not_sent_again() {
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
}

#[tokio::test]
async fn a_failed_search_is_not_sent_again_and_does_not_count_against_the_caps() {
    // A refused search (400) is that search's alone: the check's other one is sent.
    for (status, searches) in [(500, 1), (502, 1), (503, 1), (429, 1), (401, 1), (400, 2)] {
        let server = MockServer::start().await;
        let failed = ResponseTemplate::new(status).insert_header("retry-after", "0");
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
        assert_eq!(used[&Source::Serpapi], usage::Used::default(), "{status}");
    }
}
