// Throwaway review probes: they print what they see, on both revisions.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]
use super::connection_tests::echo;
use super::loopback_tests::{GET, Running, read_response, start};
use super::*;
use crate::realtime::{Channel, RealtimeSse, RealtimeSseConfig};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const MIB: usize = 1024 * 1024;

fn sse(ms: u64) -> RealtimeSse {
    RealtimeSse::new(RealtimeSseConfig::new().with_max_lifetime(Duration::from_millis(ms)))
}

fn app(sse: &RealtimeSse) -> (axum::Router, Arc<AtomicUsize>) {
    let handled = Arc::new(AtomicUsize::new(0));
    let flood = Arc::new(Channel::new("flood", 512));
    let quiet = Arc::new(Channel::new("quiet", 1));
    let (a, b, c) = (sse.clone(), sse.clone(), sse.clone());
    let done = Arc::clone(&handled);
    let app = axum::Router::new()
        .route(
            "/flood",
            get(move || async move {
                let receiver = flood.subscribe();
                let payload = "x".repeat(60 * 1024);
                for _ in 0..512 {
                    flood.broadcast("tick", &payload).unwrap();
                }
                a.subscribe(receiver)
            }),
        )
        // 512 messages, then the channel closes: the stream ends itself early.
        .route(
            "/short",
            get(move || async move {
                let channel = Channel::new("short", 512);
                let receiver = channel.subscribe();
                let payload = "x".repeat(60 * 1024);
                for _ in 0..8 {
                    channel.broadcast("tick", &payload).unwrap();
                }
                drop(channel);
                c.subscribe(receiver)
            }),
        )
        .route("/quiet", get(move || async move { b.subscribe(quiet.subscribe()) }))
        .route("/big", get(|| async { vec![b'a'; 32 * MIB] }))
        .route(
            "/slow",
            get(move || async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                done.fetch_add(1, Ordering::SeqCst);
                "slow"
            }),
        )
        .route("/ws", get(echo))
        .route("/", get(|| async { "ok" }));
    (app, handled)
}

