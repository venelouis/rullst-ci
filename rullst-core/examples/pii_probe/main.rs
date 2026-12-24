//! Differential harness: records on stdin end in NUL, fields split by \x01.
#![allow(dead_code, unused_imports, warnings)]
mod security;
use axum::{Router, body::Body, extract::Request, http::header, response::Response, routing::post};
use rullst_core::security as new;
use security::pii as old;
use std::io::{Read, Write};
use tower::ServiceExt;

static MASKING: std::sync::OnceLock<new::PiiMasking> = std::sync::OnceLock::new();
async fn echo(req: Request) -> Response {
    if let Some(m) = req.extensions().get::<new::PiiMasking>() { let _ = MASKING.set(*m); }
    let ct = req.headers().get(header::CONTENT_TYPE).cloned().unwrap();
    let b = axum::body::to_bytes(req.into_body(), 8 << 20).await.unwrap();
    Response::builder().header(header::CONTENT_TYPE, ct).body(Body::from(b)).unwrap()
}
async fn via(r: &Router, ct: &str, text: &str) -> (Vec<u8>, u128) {
    let req = Request::builder().method("POST").uri("/").header(header::CONTENT_TYPE, ct).body(Body::from(text.to_owned())).unwrap();
    let t = std::time::Instant::now();
    let res = r.clone().oneshot(req).await.unwrap();
    let b = axum::body::to_bytes(res.into_body(), 8 << 20).await.unwrap();
    (b.to_vec(), t.elapsed().as_nanos())
}
fn review(a: &str, b: &str) -> String {
    let n = format!("{:?}", MASKING.get().unwrap().review(a, b));
    let f = { let req = Request::new(Body::empty()); drop(req); format!("{:?}", old::review_probe(a, b)) };
    format!("{n}\x01{f}")
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let new_r = Router::new().route("/", post(echo)).layer(axum::middleware::from_fn(new::pii_masking_middleware));
    let old_r = Router::new().route("/", post(echo)).layer(axum::middleware::from_fn(old::pii_masking_middleware));
    via(&new_r, "text/plain", "x").await;
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for rec in input.split_terminator('\0') {
        let f: Vec<&str> = rec.split('\x01').collect();
        let line = match f[0] {
            "T" => format!("{}\x01{}", new::mask_pii(f[1]), old::mask_pii(f[1])),
            "M" => { // content type, body
                let (a, _) = via(&new_r, f[1], f[2]).await; let (b, _) = via(&old_r, f[1], f[2]).await;
                format!("{}\x01{}", String::from_utf8_lossy(&a), String::from_utf8_lossy(&b))
            }
            "R" => review(f[1], f[2]),
            "E" => rullst_core::html::escape_str(f[1]).into_owned(),
            "X" => security::abl::mask(f[1].parse().unwrap(), f[2]),
            "V" => security::simp::mask(f[1]),
            "P" => { // rounds, text: ns of the card pass with decoding: rc.2, branch, simpler
                let n: usize = f[1].parse().unwrap(); let mut b = [u128::MAX; 3];
                let o = |s: &str| { let mut c: Vec<char> = s.chars().collect(); old::mask_card_numbers(&mut c); c.into_iter().collect::<String>() };
                for _ in 0..n {
                    let t = std::time::Instant::now(); std::hint::black_box(o(f[2])); b[0] = b[0].min(t.elapsed().as_nanos());
                    let t = std::time::Instant::now(); std::hint::black_box(security::cur::mask(f[2])); b[1] = b[1].min(t.elapsed().as_nanos());
                    let t = std::time::Instant::now(); std::hint::black_box(security::simp::mask(f[2])); b[2] = b[2].min(t.elapsed().as_nanos());
                }
                format!("{} {} {}", b[0], b[1], b[2])
            }
            "K" => { // rounds, content type, body: times of the whole request, interleaved
                let n: usize = f[1].parse().unwrap(); let (mut a, mut b) = (vec![], vec![]);
                for _ in 0..n { a.push(via(&new_r, f[2], f[3]).await.1); b.push(via(&old_r, f[2], f[3]).await.1); }
                a.sort(); b.sort(); format!("{} {} {} {}", a[0], a[n / 2], b[0], b[n / 2])
            }
            "G" => match f[1] { // made by the framework
                "csrf" => new::generate_csrf_token(),
                _ => new::mask_csrf_token(&new::generate_csrf_token()).unwrap(),
            },
            other => panic!("mode {other}"),
        };
        out.write_all(line.as_bytes()).unwrap(); out.write_all(b"\0").unwrap();
    }
}
