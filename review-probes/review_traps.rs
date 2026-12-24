// Throwaway review probes, second look: which traps the start-up check names.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post};
use rullst_core::server::Server;
use rullst_security::*;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const KEY: &str = "REVIEW_SCENARIO";
static LAYERED: AtomicUsize = AtomicUsize::new(0);
static CALLED: AtomicUsize = AtomicUsize::new(0);
static HANDLED: AtomicUsize = AtomicUsize::new(0);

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
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    // `Sec-Fetch-Site` keeps the client from being banned between the cases.
    let request = format!("GET {path} HTTP/1.1\r\nHost: a\r\nSec-Fetch-Site: cross-site\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    String::from_utf8_lossy(&answer).lines().next().unwrap_or_default().chars().skip(9).take(3).collect()
}

async fn nothing() -> StatusCode {
    HANDLED.fetch_add(1, Ordering::SeqCst);
    StatusCode::NOT_FOUND
}
fn honey(traps: &[&str]) -> HoneypotLayer {
    HoneypotLayer::new(HoneypotState::new(traps.iter().map(|t| t.to_string()).collect()))
}
fn long(count: usize, tag: &str) -> Vec<String> {
    (0..count).map(|n| { let head = format!("/{tag}{n}-"); let fill = "a".repeat(2048 - head.len()); head + &fill }).collect()
}