fn all_limits() -> [(&'static str, Limits); 2] {
    [
        ("default", Limits::default()),
        ("limited", Limits { max_connections: Some(8), ..Limits::default() }),
    ]
}

/// Reads until close, `chunk` bytes every `pause`; how it ended.
async fn read_paced(client: &mut TcpStream, chunk: usize, pause: Duration, stop_at_final: bool) -> (Vec<u8>, String) {
    let mut out = Vec::new();
    let mut buffer = vec![0_u8; chunk];
    loop {
        match tokio::time::timeout(Duration::from_secs(20), client.read(&mut buffer)).await {
            Err(_) => return (out, "open".into()),
            Ok(Ok(0)) => return (out, "eof".into()),
            Ok(Err(error)) => return (out, format!("error {:?}", error.kind())),
            Ok(Ok(n)) => out.extend_from_slice(&buffer[..n]),
        }
        if stop_at_final && out.ends_with(b"\r\n0\r\n\r\n") {
            return (out, "final chunk".into());
        }
        if !pause.is_zero() {
            tokio::time::sleep(pause).await;
        }
    }
}

async fn ask(running: &Running, paths: &[&str]) -> TcpStream {
    let mut client = running.connect().await;
    let mut request = String::new();
    for path in paths {
        request.push_str(&format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n"));
    }
    client.write_all(request.as_bytes()).await.unwrap();
    client
}

#[tokio::test(flavor = "multi_thread")]
async fn p1_slow_steady_reader_at_the_end() {
    for (kind, limits) in all_limits() {
        for (name, chunk, ms) in [("3MB/s", 64 * 1024, 20_u64), ("fast", 256 * 1024, 0)] {
            let sse = sse(1_000);
            let (app, _) = app(&sse);
            let running = start(app, limits).await;
            let mut client = ask(&running, &["/flood"]).await;
            let started = Instant::now();
            let (out, how) = read_paced(&mut client, chunk, Duration::from_millis(ms), true).await;
            println!("OBS p1 {kind} {name}: {how} after {:?}, {} KiB", started.elapsed(), out.len() / 1024);
            drop(client);
            running.stop().await;
        }
    }
}

/// A publisher the reader keeps up with on average, events of 60 KB.
#[tokio::test(flavor = "multi_thread")]
async fn p1b_a_reader_that_keeps_up() {
    for (size, every) in [(60_000_usize, 20_u64), (2_000, 5)] {
        let mut ends = std::collections::BTreeMap::<String, usize>::new();
        for round in 0..12_u64 {
            let sse = sse(1_000);
            let channel = Arc::new(Channel::new("steady", 512));
            let (handler, source) = (sse.clone(), Arc::clone(&channel));
            let app = axum::Router::new().route(
                "/steady",
                get(move || async move { handler.subscribe(source.subscribe()) }),
            );
            let publisher = tokio::spawn(async move {
                let payload = "x".repeat(size);
                loop {
                    let _ = channel.broadcast("tick", &payload);
                    tokio::time::sleep(Duration::from_millis(every)).await;
                }
            });
            let running = start(app, Limits::default()).await;
            let mut client = ask(&running, &["/steady"]).await;
            let pause = Duration::from_millis(1 + round % 3);
            let (_, how) = read_paced(&mut client, 256 * 1024, pause, true).await;
            *ends.entry(how).or_default() += 1;
            publisher.abort();
            drop(client);
            running.stop().await;
        }
        println!("OBS p1b size={size} every={every}ms: {ends:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn p2_pipelined_normal_response_after_a_stream() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let mut client = ask(&running, &["/quiet", "/big", "/"]).await;
        let (out, how) = read_paced(&mut client, 256 * 1024, Duration::from_millis(20), false).await;
        println!("OBS p2 {kind}: {how}, {} bytes, complete={}", out.len(), out.ends_with(b"ok"));
        running.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn p3_pipelined_normal_response_before_a_stream() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let mut client = ask(&running, &["/big", "/quiet"]).await;
        let (out, how) = read_paced(&mut client, 256 * 1024, Duration::from_millis(20), true).await;
        let body = out.iter().filter(|byte| **byte == b'a').count();
        println!("OBS p3 {kind}: {how}, {} bytes, big body ~{} of {}", out.len(), body, 32 * MIB);
        drop(client);
        running.stop().await;
    }
}

/// The stream ended itself early; the next request's handler is running while
/// the client still reads the stream's last bytes.
#[tokio::test(flavor = "multi_thread")]
async fn p4_early_ended_stream_then_a_slow_handler() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, handled) = app(&sse);
        let running = start(app, limits).await;
        let mut client = ask(&running, &["/short", "/slow"]).await;
        // Stays away, then reads.
        tokio::time::sleep(Duration::from_millis(1_800)).await;
        let (out, how) = read_paced(&mut client, 64 * 1024, Duration::from_millis(1), false).await;
        println!(
            "OBS p4 {kind}: {how}, {} bytes, slow answered={}, handler finished={}",
            out.len(),
            out.ends_with(b"slow"),
            handled.load(Ordering::SeqCst)
        );
        running.stop().await;
    }
}

/// The stream's end passed on a kept-alive connection; an upgrade follows.
#[tokio::test(flavor = "multi_thread")]
async fn p6_websocket_after_a_stream_on_one_connection() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let mut client = ask(&running, &["/quiet"]).await;
        let (_, how) = read_paced(&mut client, 4_096, Duration::ZERO, true).await;
        let (mut socket, response) =
            tokio_tungstenite::client_async(format!("ws://{}/ws", running.address), client).await.unwrap();
        let message = "m".repeat(8 * MIB);
        // Sends 8 MiB and reads its echo only 1.5 s later.
        socket.send(tokio_tungstenite::tungstenite::Message::text(message.clone())).await.unwrap();
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        let echoed = tokio::time::timeout(Duration::from_secs(10), socket.next()).await;
        let ok = matches!(&echoed, Ok(Some(Ok(m))) if m.len() == message.len());
        println!("OBS p6 {kind}: stream {how}, upgrade {}, echo whole={ok}", response.status());
        drop(socket);
        running.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn p7_shutdown_with_an_unread_stream() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_500);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let client = ask(&running, &["/flood"]).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        sse.shutdown();
        let asked = Instant::now();
        let stopped = tokio::time::timeout(Duration::from_secs(6), running.stop()).await;
        println!("OBS p7 {kind}: server returned={} after {:?}", stopped.is_ok(), asked.elapsed());
        drop(client);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn p8_with_a_write_stall_limit() {
    for (stall, life) in [(300_u64, 3_000_u64), (3_000, 1_000)] {
        let sse = sse(life);
        let (app, _) = app(&sse);
        let limits = Limits { write_timeout: Some(Duration::from_millis(stall)), ..Limits::default() };
        let running = start(app, limits).await;
        let started = Instant::now();
        let client = ask(&running, &["/flood"]).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        while sse.open_connections() != 0 && started.elapsed() < Duration::from_secs(8) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        println!("OBS p8 stall={stall}ms life={life}ms: closed after {:?}", started.elapsed());
        drop(client);
        running.stop().await;
    }
}

