// Throwaway: CPU time of the server's thread per small keep-alive response.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]
use super::*;
use std::io::{Read, Write};

fn cpu() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1e9 + t.tv_nsec as f64
}

fn app(kind: &str) -> axum::Router {
    let app = axum::Router::new().route("/", axum::routing::get(|| async { "ok" }));
    if kind == "bare" {
        return app;
    }
    Server::new(app.into())
        .into_static_app_with_behavior(
            crate::config::SecurityConfig::default(),
            crate::config::Environment::Production,
            crate::config::BehaviorVersion::V13_0,
        )
        .unwrap()
}

fn var(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
fn bench_serve() {
    let kind = std::env::var("KIND").unwrap_or("bare".into());
    let limited = std::env::var("LIMITED").is_ok();
    let batches = var("BATCHES", 20_000);
    let depth = var("DEPTH", 1);
    let (send_port, port) = std::sync::mpsc::channel();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let (marks, marked) = std::sync::mpsc::channel::<f64>();
    let server = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async move {
            let app = app(&kind).route("/mark", axum::routing::get(move || { let m = marks.clone(); async move { m.send(cpu()).unwrap(); "ok" } }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            send_port.send(listener.local_addr().unwrap()).unwrap();
            let limits = if limited { Limits { max_connections: Some(64), ..Limits::default() } } else { Limits::default() };
            serve(listener, app, limits, async move { let _ = stopped.await; }).await.unwrap();
        });
    });
    let mut client = std::net::TcpStream::connect(port.recv().unwrap()).unwrap();
    client.set_nodelay(true).unwrap();
    let mut buffer = vec![0_u8; 1 << 20];
    let mut ask = |path: &str, n: usize| {
        let one = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nUser-Agent: Mozilla/5.0\r\n\r\n");
        client.write_all(one.repeat(n).as_bytes()).unwrap();
        let mut seen = 0;
        let mut carry = 0;
        while seen < n {
            let read = client.read(&mut buffer[carry..]).unwrap();
            assert!(read > 0);
            let held = carry + read;
            seen += buffer[..held].windows(6).filter(|w| w == b"\r\n\r\nok").count();
            // Keeps the last 5 bytes: an end may be split between two reads.
            let keep = held.min(5);
            buffer.copy_within(held - keep..held, 0);
            carry = keep;
        }
    };
    for _ in 0..batches / 10 { ask("/", depth); }
    ask("/mark", 1);
    let before = marked.recv().unwrap();
    for _ in 0..batches { ask("/", depth); }
    ask("/mark", 1);
    let after = marked.recv().unwrap();
    println!("BENCH {:.1}", (after - before) / (batches * depth) as f64);
    let _ = stop.send(());
    drop(client);
    server.join().unwrap();
}
