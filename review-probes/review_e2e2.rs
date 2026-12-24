// Throwaway review probes, second set.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::http::StatusCode;
use axum::routing::get;
use rullst_core::server::Server;
use rullst_security::*;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const KEY: &str = "REVIEW_SCENARIO";
static LAYERED: AtomicUsize = AtomicUsize::new(0);
static CALLED: AtomicUsize = AtomicUsize::new(0);

/// Counts how often its `layer` and its service run.
#[derive(Clone)]
struct Counting;
#[derive(Clone)]
struct Counted<S>(S);
impl<S> tower::Layer<S> for Counting {
    type Service = Counted<S>;
    fn layer(&self, inner: S) -> Counted<S> {
        LAYERED.fetch_add(1, Ordering::SeqCst);
        Counted(inner)
    }
}
impl<S: tower::Service<axum::extract::Request>> tower::Service<axum::extract::Request> for Counted<S> {
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;
    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), S::Error>> {
        CALLED.fetch_add(1, Ordering::SeqCst);
        self.0.poll_ready(cx)
    }
    fn call(&mut self, request: axum::extract::Request) -> S::Future {
        CALLED.fetch_add(1, Ordering::SeqCst);
        self.0.call(request)
    }
}

async fn status(port: u16, path: &str) -> String {
    let mut stream = loop {
        match tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
            Ok(stream) => break stream,
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    };
    let request = format!("GET {path} HTTP/1.1\r\nHost: a\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    String::from_utf8_lossy(&answer).lines().next().unwrap_or_default().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn scenario() {
    let Ok(scenario) = std::env::var(KEY) else { return };
    let app = axum::Router::new().route("/", get(|| async { "home" }));
    let honey = HoneypotLayer::new(HoneypotState::default());
    let app = match scenario.as_str() {
        // An application with pages at the root: a blog, a CMS.
        "slug" => app.route("/{slug}", get(|| async { StatusCode::NOT_FOUND })).layer(honey),
        "counting" => app.route("/{*rest}", get(|| async { "x" })).layer(Counting).layer(honey),
        other => panic!("{other}"),
    };
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    println!("OBS before the server: layered {} called {}", LAYERED.load(Ordering::SeqCst), CALLED.load(Ordering::SeqCst));
    let client = async {
        // The first connection only waits for the port, sends nothing.
        while tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        println!("OBS server up: layered {} called {}", LAYERED.load(Ordering::SeqCst), CALLED.load(Ordering::SeqCst));
        if scenario == "slug" {
            println!("OBS /.git/config {}", status(port, "/.git/config").await);
            println!("OBS / before the trap {}", status(port, "/").await);
            println!("OBS /.env {}", status(port, "/.env").await);
            println!("OBS / after the trap {}", status(port, "/").await);
        }
        stop.send(()).unwrap();
    };
    let server = Server::new(app.into()).run_with_shutdown(port, async { let _ = stopped.await; });
    let (served, ()) = tokio::join!(server, client);
    served.unwrap();
}

#[test]
fn review_all() {
    for scenario in ["slug", "counting"] {
        let directory = std::env::temp_dir().join(format!("rv2-{scenario}-{}", std::process::id()));
        std::fs::create_dir_all(directory.join("static")).unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "scenario", "--nocapture"])
            .current_dir(&directory).env(KEY, scenario).output().unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        for line in text.lines().filter(|l| l.contains("OBS") || l.contains("WARN") || l.contains("panick")) {
            println!("OBS {scenario}: {line:?}");
        }
    }
}

/// A client alone on its key that waits exactly `Retry-After` seconds.
#[tokio::test(flavor = "multi_thread")]
async fn waits_as_told() {
    use tower::ServiceExt;
    let ask = |app: axum::Router, address: &'static str| async move {
        let mut request = axum::http::Request::get("/").body(axum::body::Body::empty()).unwrap();
        request.extensions_mut().insert(axum::extract::ConnectInfo(format!("[{address}]:9").parse::<std::net::SocketAddr>().unwrap()));
        let response = app.oneshot(request).await.unwrap();
        (response.status().as_u16(), response.headers().get("retry-after").map(|v| v.to_str().unwrap().to_string()))
    };
    // Core, at rates whose waits are not whole seconds, many keys at once.
    let mut tasks = Vec::new();
    for rate in [0.51, 0.7, 1.0 / 3.0, 0.9999, 1.0 / 7.0, 3.3, 0.25] {
        tasks.push(tokio::spawn(async move {
            let limiter = rullst_core::resilience::RateLimiter::new(rullst_core::resilience::RateLimitConfig::new(1.0, rate));
            let app = axum::Router::new().route("/", get(|| async { "ok" })).layer(axum::middleware::from_fn(move |r, n| rullst_core::resilience::rate_limit_middleware(limiter.clone(), r, n)));
            assert_eq!(ask(app.clone(), "2001:db8::1").await.0, 200);
            tokio::time::sleep(Duration::from_millis(130)).await;
            let (code, wait) = ask(app.clone(), "2001:db8::1").await;
            let seconds: u64 = wait.clone().unwrap().parse().unwrap();
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            println!("OBS core rate {rate}: {code} wait {wait:?} then {}", ask(app, "2001:db8::1").await.0);
        }));
    }
    for task in tasks { task.await.unwrap(); }
}
