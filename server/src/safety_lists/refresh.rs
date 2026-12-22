//! Keeps the stored lists current: every `SAFETY_LIST_REFRESH_DAYS` the
//! server downloads each official page and the Excel file it links. The
//! requests carry the server's user agent and nothing about the instance or
//! its accounts. A refreshed list applies from each trip's next check. When
//! it adds airlines, the trips whose stored prices they may have set forget
//! those prices' options and lowest price, never their history (see
//! `store::replace`), so no later price is held against a fare nobody can
//! take; an airline that leaves the list changes nothing.

use std::{io::Write, time::Duration};

use reqwest::{Client, StatusCode};
use sqlx::SqlitePool;
use time::Date;
use tokio::{sync::watch, task::JoinHandle, time::sleep};
use tracing::{info, warn};
use url::Url;

use super::{
    List, Official, SafetyListId, page, seed,
    store::{self, Stored},
    validate::{self, Downloaded, Rejection},
};
use crate::{dates, error::BoxError, providers::http};

/// The page is about 130 KB and the file 30 KB (December 2026).
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Starts the refresh. Each list is read at once when its last refresh
/// started longer than `every` ago, then every `every`; a refresh that could
/// not be used is tried again after `every` too. A stop ends a refresh under
/// way too.
pub fn spawn(
    db: SqlitePool,
    every: Duration,
    mut stop: watch::Receiver<bool>,
) -> Result<JoinHandle<()>, BoxError> {
    let client = http::client()?;
    Ok(tokio::spawn(async move {
        info!(
            days = every.as_secs() / 86_400,
            "safety list refresh started"
        );
        let mut wait = match store::load(&db).await {
            Ok(lists) => due_in(&lists, every, dates::now()),
            Err(error) => {
                warn!(error = %error, "safety lists not loaded");
                every
            }
        };
        loop {
            tokio::select! {
                _ = stop.changed() => break,
                () = sleep(wait) => {}
            }
            let all = async {
                for id in SafetyListId::ALL {
                    refresh(&db, &client, id).await;
                }
            };
            tokio::select! {
                _ = stop.changed() => break,
                () = all => {}
            }
            wait = every;
        }
    }))
}

/// How long until the list refreshed longest ago is due, counting from its
/// last refresh, used or not.
pub(super) fn due_in(lists: &[Stored], every: Duration, now: i64) -> Duration {
    let every_secs = i64::try_from(every.as_secs()).unwrap_or(i64::MAX);
    let last = |stored: &Stored| stored.checked_at.max(stored.attempted_at);
    let due = lists.iter().map(|stored| match last(stored) {
        Some(at) => at.saturating_add(every_secs).saturating_sub(now).max(0),
        None => 0,
    });
    Duration::from_secs(due.min().unwrap_or(0).unsigned_abs())
}

async fn refresh(db: &SqlitePool, client: &Client, id: SafetyListId) {
    if let Err(error) = store::attempted(db, id, dates::now()).await {
        warn!(list = id.key(), error = %error, "safety list refresh not started");
        return;
    }
    let downloaded = download(client, id.official()).await;
    match apply(db, id, downloaded, dates::today(), dates::now()).await {
        Ok(Ok((list, restarted))) => info!(
            list = id.key(),
            date = %list.date,
            airlines = list.airlines.len(),
            trips = restarted,
            "safety list refreshed"
        ),
        Ok(Err(rejection)) => warn!(
            list = id.key(),
            reason = %rejection,
            "safety list refresh not used, the stored list stays"
        ),
        Err(error) => warn!(list = id.key(), error = %error, "safety list refresh not saved"),
    }
}

/// Checks what was downloaded against the stored list; stores it only when
/// every check passes (with how many trips restarted), and otherwise
/// records the failure and leaves the list as it is.
pub async fn apply(
    db: &SqlitePool,
    id: SafetyListId,
    downloaded: Result<Downloaded, Rejection>,
    today: Date,
    now: i64,
) -> Result<Result<(List, usize), Rejection>, BoxError> {
    let lists = store::load(db).await?;
    let stored = lists
        .into_iter()
        .find(|stored| stored.id == id)
        .ok_or("safety list not seeded")?;
    let checked = match downloaded {
        Ok(downloaded) => checked(id.official(), downloaded, stored.list.clone(), today).await,
        Err(rejection) => Err(rejection),
    };
    match checked {
        Ok(list) => {
            let restarted = store::replace(db, id, &list, true, now).await?;
            Ok(Ok((list, restarted)))
        }
        Err(rejection) => {
            store::failed(db, id, &rejection.to_string(), now).await?;
            Ok(Err(rejection))
        }
    }
}

/// `validate` off the async runtime, so a slow or broken file holds no
/// other task; a panic in the parser is a rejection, not the end of the
/// refresh task.
async fn checked(
    official: &'static Official,
    downloaded: Downloaded,
    stored: List,
    today: Date,
) -> Result<List, Rejection> {
    let parse = move || validate::validate(official, &downloaded, &stored, today);
    tokio::task::spawn_blocking(parse)
        .await
        .unwrap_or_else(|error| Err(Rejection::Unreadable(error.to_string())))
}

/// The official page and the Excel file it links.
async fn download(client: &Client, official: &Official) -> Result<Downloaded, Rejection> {
    let page_url = Url::parse(official.page).map_err(|_| Rejection::NoLink)?;
    let page = get(client, page_url.clone()).await?;
    let page = String::from_utf8(page)
        .map_err(|_| Rejection::Download("the page is not UTF-8".to_owned()))?;
    let (link, _) = page::excel_link(official, &page)?;
    let workbook = get(client, link).await?;
    Ok(Downloaded { page, workbook })
}

async fn get(client: &Client, url: Url) -> Result<Vec<u8>, Rejection> {
    let failed = |error: reqwest::Error| Rejection::Download(error.without_url().to_string());
    let response = client.get(url).send().await.map_err(failed)?;
    if response.status() != StatusCode::OK {
        return Err(Rejection::Download(format!(
            "answered {}",
            response.status()
        )));
    }
    let body = http::read_capped(response, MAX_BYTES)
        .await
        .map_err(failed)?;
    body.ok_or_else(|| Rejection::Download("answer too large".to_owned()))
}

/// `fpt safety-list-seed`: reads the official file, checks it against the
/// bundled copy as a refresh would, and writes the new bundled copy.
pub async fn write_seed(id: SafetyListId, mut out: impl Write) -> Result<(), BoxError> {
    let official = id.official();
    let bundled = seed::bundled(official)?;
    let downloaded = download(&http::client()?, official).await?;
    let list = checked(official, downloaded, bundled, dates::today()).await?;
    out.write_all(seed::render(official, &list).as_bytes())?;
    Ok(())
}