/// HEAD of a stream, then a long response read slowly.
#[tokio::test(flavor = "multi_thread")]
async fn p9_head_then_a_long_response() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let mut client = running.connect().await;
        client.write_all(b"HEAD /quiet HTTP/1.1\r\nHost: a\r\n\r\n").await.unwrap();
        let head = read_response(&mut client).await;
        client.write_all(b"GET /big HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await.unwrap();
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        let (out, how) = read_paced(&mut client, 256 * 1024, Duration::from_millis(1), false).await;
        println!("OBS p9 {kind}: {}, {how}, whole={}", head.lines().next().unwrap(), out.len() > 32 * MIB);
        let _ = GET;
        running.stop().await;
    }
}

/// Many keep-alive responses: the wrapper adds nothing a client can see.
#[tokio::test(flavor = "multi_thread")]
async fn p10_many_pipelined_small_responses() {
    for (kind, limits) in all_limits() {
        let sse = sse(1_000);
        let (app, _) = app(&sse);
        let running = start(app, limits).await;
        let paths = vec!["/"; 2_000];
        let mut client = ask(&running, &paths).await;
        client.shutdown().await.unwrap();
        let (out, how) = read_paced(&mut client, 64 * 1024, Duration::ZERO, false).await;
        let count = String::from_utf8_lossy(&out).matches("HTTP/1.1 200").count();
        println!("OBS p10 {kind}: {how}, {count} of 2000");
        running.stop().await;
    }
}

/// `StreamEnd` through the whole stack is seen from outside: with a client
/// that reads nothing, does the stream end?
#[tokio::test(flavor = "multi_thread")]
async fn p5_the_whole_server_stack() {
    use crate::config::{BehaviorVersion, Environment, SecurityConfig};
    for environment in [Environment::Development, Environment::Production] {
        for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
            for masked in [false, true] {
                let sse = sse(1_000);
                let (app, _) = app(&sse);
                let mut security = SecurityConfig::default();
                security.enable_pii_masking = masked;
                let lifecycle = crate::lifecycle::ApplicationLifecycle::new();
                lifecycle.mark_ready().unwrap();
                let server = Server::new(app.into())
                    .rate_limit(crate::resilience::RateLimiter::new(
                        crate::resilience::RateLimitConfig::new(100.0, 1.0),
                    ))
                    .with_lifecycle(lifecycle);
                let app = server.into_static_app_with_behavior(security, environment, behavior).unwrap();
                let running = start(app, Limits::default()).await;
                let mut client = running.connect().await;
                client
                    .write_all(b"GET /flood HTTP/1.1\r\nHost: localhost\r\nUser-Agent: Mozilla/5.0\r\nAccept: text/event-stream\r\n\r\n")
                    .await
                    .unwrap();
                let started = Instant::now();
                tokio::time::sleep(Duration::from_millis(400)).await;
                let open = sse.open_connections();
                while sse.open_connections() != 0 && started.elapsed() < Duration::from_secs(4) {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                println!(
                    "OBS p5 {environment:?} {behavior:?} pii={masked}: opened {open}, left {} after {:?}",
                    sse.open_connections(),
                    started.elapsed()
                );
                drop(client);
                running.stop().await;
            }
        }
    }
}
