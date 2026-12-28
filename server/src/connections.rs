//! The open connections, and how long a client may keep one waiting.

use std::{io, time::Duration};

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
    net::{TcpListener, TcpStream},
    sync::watch,
    time::timeout,
};
use tracing::{debug, warn};

/// How long open requests may take to finish once the server stops. Docker
/// kills a container 10 seconds after asking it to stop. Short in tests.
const GRACE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });

/// How long a client may take to send the headers of a request, and how long
/// a connection may stay open between two requests. Longer than proxies keep
/// an unused connection (Caddy 2 minutes, Traefik 90 seconds, nginx 60), or
/// one could send a request just as it closes. Short in tests.
const HEADER_TIME: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 150 });

/// How long a client may take nothing of an answer that waits for it. It
/// starts again when the client's system reports room, which takes a good
/// part of its buffer: a very slow reader is cut off too. Short in tests.
const UNREAD_TIME: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 150 });

/// Answers requests until `stopping` changes, then gives the open ones
/// `GRACE` to finish: one that waits for a slow service, or a connection
/// that never sends the rest of its request, must not keep the server up.
pub async fn answer(listener: TcpListener, app: Router, mut stopping: watch::Receiver<bool>) {
    // Without this a file's body waits until its headers are confirmed, 40 ms.
    let mut listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            debug!(%error, "nodelay not set");
        }
        if let Err(error) = limit_unread(stream, UNREAD_TIME) {
            debug!(%error, "no limit for unread answers");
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

/// Closes the connection once an answer waits for the client this long. The
/// system does it (TCP_USER_TIMEOUT), hyper has no limit for writing. Only
/// these systems can, as socket2 has it; elsewhere there is no limit.
fn limit_unread(stream: &TcpStream, time: Duration) -> io::Result<()> {
    cfg_select! {
        any(
            target_os = "android",
            target_os = "fuchsia",
            target_os = "linux",
            target_os = "cygwin",
        ) => socket2::SockRef::from(stream).set_tcp_user_timeout(Some(time)),
        _ => {
            let _ = (stream, time);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use axum::routing::get;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        time::sleep,
    };

    use super::*;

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

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_client_that_stops_reading_its_answer_is_cut_off() {
        const LENGTH: usize = 32 << 20;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let (_stop, stopping) = watch::channel(false);
        let app = Router::new().route("/", get(async || vec![b'a'; LENGTH]));
        tokio::spawn(answer(listener, app, stopping));
        for (pause, whole) in [(UNREAD_TIME / 4, true), (UNREAD_TIME * 4, false)] {
            let mut stream = TcpStream::connect(address).await.unwrap();
            let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
            stream.write_all(request).await.unwrap();
            sleep(pause).await;
            let mut read = Vec::new();
            let ended = stream.read_to_end(&mut read).await;
            assert_eq!(ended.is_ok() && read.len() > LENGTH, whole, "{pause:?}");
        }
    }
}
