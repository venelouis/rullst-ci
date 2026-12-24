// Throwaway: HTTP/2 over cleartext on the default server.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::loopback_tests::start;
use super::*;
use crate::realtime::{Channel, RealtimeSse, RealtimeSseConfig};
use axum::body::Body;
use axum::routing::get;
use futures_util::StreamExt;
use hyper_util::rt::{TokioExecutor, TokioIo};
use std::sync::Arc;
use std::time::Instant;

#[tokio::test(flavor = "multi_thread")]
async fn h2_streams_do_not_cut_each_other() {
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_max_lifetime(Duration::from_secs(1)));
    let (a, b) = (sse.clone(), sse.clone());
    let quiet = Arc::new(Channel::new("quiet", 1));
    let app = axum::Router::new()
        .route("/quiet", get(move || async move { a.subscribe(quiet.subscribe()) }))
        .route("/flood", get(move || async move {
            let flood = Channel::new("flood", 512);
            let receiver = flood.subscribe();
            for _ in 0..512 { flood.broadcast("tick", &"x".repeat(60 * 1024)).unwrap(); }
            let response = b.subscribe(receiver);
            std::mem::forget(flood);
            response
        }))
        .route("/big", get(|| async { vec![b'a'; 16 << 20] }));
    let running = start(app, Limits::default()).await;
    let io = TokioIo::new(running.connect().await);
    let (mut send, connection) = hyper::client::conn::http2::handshake(TokioExecutor::new(), io).await.unwrap();
    tokio::spawn(connection);
    let get = |path: &str| hyper::Request::builder().uri(format!("http://localhost{path}")).body(Body::empty()).unwrap();
    let started = Instant::now();
    let flood = send.send_request(get("/flood")).await.unwrap();
    println!("OBS h2 version {:?}", flood.version());
    let quiet = send.send_request(get("/quiet")).await.unwrap();
    let big = send.send_request(get("/big")).await.unwrap();
    let read_quiet = async { let mut n = 0; let mut s = Body::new(quiet.into_body()).into_data_stream(); while let Some(x) = s.next().await { n += x.unwrap().len(); } (n, started.elapsed()) };
    let read_big = async { let mut n = 0; let mut s = Body::new(big.into_body()).into_data_stream(); while let Some(x) = s.next().await { match x { Ok(x) => n += x.len(), Err(e) => { println!("OBS h2 big error {e:?}"); break } } tokio::time::sleep(Duration::from_millis(3)).await; } (n, started.elapsed()) };
    let (quiet, big) = tokio::join!(read_quiet, read_big);
    println!("OBS h2 quiet {quiet:?} big {big:?}; streams still open {} (the unread one)", sse.open_connections());
    drop(flood); drop(send);
    let _ = tokio::time::timeout(Duration::from_secs(5), running.stop()).await;
}
