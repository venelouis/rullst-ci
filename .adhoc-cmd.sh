R=$PWD; mkdir -p ../h2/src; cd ../h2
cat > Cargo.toml <<T
[package]
name = "h2check"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
rullst-security = { path = "$R/rullst-security" }
axum = { version = "0.8", features = ["http2"] }
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.13", default-features = false, features = ["http2"] }
tower = { version = "0.5", features = ["util"] }
futures-util = "0.3"
T
cp $R/Cargo.lock .
cat > src/main.rs <<'T'
use axum::{Router, body::Body, http::Request, routing::post};
use futures_util::StreamExt;
use std::time::{Duration, Instant};
use tower::ServiceExt;
fn body(i: usize) -> String { format!("{{\"q\":\"{}\"}}", "ordinary words, no attack here. ".repeat(4000 + i % 7)) }
fn app() -> Router { Router::new().route("/", post(|b: String| async move { b.len().to_string() })).layer(rullst_security::RaspSecurityLayer::new()) }
#[tokio::main]
async fn main() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app()).await.unwrap() });
    for (name, http2) in [("HTTP/1.1", false), ("HTTP/2, one connection", true)] {
        let b = reqwest::Client::builder(); let c = if http2 { b.http2_prior_knowledge() } else { b.http1_only() }.build().unwrap();
        let s = Instant::now();
        let send = |i: usize| { let (c, url) = (c.clone(), url.clone()); async move { let r = c.post(url).header("content-type", "application/json").body(body(i)).send().await.unwrap(); (r.status().as_u16(), r.version()) } };
        // The client holds requests it does not poll and drops every fifth while it may be waiting.
        let work = async {
            let mut all = futures_util::stream::iter(0..2000).map(|i| { let f = send(i); async move { if i % 5 == 0 { let _ = tokio::time::timeout(Duration::from_millis(3), f).await; None } else { Some(f.await) } } }).buffer_unordered(100);
            let (mut n, mut v) = (0, None);
            while let Some(r) = all.next().await { if let Some((st, ver)) = r { assert_eq!(st, 200); n += 1; v = Some(ver); if n % 10 == 0 { assert_eq!(send(n).await.0, 200); } } }
            (n, v)
        };
        match tokio::time::timeout(Duration::from_secs(90), work).await { Ok(r) => println!("{name}: {r:?} answered in {:.1?}", s.elapsed()), Err(_) => println!("{name}: STOPPED") }
    }
    // Not over a connection: a program that calls the router itself and does not poll.
    let one = |i: usize| app().oneshot(Request::post("/").header("content-type", "application/json").body(Body::from(body(i))).unwrap());
    let work = async { let mut all = futures_util::stream::iter(0..400).map(one).buffer_unordered(100); while let Some(r) = all.next().await { r.unwrap(); one(1).await.unwrap(); } };
    println!("router called in process, unpolled calls held: {}", if tokio::time::timeout(Duration::from_secs(30), work).await.is_ok() { "finished" } else { "STOPPED" });
}
T
cargo run -q --release 2>&1 | tail -30
echo "== 2 CPUs"; taskset -c 0,1 cargo run -q --release 2>&1 | tail
