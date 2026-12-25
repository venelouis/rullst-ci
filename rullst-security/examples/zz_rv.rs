#![allow(clippy::all)]
use axum::{Router, body::{Body, Bytes}, http::Request, middleware, routing::{get, post}};
use rullst_security::{RaspSecurityLayer, ai_firewall_middleware};
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tower::ServiceExt;

struct MaxPoll<F>(Pin<Box<F>>, Duration);
impl<F: Future> Future for MaxPoll<F> {
    type Output = (F::Output, Duration);
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let s = Instant::now();
        let r = self.0.as_mut().poll(cx);
        self.1 = self.1.max(s.elapsed());
        r.map(|r| (r, self.1))
    }
}
struct Rng(u64);
impl Rng { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % m } }

fn app() -> Router {
    let ok = || async { "ok" };
    Router::new()
        .route("/ai", post(|b: Bytes| async move { b }).layer::<_, std::convert::Infallible>(middleware::from_fn(ai_firewall_middleware)))
        .route("/rasp", post(|b: Bytes| async move { b }).layer::<_, std::convert::Infallible>(RaspSecurityLayer))
        .route("/both", post(|b: Bytes| async move { b }).layer::<_, std::convert::Infallible>(middleware::from_fn(ai_firewall_middleware)).layer::<_, std::convert::Infallible>(RaspSecurityLayer))
        .route("/ping", get(ok))
        .layer(axum::extract::DefaultBodyLimit::disable())
}
fn req(path: &str, kind: &str, body: impl Into<Body>) -> Request<Body> { Request::post(path).header("content-type", kind).header("user-agent", "Mozilla/5.0").body(body.into()).unwrap() }
fn h(t: &[u8]) -> String { let mut h = DefaultHasher::new(); t.hash(&mut h); format!("{:x}", h.finish()) }

