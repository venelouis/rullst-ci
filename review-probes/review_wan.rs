// Throwaway: a client that always reads, over a link with latency and a rate.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::loopback_tests::start;
use super::*;
use crate::realtime::{Channel, RealtimeSse, RealtimeSseConfig};
use axum::routing::get;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test(flavor = "multi_thread")]
async fn wan() {
    let size: usize = std::env::var("SIZE").unwrap().parse().unwrap();
    let every: u64 = std::env::var("EVERY").unwrap().parse().unwrap();
    let mut ends = std::collections::BTreeMap::<&str, usize>::new();
    let mut tasks = Vec::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_max_lifetime(Duration::from_millis(3_000)));
    let channel = Arc::new(Channel::new("steady", 512));
    let source = Arc::clone(&channel);
    let app = axum::Router::new().route("/steady", get(move || async move { sse.subscribe(source.subscribe()) }));
    let running = start(app, Limits::default()).await;
    let publisher = tokio::spawn(async move {
        let payload = "x".repeat(size);
        loop {
            let _ = channel.broadcast("tick", &payload);
            tokio::time::sleep(Duration::from_millis(every)).await;
        }
    });
    let _ = &mut tasks;
    // One after another, so the link carries one stream at a time.
    for round in 0..15_u64 {
        let address = running.address;
        tasks.push(tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(round * 37)).await;
            let mut client = tokio::net::TcpStream::connect(address).await.unwrap();
            client.write_all(b"GET /steady HTTP/1.1\r\nHost: a\r\n\r\n").await.unwrap();
            let mut out = Vec::new();
            let mut buffer = vec![0_u8; 1 << 18];
            loop {
                match client.read(&mut buffer).await {
                    Ok(0) => return "closed without the final chunk",
                    Err(_) => return "reset",
                    Ok(n) => out.extend_from_slice(&buffer[..n]),
                }
                if out.ends_with(b"\r\n0\r\n\r\n") { return "clean end"; }
            }
        }));
        let how = tasks.pop().unwrap().await.unwrap();
        *ends.entry(how).or_default() += 1;
    }
    publisher.abort();
    println!("OBS wan size={size} every={every}ms: {ends:?}");
    let _ = tokio::time::timeout(Duration::from_secs(5), running.stop()).await;
}
