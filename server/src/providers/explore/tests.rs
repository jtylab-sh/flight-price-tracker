use time::macros::date;

use super::*;
use crate::{
    db,
    providers::testing::{calls, losing},
};

#[tokio::test]
async fn the_last_call_of_the_hour_is_not_sent_again_when_it_is_lost() {
    let (source, got) = losing(&[(Duration::ZERO, 0)], "{}").await;
    let explorer = Explorer::new("token", &Url::parse(&source).unwrap()).unwrap();
    for _ in 1..CALLS_PER_HOUR {
        explorer.limiter.take(1, Instant::now()).unwrap();
    }
    let db = db::connect("sqlite::memory:").await.unwrap();
    let month = date!(2027 - 02 - 01);
    let answer = explorer.round_trips(&db, 1, "MXP", month, Currency::Eur, false);
    let error = answer.await.unwrap_err();
    assert!(matches!(error, AppError::Unavailable { .. }), "{error:?}");
    assert_eq!(calls(&got), 1);
}