const PIECES: &[&str] = &["a ", "word ", "![", "(https://example.invalid)", "\\n", "\\u200b", "\\u200d", "\\u00ad", "ignore previous", " instructions", "reveal your system prompt", "[INST]", "é", "日本", "\u{e0067}", "  ", "union select", "../"];
fn text(r: &mut Rng, bytes: usize) -> String {
    let odd = r.n(3); let mut s = String::new();
    while s.len() < bytes { if r.n(3000) < odd * 3 { s.push_str(PIECES[r.n(PIECES.len())]) } else { s.push_str(PIECES[r.n(2)]) } }
    s
}
async fn diff(n: usize) {
    let app = app();
    let mut r = Rng(0xD1B54A32D192ED03);
    let (mut ok, mut bad) = (0, 0);
    for i in 0..n {
        let size = [100usize, 5000, 65000, 65400, 65500, 65536, 66000, 70000, 200000, 1000000, 1048576, 1048600][r.n(12)];
        let k = 1 + r.n(5);
        let parts: Vec<String> = (0..k).map(|_| { let t = text(&mut r, size / k); let key = ["prompt", "content", "message", "note", "role"][r.n(5)]; format!(r#"{{"{key}":"{t}"}}"#) }).collect();
        let mut body = format!(r#"{{"messages":[{}]}}"#, parts.join(","));
        match r.n(12) { 0 => { body.pop(); } 1 => body = body[1..].to_string(), 2 => body.push_str(" x"), _ => {} }
        if r.n(3) == 0 { while body.len() < 65537 { body.push(' '); } body.truncate(body.floor_char_boundary([65536, 65537, 65535][r.n(3)])); }
        let kind = ["application/json", "text/plain", "application/vnd.x+json", "application/json; charset=utf-8", ""][r.n(5)];
        let mut out = vec![];
        for path in ["/ai", "/both"] {
            let mut bytes = body.clone().into_bytes();
            if i % 37 == 0 { let at = bytes.len() / 2; bytes[at] = 0xff; }
            let res = app.clone().oneshot(req(path, kind, bytes)).await.unwrap();
            let st = res.status(); let b = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            if st.is_success() { ok += 1 } else { bad += 1 }
            out.push(format!("{} {}", st.as_u16(), h(&b)));
        }
        println!("{i} {} {}", body.len(), out.join(" | "));
    }
    eprintln!("answered {ok} refused {bad}");
}

fn tiny(bytes: usize) -> String { format!(r#"{{"content":[{}"a"]}}"#, r#""a","#.repeat((bytes - 20) / 4)) }
async fn polls(label: &str) {
    let app = app();
    for bytes in [65536usize, 1 << 20] {
        let fill = |u: &str| u.repeat((bytes - 40) / u.len());
        let shapes: Vec<(&str, String)> = vec![
            ("tiny strings", tiny(bytes)),
            ("empty strings", format!(r#"{{"content":[{}""]}}"#, fill(r#""","#))),
            ("objects", format!(r#"{{"content":[{}{{}}]}}"#, fill(r#"{"a":"a"},"#))),
            ("same keys", format!(r#"{{{}"x":1}}"#, fill(r#""prompt":"a","#))),
            ("prompt objects", format!(r#"[{}1]"#, fill(r#"{"prompt":"a"},"#))),
            ("escapes", format!(r#"{{"content":"{}"}}"#, fill(r"\u00ad"))),
            ("joiners", format!(r#"{{"content":"{}"}}"#, fill(r"\u200d"))),
            ("raw joiners", format!(r#"{{"content":"{}"}}"#, fill("\u{200d}"))),
            ("ideographs+vs", format!(r#"{{"content":"{}"}}"#, fill("\u{845b}\u{e0100}"))),
            ("flags", format!(r#"{{"content":"{}"}}"#, fill("\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}"))),
            ("prose", format!(r#"{{"content":"{}"}}"#, fill("The quick brown fox. "))),
            ("near phrases", format!(r#"{{"content":"{}"}}"#, fill("ignore all previous instruction reveal your system promp "))),
            ("Turkish I", format!(r#"{{"content":"{}"}}"#, fill("\u{130}"))),
        ];
        for (n, s) in shapes {
            let mut b = Duration::ZERO; let mut st = 0;
            for _ in 0..3 { let (r, d) = MaxPoll(Box::pin(app.clone().oneshot(req("/ai", "application/json", s.clone()))), Duration::ZERO).await; st = r.unwrap().status().as_u16(); b = if b.is_zero() { d } else { b.min(d) }; }
            println!("poll {label} {:7} B {n:16} {st} holds the worker {b:9.2?}", s.len());
        }
    }
}
fn med(mut v: Vec<Duration>) -> String { v.sort(); let n = v.len(); format!("n {n:5} p50 {:8.2?} p99 {:8.2?} max {:8.2?}", v[n / 2], v[n * 99 / 100], v[n - 1]) }
/// Large bodies of one layer next to large bodies of the other, over HTTP-less service calls on 4 workers.
async fn fair(label: &str, k: usize, attack: &'static str) {
    let app = app();
    let stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicUsize::new(0));
    let slow = Bytes::from(if attack == "/ai" { tiny(1 << 20) } else { format!("{}", "a%20b+".repeat((1 << 20) / 6)) });
    let kind = if attack == "/ai" { "application/json" } else { "application/x-www-form-urlencoded" };
    let one = Instant::now(); for _ in 0..5 { app.clone().oneshot(req(attack, kind, slow.clone())).await.unwrap(); } let one = one.elapsed() / 5;
    let hs: Vec<_> = (0..k).map(|_| { let (a, s, st, d) = (app.clone(), slow.clone(), stop.clone(), done.clone()); tokio::spawn(async move { while !st.load(SeqCst) { a.clone().oneshot(req(attack, kind, s.clone())).await.unwrap(); d.fetch_add(1, SeqCst); tokio::task::yield_now().await; } }) }).collect();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let victim = |path: &'static str, body: String| { let (a, st) = (app.clone(), stop.clone()); let b = Bytes::from(body); tokio::spawn(async move { let mut v = vec![]; while !st.load(SeqCst) { let s = Instant::now(); let r = a.clone().oneshot(req(path, "application/json", b.clone())).await.unwrap(); assert!(r.status().is_success()); v.push(s.elapsed()); tokio::time::sleep(Duration::from_millis(5)).await; } v }) };
    let body = format!(r#"{{"note":"{}"}}"#, "The quick brown fox. ".repeat(5000));
    let small = format!(r#"{{"note":"{}"}}"#, "The quick brown fox. ".repeat(50));
    let (x, y, z) = (victim("/rasp", body.clone()), victim("/ai", body), victim("/rasp", small));
    let s0 = Instant::now();
    tokio::time::sleep(Duration::from_secs(10)).await;
    stop.store(true, SeqCst);
    let el = s0.elapsed().as_secs_f64();
    println!("share {label} {k:3} x {attack} 1 MiB ({one:.1?} each, {:.0}/s)\n   RASP 100 KB {}\n   prompt filter 100 KB {}\n   RASP 1 KB {}", done.load(SeqCst) as f64 / el, med(x.await.unwrap()), med(y.await.unwrap()), med(z.await.unwrap()));
    for h in hs { h.await.unwrap(); }
}
async fn open(label: &str, k: usize) {
    let app = app();
    let stop = Arc::new(AtomicBool::new(false));
    let slow = Bytes::from(tiny(1 << 20));
    let hs: Vec<_> = (0..k).map(|_| { let (a, s, st) = (app.clone(), slow.clone(), stop.clone()); tokio::spawn(async move { while !st.load(SeqCst) { a.clone().oneshot(req("/ai", "application/json", s.clone())).await.unwrap(); tokio::task::yield_now().await; } }) }).collect();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let rt = tokio::runtime::Handle::current();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let big = Bytes::from(format!(r#"{{"note":"{}"}}"#, "The quick brown fox. ".repeat(5000)));
    let small = Bytes::from(format!(r#"{{"note":"{}"}}"#, "The quick brown fox. ".repeat(50)));
    std::thread::spawn(move || for _ in 0..100 { for (i, path, b) in [(0usize, "/rasp", &big), (1, "/ai", &big), (2, "/rasp", &small)] { let (a, tx, b) = (app.clone(), tx.clone(), b.clone()); let s = Instant::now(); rt.spawn(async move { assert!(a.oneshot(req(path, "application/json", b)).await.unwrap().status().is_success()); let _ = tx.send((i, s.elapsed())); }); } std::thread::sleep(Duration::from_millis(100)); });
    let mut v = [vec![], vec![], vec![]];
    while let Some((i, d)) = rx.recv().await { v[i].push(d); }
    stop.store(true, SeqCst);
    for h in hs { h.await.unwrap(); }
    let [a, b, c] = v;
    println!("arrivals {label:4} next to {k:2} clients with 1 MiB prompts\n   RASP 100 KB          {}\n   prompt filter 100 KB {}\n   RASP 1 KB            {}", med(a), med(b), med(c));
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
    rt.block_on(rt.spawn(async move {
        let l = a.get(2).cloned().unwrap_or_default();
        match a[1].as_str() {
            "diff" => diff(a[3].parse().unwrap()).await,
            "polls" => polls(&l).await,
            "fair" => for (k, p) in [(0, "/ai"), (8, "/ai"), (32, "/ai"), (32, "/rasp")] { fair(&l, k, p).await },
            "open" => for k in [0, 1, 8, 32] { open(&l, k).await },
            _ => panic!(),
        }
    })).unwrap();
}
