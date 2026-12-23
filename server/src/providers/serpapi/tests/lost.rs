//! A search lost on the way: SerpApi may have run it, and billed it.

use std::time::Duration;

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