/// The application and the paths to request.
fn build(name: &str, keep: &mut Vec<Box<dyn std::any::Any + Send>>) -> (Router, Vec<String>) {
    let base = Router::new().route("/", get(|| async { "home" }));
    let (app, paths): (Router, Vec<&str>) = match name {
        // The three cases of the first look.
        "slug" => (base.route("/{slug}", get(nothing)).layer(HoneypotLayer::new(HoneypotState::default())), vec!["/.env", "/.git/config"]),
        "routed" => (base.route("/old-admin", get(nothing)).layer(honey(&["/old-admin"])), vec!["/old-admin"]),
        "deep" => (base.route("/{a}/{*rest}", get(nothing)).layer(HoneypotLayer::new(HoneypotState::default())), vec!["/.env", "/.git/config"]),
        // Several honeypots.
        "two-1" => (base.route("/a", get(nothing)).layer(honey(&["/a"])).layer(honey(&["/b"])), vec!["/a", "/b"]),
        "two-2" => (base.route("/a", get(nothing)).layer(honey(&["/b"])).layer(honey(&["/a"])), vec!["/a", "/b"]),
        "two-ok" => (base.fallback(nothing).layer(honey(&["/b"])).layer(honey(&["/a"])), vec!["/a", "/b"]),
        "nested" => (base.nest("/in", Router::new().route("/", get(nothing)).fallback(nothing).layer(honey(&["/.env"]))), vec!["/in/.env", "/.env"]),
        "nested-full" => (base.nest("/in", Router::new().route("/", get(nothing)).fallback(nothing).layer(honey(&["/in/.env"]))), vec!["/in/.env"]),
        "other-router" => {
            keep.push(Box::new(Router::<()>::new().fallback(nothing).layer(honey(&["/other"]))));
            (base, vec!["/other"])
        }
        // Spelling.
        "param-literal" => (base.route("/wp/{id}", get(nothing)).layer(honey(&["/wp/{id}", "/wp/7"])), vec!["/wp/7", "/wp/8"]),
        "param-alone" => (base.layer(honey(&["/wp/{id}"])), vec!["/wp/8"]),
        "slash" => (base.route("/wp-admin", get(nothing)).layer(honey(&["/wp-admin", "/wp-admin/"])), vec!["/wp-admin", "/wp-admin/"]),
        "encoded" => (base.route("/.env", get(nothing)).layer(honey(&["/.env", "/%2eenv"])), vec!["/.env", "/%2eenv"]),
        "encoded-param" => (base.route("/{slug}", get(nothing)).layer(honey(&["/%2eenv", "/a%2fb"])), vec!["/%2eenv", "/a%2fb"]),
        "case" => (base.route("/old-admin", get(nothing)).layer(honey(&["/Old-Admin"])), vec!["/old-admin", "/Old-Admin"]),
        "no-slash" => (base.layer(honey(&["old-admin"])), vec!["/old-admin"]),
        "no-slash-mixed" => (base.layer(honey(&["old-admin", "/x"])), vec!["/old-admin", "/x"]),
        "double-slash" => (base.route("/x", get(nothing)).layer(honey(&["//x", "/x"])), vec!["/x"]),
        "space" => (base.layer(honey(&["/a b"])), vec![]),
        "control" => (base.layer(honey(&["/a\u{1b}[31m", "/a\r\nb", "/a\u{9b}31m", "/a\0"])), vec![]),
        "bidi" => (base.layer(honey(&["/a\u{202e}txt.exe\u{2028}[HTTP] GET / -> 200"])), vec![]),
        "bidi-nospace" => (base.layer(honey(&["/a\u{202e}txt.exe\u{2028}[HTTP]"])), vec![]),
        // Below the mount.
        "static-route" => (base.route("/static/.env", get(nothing)).layer(honey(&["/static/.env"])), vec!["/static/.env"]),
        "static-file" => (base.fallback(nothing).layer(honey(&["/static/real.txt"])), vec!["/static/real.txt"]),
        "static-bare" => (base.fallback(nothing).layer(honey(&["/static"])), vec!["/static"]),
        "static-dots" => (base.fallback(nothing).layer(honey(&["/a/../static/x"])), vec!["/a/../static/x"]),
        // Only handlers that Axum wraps late: the layer notes its traps when `Server` asks.
        "late-static" => (Router::new().fallback(nothing).layer(honey(&["/static/.env"])), vec!["/static/.env"]),
        "late-any" => (base.nest("/in", Router::new().route("/x", axum::routing::any(nothing)).fallback(nothing).layer(honey(&["/.env"]))), vec!["/.env"]),
        // Never mounted, or no longer.
        "unmounted" => { keep.push(Box::new(HoneypotLayer::new(HoneypotState::default()))); (base, vec!["/.env"]) }
        "dropped" => { drop(base.clone().fallback(nothing).layer(HoneypotLayer::new(HoneypotState::default()))); (base, vec!["/.env"]) }
        "dropped-state-kept" => {
            let state = HoneypotState::default();
            drop(base.clone().fallback(nothing).layer(HoneypotLayer::new(state.clone())));
            keep.push(Box::new(state));
            (base, vec!["/.env"])
        }
        // Order, as documented: not noticed.
        "late-fallback" => (base.layer(honey(&["/x"])).fallback(nothing), vec!["/x"]),
        "route-layer" => (base.fallback(nothing).route_layer(honey(&["/x"])), vec!["/x"]),
        "post-only" => (base.route("/x", post(nothing)).layer(honey(&["/x"])), vec!["/x"]),
        "service" => (base.route_service("/x", get(nothing)).nest_service("/n", get(nothing)).layer(honey(&["/x", "/n/.env"])), vec!["/x", "/n/.env"]),
        // Does anything run?
        "counting" => (base.route("/x/{*rest}", get(nothing)).route_service("/s/{*rest}", get(nothing)).nest_service("/n", get(nothing)).fallback(nothing).layer(Counting)
            .layer(honey(&["/x/a", "/s/a", "/n/a", "/none", "/"])).layer(Counting), vec![]),
        "counting-none" => (base.route("/x/{*rest}", get(nothing)).fallback(nothing).layer(Counting), vec![]),
        // Size: every trap is asked for, because the last one alone is missed or none is.
        "size-0" => (base.fallback(nothing), vec![]),
        "size-1" | "size-8" | "size-64" => {
            let mut app = base.fallback(nothing);
            for n in 0..name[5..].parse::<usize>().unwrap() { app = app.layer(HoneypotLayer::new(HoneypotState::new(long(1024, &format!("l{n}-"))))); }
            (app, vec![])
        }
        "size-missed" => (base.layer(HoneypotLayer::new(HoneypotState::new(long(1024, "m")))), vec![]),
        "routes-2000" | "routes-2000-honey" => {
            let mut app = base.fallback(nothing);
            for n in 0..2000 { app = app.route(&format!("/r{n}"), get(nothing)); }
            for _ in 0..20 { app = app.layer(Counting); }
            if name.ends_with("honey") { app = app.layer(HoneypotLayer::new(HoneypotState::new(long(1024, "r")))); }
            (app, vec![])
        }
        other => panic!("{other}"),
    };
    (app, paths.into_iter().map(String::from).collect())
}

