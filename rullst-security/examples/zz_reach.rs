#![allow(warnings)]
//! Review harness: can requests of a server keep places of the body inspection?
use axum::{Router, body::{Body, Bytes}, extract::{Request, State, ws::WebSocketUpgrade}, http::StatusCode, middleware::{self, Next}, response::{IntoResponse, Response}, routing::{get, post}};
use futures_util::stream::StreamExt;
use rullst_security::RaspSecurityLayer;
use std::pin::pin;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower::{ServiceBuilder, ServiceExt};

fn body() -> Bytes { static B: std::sync::OnceLock<Bytes> = std::sync::OnceLock::new(); B.get_or_init(|| Bytes::from(format!(r#"{{"note":"{}"}}"#, "The quick brown fox. ".repeat(10_000)))).clone() }
fn req(path: &str) -> Request { Request::post(path).header("content-type", "application/json").header("user-agent", "Mozilla/5.0").header("host", "x").body(Body::from(body())).unwrap() }
fn inner(guard: &str) -> Router {
    let r = Router::new().route("/echo", post(|b: Bytes| async move { b })).route("/ws", get(|ws: WebSocketUpgrade| async { ws.on_upgrade(|mut s| async move { while let Some(Ok(m)) = s.recv().await { let _ = s.send(m).await; } }) })).layer(axum::extract::DefaultBodyLimit::disable());
    if guard == "none" { r } else if guard == "slow" { r.layer(middleware::from_fn(|q: Request, n: Next| async move { let (p, b) = q.into_parts(); let b = axum::body::to_bytes(b, usize::MAX).await.unwrap(); tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(2))).await.unwrap(); n.run(Request::from_parts(p, Body::from(b))).await })) } else if guard == "waf" { r.layer(middleware::from_fn(rullst_core::security::waf_middleware)) } else { r.layer(RaspSecurityLayer) }
}
async fn serve(app: Router) -> String { let l = TcpListener::bind("127.0.0.1:0").await.unwrap(); let a = l.local_addr().unwrap().to_string(); tokio::spawn(async move { axum::serve(l, app).await.unwrap() }); a }
/// One request on a connection of its own.
async fn over_http(addr: &str) -> u16 {
    let mut s = match TcpStream::connect(addr).await { Ok(s) => s, Err(e) => { eprintln!("connect {e}"); return 1 } }; let b = body();
    let w1 = s.write_all(format!("POST /echo HTTP/1.1\r\nhost: x\r\nuser-agent: Mozilla/5.0\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n", b.len()).as_bytes()).await; let w2 = s.write_all(&b).await;
    let mut v = vec![]; let r = s.read_to_end(&mut v).await;
    if v.len() < 12 { eprintln!("empty answer: head {w1:?} body {w2:?} read {r:?}"); }
    v.get(9..12).and_then(|c| String::from_utf8_lossy(c).parse().ok()).unwrap_or(0)
}
async fn control(name: &str, addr: &str) {
    let (mut worst, mut codes) = (Duration::ZERO, std::collections::BTreeMap::new());
    for _ in 0..20 {
        let s = Instant::now();
        match tokio::time::timeout(Duration::from_secs(12), over_http(addr)).await { Ok(c) => { *codes.entry(c).or_insert(0) += 1; worst = worst.max(s.elapsed()) } Err(_) => { println!("{name}: STOPPED, another client got no answer in 12 s (before that {codes:?})"); return } }
    }
    println!("{name}: 20 requests of another client {codes:?}, slowest {worst:.1?}");
}
async fn raw_pipelined(addr: String, n: usize) { let mut s = TcpStream::connect(addr).await.unwrap(); let b = body(); for _ in 0..n { if s.write_all(format!("POST /echo HTTP/1.1\r\nhost: x\r\nuser-agent: Mozilla/5.0\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n", b.len()).as_bytes()).await.is_err() || s.write_all(&b).await.is_err() { break } } std::future::pending::<()>().await }
/// `streams` requests on one HTTP/2 connection whose client reads nothing back.
async fn h2_silent(addr: String, streams: usize, reset: bool) {
    let io = TcpStream::connect(addr).await.unwrap(); let (mut send, conn) = h2::client::Builder::new().initial_window_size(0).handshake::<_, Bytes>(io).await.unwrap(); tokio::spawn(async move { let _ = conn.await; });
    let mut held = vec![];
    for i in 0..streams { send = match send.ready().await { Ok(s) => s, Err(_) => break }; let r = axum::http::Request::post("http://x/echo").header("content-type", "application/json").header("user-agent", "Mozilla/5.0").body(()).unwrap(); let (res, mut st) = send.send_request(r, false).unwrap(); let _ = st.send_data(body(), true); if reset && i % 3 == 0 { tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(5)).await; st.send_reset(h2::Reason::CANCEL); }); held.push((res, None)); } else { held.push((res, Some(st))); } }
    std::future::pending::<()>().await
}
async fn load(addr: &str, n: usize) -> std::collections::BTreeMap<u16, usize> { let hs: Vec<_> = (0..n).map(|_| { let a = addr.to_string(); tokio::spawn(async move { over_http(&a).await }) }).collect(); let mut m = std::collections::BTreeMap::new(); for h in hs { *m.entry(h.await.unwrap()).or_insert(0) += 1; } m }
async fn race(req: Request, next: Next) -> Response {
    let (p, b) = req.into_parts(); let b = axum::body::to_bytes(b, usize::MAX).await.unwrap();
    let mk = || Request::from_parts(p.clone(), Body::from(b.clone())); let (x, y) = (pin!(next.clone().run(mk())), pin!(next.run(mk())));
    match futures_util::future::select(x, y).await { futures_util::future::Either::Left((r, _)) | futures_util::future::Either::Right((r, _)) => r }
}
/// Logs a request that takes long, then goes on with it: `log` runs while nothing polls the request.
async fn slow_log(State((after, own)): State<(Duration, Option<Router>)>, req: Request, next: Next) -> Response {
    let mut fut = pin!(next.run(req));
    tokio::select! { r = &mut fut => return r, () = tokio::time::sleep(after) => match own { None => tokio::time::sleep(Duration::from_millis(50)).await, Some(app) => { app.oneshot(req_audit()).await.unwrap(); } } }
    fut.await
}
fn req_audit() -> Request { req("/echo") }
/// A batch endpoint: several requests to the application's own router, each answer followed by one more.
async fn batch(State((app, width)): State<(Router, usize)>) -> Response {
    let mut s = futures_util::stream::iter(0..64).map(|_| { let own = app.clone().oneshot(req("/echo")); async move { if std::env::var("SPAWN").is_ok() { tokio::spawn(own).await.unwrap() } else { own.await } } }).buffer_unordered(width);
    let mut bad = 0;
    while let Some(r) = s.next().await { if !r.unwrap().status().is_success() { bad += 1 } if !app.clone().oneshot(req("/echo")).await.unwrap().status().is_success() { bad += 1 } }
    format!("{bad} of 128 refused").into_response()
}
async fn run(guard: String, what: String) {
    let app = inner(&guard); let name = format!("{guard:4} {what}"); let name = name.as_str();
    let one = Instant::now(); assert_eq!(app.clone().oneshot(req("/echo")).await.unwrap().status(), 200); let one = one.elapsed();
    match what.as_str() {
        "alone" => { let a = serve(app).await; println!("{name}: one body of {} B in process takes {one:.1?}", body().len()); control(name, &a).await }
        "http1-pipelined" => { let a = serve(app).await; for _ in 0..64 { tokio::spawn(raw_pipelined(a.clone(), 6)); } tokio::time::sleep(Duration::from_millis(300)).await; control(name, &a).await }
        "http2-silent" | "http2-reset" => { let a = serve(app).await; for _ in 0..6 { tokio::spawn(h2_silent(a.clone(), 100, what == "http2-reset")); } tokio::time::sleep(Duration::from_millis(300)).await; control(name, &a).await }
        "websocket" => { let a = serve(app).await; for _ in 0..50 { let a = a.clone(); tokio::spawn(async move { let mut s = TcpStream::connect(a).await.unwrap(); s.write_all(b"GET /ws HTTP/1.1\r\nhost: x\r\nuser-agent: Mozilla/5.0\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n").await.unwrap(); let mut b = [0; 12]; s.read_exact(&mut b).await.unwrap(); assert_eq!(&b[9..], b"101"); std::future::pending::<()>().await }); } tokio::spawn({ let a = a.clone(); async move { load(&a, 100).await } }); control(name, &a).await }
        "tower-timeout" => { let app = Router::new().fallback_service(ServiceBuilder::new().layer(axum::error_handling::HandleErrorLayer::new(|_: tower::BoxError| async { StatusCode::GATEWAY_TIMEOUT })).timeout(Duration::from_millis(3)).service(app)); let a = serve(app).await; let m = load(&a, 400).await; println!("   the 400 before: {m:?}"); control(name, &a).await }
        "tower-buffer" => { let svc = ServiceBuilder::new().layer(axum::error_handling::HandleErrorLayer::new(|_: tower::BoxError| async { StatusCode::SERVICE_UNAVAILABLE })).buffer(16).concurrency_limit(8).service(app); let a = serve(Router::new().fallback_service(svc)).await; let l = tokio::spawn({ let a = a.clone(); async move { load(&a, 400).await } }); control(name, &a).await; println!("   the 400 beside: {:?}", l.await.unwrap()) }
        "plain" => { let a = serve(app).await; for _ in 0..4 { println!("   {:?}", load(&a, 400).await); } }
        "race-of-two" => { let a = serve(app.layer(middleware::from_fn(race))).await; let l = tokio::spawn({ let a = a.clone(); async move { load(&a, 400).await } }); control(name, &a).await; println!("   the 400 beside: {:?}", l.await.unwrap()) }
        "slow-request-log" => { let a = serve(app.layer(middleware::from_fn_with_state((Duration::from_millis(1), None::<Router>), slow_log))).await; let l = tokio::spawn({ let a = a.clone(); async move { load(&a, 200).await } }); control(name, &a).await; println!("   the 200 beside: {:?}", l.await.unwrap()) }
        "slow-request-log-that-posts-to-itself" => { let own = app.clone(); let a = serve(app.layer(middleware::from_fn_with_state((Duration::from_millis(1), Some(own)), slow_log))).await; let l = tokio::spawn({ let a = a.clone(); async move { load(&a, 200).await } }); tokio::time::sleep(Duration::from_millis(200)).await; control(name, &a).await; println!("   the 200 beside: {:?}", tokio::time::timeout(Duration::from_secs(20), l).await) }
        x if x.starts_with("batch-") => { let width = x[6..].parse().unwrap(); let own = app.clone(); let app = app.merge(Router::new().route("/batch", get(batch)).with_state((own, width))); let a = serve(app).await; let a2 = a.clone(); let l = tokio::spawn(async move { let mut s = TcpStream::connect(a2).await.unwrap(); s.write_all(b"GET /batch HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n").await.unwrap(); let mut v = vec![]; s.read_to_end(&mut v).await.unwrap(); String::from_utf8_lossy(&v).lines().last().unwrap_or("").to_string() }); tokio::time::sleep(Duration::from_millis(400)).await; control(name, &a).await; let mut l = l; let r = tokio::time::timeout(Duration::from_secs(10), &mut l).await; println!("   the batch: {:?}", r.as_ref().map(|r| r.as_ref().unwrap())); if r.is_err() { l.abort(); tokio::time::sleep(Duration::from_millis(100)).await; control("   after the client of the batch left", &a).await } }
        "test-client" => {
            let app = rullst_core::testing::TestApp::new(app); let s0 = Instant::now();
            let test = async { let mut s = futures_util::stream::iter(0..64).map(|_| app.post("/echo").header("content-type", "application/json").header("user-agent", "Mozilla/5.0").body(body()).send()).buffer_unordered(32); let (mut n, mut bad) = (0, 0); while let Some(r) = s.next().await { n += 1; if r.status() != 200 { bad += 1 } if app.post("/echo").header("content-type", "application/json").header("user-agent", "Mozilla/5.0").body(body()).send().await.status() != 200 { bad += 1 } } (n, bad) };
            match tokio::time::timeout(Duration::from_secs(30), test).await { Ok((n, bad)) => println!("{name}: buffer_unordered(32) of posts, each answer followed by a post: {n} steps, {bad} refused, {:.1?}", s0.elapsed()), Err(_) => println!("{name}: buffer_unordered(32) of posts, each answer followed by a post: STOPPED for good (30 s)") }
        }
        _ => panic!("{what}"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    tracing_subscriber::fmt().with_env_filter(std::env::var("RUST_LOG").unwrap_or("off".into())).with_ansi(false).without_time().init();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
    rt.block_on(rt.spawn(run(a[1].clone(), a[2].clone()))).unwrap(); std::process::exit(0);
}
