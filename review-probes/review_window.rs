// Throwaway: clients that wait exactly as the 429 says, real 60 s windows.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::routing::get;
use rullst_security::{PeerRateLimiter, peer_rate_limit_middleware};
use std::time::Duration;
use tower::ServiceExt;

async fn ask(app: &axum::Router, address: &str) -> (u16, Option<u64>) {
    let mut request = axum::http::Request::get("/").body(axum::body::Body::empty()).unwrap();
    let ip: std::net::IpAddr = address.parse().unwrap();
    request.extensions_mut().insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(ip, 9)));
    let response = app.clone().oneshot(request).await.unwrap();
    (response.status().as_u16(), response.headers().get("retry-after").map(|v| v.to_str().unwrap().parse().unwrap()))
}

fn app() -> axum::Router {
    let limiter = PeerRateLimiter::new();
    axum::Router::new().route("/", get(|| async { "ok" })).layer(axum::middleware::from_fn(move |r, n| peer_rate_limit_middleware(limiter.clone(), r, n)))
}

/// Fills budgets at given moments, then waits as told and asks again.
async fn case(name: &'static str, fill: &[(&'static str, u64, u64)], asks: &'static str) {
    let app = app();
    for (address, count, pause) in fill {
        for _ in 0..*count { assert_eq!(ask(&app, address).await.0, 200, "{name}"); }
        tokio::time::sleep(Duration::from_millis(*pause)).await;
    }
    let (code, wait) = ask(&app, asks).await;
    let wait = wait.unwrap();
    tokio::time::sleep(Duration::from_secs(wait) - Duration::from_millis(1_100)).await;
    let early = ask(&app, asks).await;
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    println!("OBS {name}: {code} Retry-After {wait}; 1.1 s early {early:?}; then {:?}", ask(&app, asks).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn waits() {
    let a = tokio::spawn(case("ipv4", &[("192.0.2.1", 120, 3_300)], "192.0.2.1"));
    let b = tokio::spawn(case("/64 at its own limit", &[("2001:db8:1:1::1", 120, 2_400)], "2001:db8:1:1::1"));
    let c = tokio::spawn(case("new /64 at the /48 ceiling", &[("2001:db8:2:1::1", 120, 0), ("2001:db8:2:2::1", 120, 0), ("2001:db8:2:3::1", 120, 0), ("2001:db8:2:4::1", 120, 5_700)], "2001:db8:2:5::1"));
    let d = tokio::spawn(case("used-up /64 whose window ends after the /48's", &[("2001:db8:3:1::1", 120, 0), ("2001:db8:3:2::1", 120, 0), ("2001:db8:3:3::1", 120, 9_300), ("2001:db8:3:4::1", 120, 1_200)], "2001:db8:3:4::1"));
    for task in [a, b, c, d] { task.await.unwrap(); }
}
