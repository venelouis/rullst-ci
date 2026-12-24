use axum::{Router, body::Body, http::Request, middleware, routing::post};
use std::hash::{DefaultHasher, Hash, Hasher};
use tower::ServiceExt;
#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", post(|b: String| async move { b }))
        .layer(middleware::from_fn(rullst_security::ai_firewall_middleware))
        .layer(axum::extract::DefaultBodyLimit::disable());
    for l in std::io::stdin().lines() {
        let p = l.unwrap();
        let Ok(t) = std::fs::read_to_string(&p) else {
            continue;
        };
        for (k, b) in [
            (
                "json",
                serde_json::json!({"a": 1, "messages": [{"content": t}]}).to_string(),
            ),
            ("raw", t.clone()),
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::post("/")
                        .header("content-type", "application/json")
                        .body(Body::from(b))
                        .unwrap(),
                )
                .await
                .unwrap();
            let s = r.status();
            let b = axum::body::to_bytes(r.into_body(), 1 << 23).await.unwrap();
            let mut h = DefaultHasher::new();
            b.hash(&mut h);
            println!("{p} {k} {s} {:x}", h.finish());
        }
    }
}
