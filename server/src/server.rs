use std::{net::Ipv4Addr, time::Duration};

use axum::{
    Router,
    serve::{Listener, ListenerExt},
};
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    server::graceful::GracefulShutdown,
    service::TowerToHyperService,
};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
    time::timeout,
};
use tracing::{debug, info, warn};

use crate::{
    airports,
    alerts::{self, Notifier},
    checker,
    config::Config,
    db, describe,
    error::BoxError,
    http,
    providers::{self, Engine},
    safety_lists,
    state::AppState,
    trips::TripSettings,
};

/// How long open requests may take to finish once the server stops. Docker
/// kills a container 10 seconds after asking it to stop. Short in tests.
const GRACE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });

/// How long a client may take to send the headers of a request, and how long
/// a connection may stay open between two requests. Longer than proxies keep
/// an unused connection (Caddy 2 minutes, Traefik 90 seconds, nginx 60), or
/// one could send a request just as it closes. Short in tests.
const HEADER_TIME: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 150 });

/// Runs the HTTP server and the background tasks until SIGTERM or Ctrl-C,
/// then stops the tasks and gives open requests `GRACE` to finish.
pub async fn serve(config: &Config) -> Result<(), BoxError> {
    let schedule = config.digest.schedule()?;
    let describer = describe::configured(&config.describe)?;
    let airports = airports::init()?;
    info!(airports, "airport data loaded");
    // First what another server may hold, the port and the database: one
    // that cannot start must not check a trip.
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, config.port))
        .await
        .map_err(|error| format!("cannot listen on port {}: {error}", config.port))?;
    let db = db::connect(&config.database_url).await?;
    let _lock = db::lock(&db)?;
    if !config.web_dist.join("index.html").is_file() {
        warn!(web_dist = %config.web_dist.display(), "web app not found, serving the api only");
    }
    let setup = providers::configured(config)?;
    let settings = TripSettings::new(config, setup.sources);
    let mut state = AppState::new(db.clone(), config.public_url.0.as_ref())
        .with_trips(settings)
        .with_digest(schedule)
        .with_explorer(setup.explorer)
        .with_describer(describer);
    match &config.apprise_url.0 {
        Some(apprise_url) => {
            let notifier = Notifier::new(apprise_url, config.public_url.0.as_ref())?;
            state = state.with_notifier(notifier);
        }
        None => warn!(hint = "set APPRISE_URL", "alerts are off"),
    }
    state.auth.setup_code.offer(&db).await?;
    let (stop, stopped) = watch::channel(false);
    let checker = if setup.providers.is_empty() {
        warn!(
            hint = "set TRAVELPAYOUTS_TOKEN, SERPAPI_KEY or RYANAIR_ENABLED",
            "no price source configured"
        );
        None
    } else {
        let engine = Engine::new(setup.providers, db.clone());
        Some(checker::spawn(engine, &state, stopped))
    };
    let refresh = match config.safety_list_refresh_days {
        0 => {
            info!("safety list refresh is off");
            None
        }
        days => {
            let every = Duration::from_secs(u64::from(days) * 86_400);
            Some(safety_lists::spawn(db.clone(), every, stop.subscribe())?)
        }
    };
    let sender = state
        .notifier
        .clone()
        .map(|notifier| alerts::spawn(notifier, &state, stop.subscribe()));
    let app = http::app(state, &config.web_dist);
    let mut terminate = signal(SignalKind::terminate())?;
    let stopping = stop.subscribe();
    tokio::spawn(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        info!("shutting down");
        // Every task may be gone already; then there is nothing to stop.
        let _ = stop.send(true);
    });

    info!(port = config.port, "listening");
    answer(listener, app, stopping).await;
    for task in checker.into_iter().chain(sender).chain(refresh) {
        task.await?;
    }
    db.close().await;
    Ok(())
}

/// Answers requests until `stopping` changes, then gives the open ones
/// `GRACE` to finish: one that waits for a slow service, or a connection
/// that never sends the rest of its request, must not keep the server up.
async fn answer(listener: TcpListener, app: Router, mut stopping: watch::Receiver<bool>) {
    // Without this a file's body waits until its headers are confirmed, 40 ms.
    let mut listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            debug!(%error, "nodelay not set");
        }
    });
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(HEADER_TIME);
    let open = GracefulShutdown::new();
    loop {
        // An error is axum's to handle: it waits a second when the server
        // has no file descriptors left.
        let (stream, _) = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = stopping.changed() => break,
        };
        let app = TowerToHyperService::new(app.clone());
        let connection = http.serve_connection(TokioIo::new(stream), app);
        let connection = open.watch(connection);
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                debug!(%error, "connection ended");
            }
        });
    }
    drop(listener);
    if timeout(GRACE, open.shutdown()).await.is_err() {
        warn!("open requests cut short");
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        time::sleep,
    };

    use super::*;
    use crate::{healthcheck, testing::TempDb};

    #[tokio::test]
    async fn a_request_that_never_ends_does_not_keep_the_server_up() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut half_sent = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        half_sent.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
        let (stop, stopping) = watch::channel(false);
        let stopped = async {
            sleep(Duration::from_millis(100)).await;
            stop.send(true).unwrap();
        };
        let answering = timeout(GRACE * 3, answer(listener, Router::new(), stopping));
        let (answered, ()) = tokio::join!(answering, stopped);
        answered.unwrap();
    }

    #[tokio::test]
    async fn a_connection_that_sends_no_whole_request_is_closed() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let (_stop, stopping) = watch::channel(false);
        tokio::spawn(answer(listener, Router::new(), stopping));
        let whole = "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let half = &whole[..whole.len() - 2];
        for (sent, answers) in [("", 0), (half, 0), (whole, 1)] {
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream.write_all(sent.as_bytes()).await.unwrap();
            let mut read = String::new();
            let closed = timeout(HEADER_TIME * 5, stream.read_to_string(&mut read)).await;
            closed.expect("still open").unwrap();
            assert_eq!(read.matches("HTTP/1.1 404").count(), answers, "{sent:?}");
        }
    }

    fn config(port: u16, file: &TempDb) -> Config {
        let (port, url) = (port.to_string(), file.url());
        let offline = ["--safety-list-refresh-days", "0"];
        let config = ["fpt", "--port", &port, "--database-url", &url];
        Config::try_parse_from([&config[..], &offline].concat()).unwrap()
    }

    /// Why a server on `port` and the database in `file` does not start.
    async fn refused(port: u16, file: &TempDb) -> String {
        let config = config(port, file);
        let served = timeout(Duration::from_secs(60), serve(&config)).await;
        served.expect("it started").unwrap_err().to_string()
    }

    #[tokio::test]
    async fn a_second_server_stops_before_it_starts_anything() {
        let first = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.unwrap();
        let port = first.local_addr().unwrap().port();
        let file = TempDb::new("second-server");
        let error = refused(port, &file).await;
        assert!(error.contains(&port.to_string()), "{error}");
        assert!(
            !std::fs::exists(&file.0).unwrap(),
            "the database comes later"
        );
        drop(first);

        let config = config(port, &file);
        let second = async {
            while healthcheck::check(port).await.is_err() {
                sleep(Duration::from_millis(20)).await;
            }
            refused(0, &file).await
        };
        let error = tokio::select! {
            ended = serve(&config) => panic!("the first server ended: {ended:?}"),
            error = second => error,
        };
        assert!(error.contains("another server"), "{error}");
    }
}
