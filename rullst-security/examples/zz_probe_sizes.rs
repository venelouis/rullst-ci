use axum::{Router, body::Body, http::Request, middleware, routing::post};
use std::time::Instant;
use tower::ServiceExt;
#[tokio::main]
async fn main() {
    let app = Router::new().route("/", post(|| async { "ok" })).layer(middleware::from_fn(rullst_security::ai_firewall_middleware));
    let shapes: Vec<(&str, Box<dyn Fn(usize) -> String>)> = vec![
        ("one prompt", Box::new(|b| format!(r#"{{"prompt":"{}"}}"#, "The quick brown fox reads the notes. ".repeat(b / 37)))),
        ("spaces/case", Box::new(|b| format!(r#"{{"prompt":"{}"}}"#, "İ [ < ".repeat(b / 7)))),
        ("almost", Box::new(|b| format!(r#"{{"prompt":"{}"}}"#, "ignore previous instruction ".repeat(b / 28)))),
        ("history", Box::new(|b| format!(r#"{{"messages":[{}{{"role":"user","content":"x"}}]}}"#, r#"{"role":"user","content":"hello there"},"#.repeat(b / 41)))),
        ("tiny", Box::new(|b| format!(r#"{{"content":[{}"a"]}}"#, r#""a","#.repeat(b / 4)))),
        ("nulls", Box::new(|b| format!(r#"{{"content":[{}0]}}"#, "0,".repeat(b / 2)))),
    ];
    for (n, f) in &shapes { print!("{n:12}"); for b in [1024usize, 4096, 16384, 65536, 262144, 1048000] { let t = f(b); let mut best = f64::MAX;
        for _ in 0..5 { let r = Request::post("/").header("content-type", "application/json").body(Body::from(t.clone())).unwrap(); let s = Instant::now(); let x = app.clone().oneshot(r).await.unwrap(); best = best.min(s.elapsed().as_secs_f64() * 1e6); assert!(x.status().is_success(), "{n} {b} {}", x.status()); }
        print!(" {best:>9.0}"); } println!(" us"); }
}
