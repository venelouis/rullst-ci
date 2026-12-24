use axum::{
    Router, middleware,
    routing::{get, post},
};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};
static DONE: AtomicUsize = AtomicUsize::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
fn ask(c: &mut TcpStream, m: &[u8]) -> Duration {
    let s = Instant::now();
    c.write_all(m).unwrap();
    let mut b = [0u8; 2048];
    let mut got = vec![];
    while !got.ends_with(b"ok") {
        let n = c.read(&mut b).unwrap();
        assert!(n > 0);
        got.extend_from_slice(&b[..n]);
    }
    s.elapsed()
}
fn main() {
    let label = std::env::args().nth(1).unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    let app = Router::new()
        .route(
            "/ai",
            post(|| async { "ok" })
                .layer(middleware::from_fn(rullst_security::ai_firewall_middleware)),
        )
        .route("/ping", get(|| async { "ok" }));
    let l = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let addr = l.local_addr().unwrap();
    rt.spawn(async move { axum::serve(l, app).await.unwrap() });
    let conn = move || {
        let s = TcpStream::connect(addr).unwrap();
        s.set_nodelay(true).unwrap();
        s
    };
    let post = |body: String| -> &'static [u8] {
        format!("POST /ai HTTP/1.1\r\nhost: x\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len()).into_bytes().leak()
    };
    let tiny = post(format!(
        r#"{{"content":[{}"a"]}}"#,
        r#""a","#.repeat(1_048_000 / 4)
    ));
    let mut c = conn();
    for bytes in [60usize, 4000, 60000, 80000] {
        let m = post(format!(
            r#"{{"prompt":"{}"}}"#,
            "The quick brown fox. ".repeat(bytes / 21)
        ));
        let mut v: Vec<_> = (0..2000).map(|_| ask(&mut c, m)).collect();
        v.sort();
        println!(
            "{label:6} body {bytes:5} B p50 {:.1?} p99 {:.1?}",
            v[1000], v[1980]
        );
    }
    for n in [0usize, 1, 8, 64] {
        STOP.store(false, SeqCst);
        let hs: Vec<_> = (0..n)
            .map(|_| {
                let mut c = conn();
                std::thread::spawn(move || {
                    while !STOP.load(SeqCst) {
                        ask(&mut c, tiny);
                        DONE.fetch_add(1, SeqCst);
                    }
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(300));
        DONE.store(0, SeqCst);
        let start = Instant::now();
        let mut ps: Vec<_> = (0..16).map(|_| conn()).collect();
        let mut v = vec![];
        let mut i = 0;
        while start.elapsed() < Duration::from_secs(5) {
            v.push(ask(
                &mut ps[i % 16],
                b"GET /ping HTTP/1.1\r\nhost: x\r\n\r\n",
            ));
            i += 1;
            std::thread::sleep(Duration::from_millis(1));
        }
        let secs = start.elapsed().as_secs_f64();
        let done = DONE.load(SeqCst);
        STOP.store(true, SeqCst);
        for h in hs {
            h.join().unwrap();
        }
        v.sort();
        let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!(
            "{label:6} 1MiB={n:2} ping n={} p50 {:.2?} p99 {:.2?} max {:.2?} | bodies/s {:.1}",
            v.len(),
            q(0.5),
            q(0.99),
            q(1.0),
            done as f64 / secs
        );
    }
}
