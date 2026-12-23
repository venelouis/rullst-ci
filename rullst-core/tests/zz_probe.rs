use base64::{Engine, engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as URL}};
use rand::RngExt;
use rullst_core::security::{CspNonce, generate_csrf_token, mask_csrf_token, mask_pii, pii_masking_middleware};
use rullst_core::web::{axum::{Router, body::Body, http::Request, middleware::from_fn, response::Html, routing::get}, tower::ServiceExt, tower_http::services::ServeDir};
const N: u32 = 100_000;
fn bytes<const L: usize>() -> [u8; L] { let mut b = [0u8; L]; rand::rng().fill(&mut b[..]); b }
fn hexs(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn b32(b: &[u8]) -> String { let a = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"; b.iter().map(|x| a[(x & 31) as usize] as char).collect() }
fn share(name: &str, mut make: impl FnMut() -> String) {
    let n = (0..N).filter(|_| { let p = format!("<input value=\"{}\">", make()); mask_pii(&p) != p }).count();
    println!("SHARE {n:>6} / {N}  {name}");
}
#[test]
fn shares() {
    share("control: hex 32 bytes + 8 (old form token, 80)", || format!("000001a3185c5000{}", hexs(&bytes::<32>())));
    share("CSRF token masked, base64url 86", || mask_csrf_token(&generate_csrf_token()).unwrap());
    share("CSRF cookie value alphanumeric 32", generate_csrf_token);
    share("CSP nonce base64 24", || CspNonce::generate().as_str().to_string());
    share("base64url 16 bytes (session reference, 22)", || URL.encode(bytes::<16>()));
    share("base64url 32 bytes (reset/e-mail login/passkey/api token, 43)", || URL.encode(bytes::<32>()));
    share("Studio approval 10 digits.base64url 43", || format!("1766449000.{}", URL.encode(bytes::<32>())));
    share("base64url 64 bytes (86, plain)", || URL.encode(bytes::<64>()));
    share("hex 8 bytes (hashed asset name, 16)", || format!("/static/css/app.{}.css", hexs(&bytes::<8>())));
    share("hex 16 bytes (32) = simple UUID-like", || hexs(&bytes::<16>()));
    share("hex 32 bytes (64: privacy proof, SHA-256, S3 signature)", || hexs(&bytes::<32>()));
    share("UUID v4 simple", || uuid::Uuid::new_v4().simple().to_string());
    share("UUID v4 hyphenated", || uuid::Uuid::new_v4().to_string());
    share("Base32 32 (TOTP secret)", || b32(&bytes::<32>()));
    share("SRI sha384 base64 64", || format!("sha384-{}", STANDARD.encode(bytes::<48>())));
    share("SRI sha512 base64 88", || format!("sha512-{}", STANDARD.encode(bytes::<64>())));
    share("Bunny embed URL (hex 64 + UUID)", || format!("https://iframe.mediadelivery.net/embed/123456/{}?token={}&expires=1766449000", uuid::Uuid::new_v4(), hexs(&bytes::<32>())));
    share("Bunny HLS URL (base64url 43 + UUID twice)", || { let v = uuid::Uuid::new_v4(); format!("https://v.example/bcdn_token=HS256-{}&expires=1766449000&token_path=%2F{v}%2F/{v}/playlist.m3u8", URL.encode(bytes::<32>())) });
    share("age challenge ra1 (JSON with a 32-number nonce, base64url, + tag 43)", || {
        let nonce = bytes::<32>().iter().map(u8::to_string).collect::<Vec<_>>().join(",");
        let json = format!("{{\"binding\":{{\"subject\":\"{}\",\"tenant\":\"t1\",\"audience\":\"app\",\"action\":\"signup\"}},\"policy\":{{\"minimum\":18}},\"method\":\"document\",\"threshold\":18,\"nonce\":[{nonce}],\"issued_at\":1766449000,\"expires_at\":1766449300}}", hexs(&bytes::<32>()));
        format!("ra1.active.{}.{}", URL.encode(json), URL.encode(bytes::<32>())) });
    share("decimal id of 13+ digits (milliseconds, snowflake)", || rand::rng().random_range(1_000_000_000_000u64..u64::MAX).to_string());
}
#[test]
fn files() {
    for p in std::env::var("ZZ_FILES").unwrap().lines() {
        let Ok(t) = std::fs::read_to_string(format!("../{p}")) else { continue };
        let m = mask_pii(&t);
        if m != t {
            let i = t.bytes().zip(m.bytes()).position(|(a, b)| a != b).unwrap_or(0);
            let cut = |s: &str| s.chars().skip(s[..s.floor_char_boundary(i)].chars().count().saturating_sub(30)).take(70).collect::<String>().replace('\n', " ");
            println!("FILE {p}\n   was {}\n   now {}", cut(&t), cut(&m));
        }
    }
}
#[rullst_core::runtime::main]
async fn run() {
    let dir = std::env::temp_dir().join("zz"); std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.js"), "let a=9007199254740991;").unwrap();
    let app = Router::new().nest_service("/static", ServeDir::new(&dir))
        .route("/h", get(|| async { Html("id 9007199254740991") }))
        .route("/j", get(|| async { rullst_core::extract::Json("9007199254740991") }))
        .layer(from_fn(pii_masking_middleware));
    for u in ["/static/a.js", "/h", "/j"] {
        let r = app.clone().oneshot(Request::get(u).body(Body::empty()).unwrap()).await.unwrap();
        let b = rullst_core::body::to_bytes(r.into_body(), 9999).await.unwrap();
        println!("SERVE {u} {}", String::from_utf8_lossy(&b));
    }
}
#[test]
fn serve() { run() }