#[tokio::test(flavor = "multi_thread")]
async fn scenario() {
    let Ok(name) = std::env::var(KEY) else { return };
    let mut keep = Vec::new();
    let (app, paths) = build(&name, &mut keep);
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let count = || (LAYERED.load(Ordering::SeqCst), CALLED.load(Ordering::SeqCst), HANDLED.load(Ordering::SeqCst));
    let before = count();
    let started = Instant::now();
    let client = async {
        while tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        if paths.is_empty() {
            println!("OBS up after {:?}; (layer, service, handler) runs {before:?} -> {:?}", started.elapsed(), count());
        }
        for path in &paths { println!("OBS {path} -> {}", status(port, path).await); }
        stop.send(()).unwrap();
    };
    let server = Server::new(app.into()).run_with_shutdown(port, async { let _ = stopped.await; });
    let (served, ()) = tokio::join!(server, client);
    served.unwrap();
    drop(keep);
}

#[test]
fn review_all() {
    for name in ["slug", "routed", "deep", "two-1", "two-2", "two-ok", "nested", "nested-full", "other-router", "param-literal", "param-alone",
        "slash", "encoded", "encoded-param", "case", "no-slash", "no-slash-mixed", "double-slash", "space", "control", "bidi", "bidi-nospace",
        "static-route", "static-file", "static-bare", "static-dots", "late-static", "late-any", "unmounted", "dropped", "dropped-state-kept", "late-fallback", "route-layer",
        "post-only", "service", "counting", "counting-none", "size-0", "size-1", "size-8", "size-64", "size-missed", "routes-2000", "routes-2000-honey"] {
        let directory = std::env::temp_dir().join(format!("rvt-{name}-{}", std::process::id()));
        std::fs::create_dir_all(directory.join("static")).unwrap();
        std::fs::write(directory.join("static/real.txt"), "real").unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "scenario", "--nocapture"])
            .current_dir(&directory).env(KEY, name).output().unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        println!("== {name} exit {} warnings {}", output.status.success(), text.matches("HoneypotLayer does not").count());
        for line in text.lines().filter(|l| l.contains("OBS") || l.contains("does not see") || l.contains("panick")) {
            let start = line.find("HoneypotLayer does").unwrap_or(0);
            println!("   [{} bytes] {:?}", line.len(), line[start..].chars().take(150).collect::<String>());
        }
    }
}

/// How the list grows; `review_len` is a probe added to the crate for this run.
#[test]
fn growth() {
    let page = || { let mut r = Router::<()>::new(); for n in 0..20 { r = r.route(&format!("/r{n}"), get(nothing)); } r.fallback(nothing) };
    let started = Instant::now();
    let mut peak = 0;
    for _ in 0..20_000 {
        let app = page().layer(honey(&["/x"])).with_state::<()>(());
        peak = peak.max(rullst_core::security::review_len());
        drop(app);
    }
    println!("OBS 20,000 routers built and dropped one after another: {:?}, longest list {peak}, now {}", started.elapsed(), rullst_core::security::review_len());
    let started = Instant::now();
    std::thread::scope(|scope| for _ in 0..8 { scope.spawn(|| for _ in 0..2_500 { drop(page().layer(honey(&["/x"])).with_state::<()>(())); }); });
    println!("OBS the same from 8 threads: {:?}, now {}", started.elapsed(), rullst_core::security::review_len());
    for live in [100, 1_000, 5_000] {
        let started = Instant::now();
        let apps: Vec<_> = (0..live).map(|_| page().layer(honey(&["/x"])).with_state::<()>(())).collect();
        println!("OBS {live} live at once: {:?}, list {}", started.elapsed(), rullst_core::security::review_len());
        drop(apps);
    }
    drop(page().layer(honey(&["/x"])).with_state::<()>(()));
    println!("OBS after one more: {}", rullst_core::security::review_len());
}
