#![allow(clippy::unwrap_used)]
static SAVED: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());
use rullst::extract::{Extension, Form};
use rullst::response::{IntoResponse, Redirect, Response};
use rullst::security::CsrfToken;
use rullst::security::runtime::SecurityError;
use rullst::security::runtime::form_guard::{FormCheck, FormGuard, contains_link};
use rullst::{Markup, html};

#[derive(serde::Deserialize)]
struct Contact {
    message: String,
    #[serde(default)] // a missing field is an empty string: `Invalid`
    form_stamp: String,
    #[serde(default)]
    leave_empty: String,
}

/// Call it once at start-up, with `rullst::auth::get_app_key()?` for example,
/// and add the guard to the routes: `.layer(Extension(guard))`.
fn contact_guard(app_key: &[u8]) -> Result<FormGuard, SecurityError> {
    // 3 seconds to 2 hours; change them with `try_with_times(min, max)`.
    FormGuard::try_new(app_key, "contact")
}

fn contact_form(csrf: &CsrfToken, stamp: &str, message: &str, notice: &str) -> Markup {
    html! {
        <form method="post" action="/contact">
            <input type="hidden" name="_token" value={csrf.as_str()} />
            <input type="hidden" name="form_stamp" value={stamp} />
            <p role="status">{notice}</p>
            <label for="message">Message</label>
            <textarea id="message" name="message" required>{message}</textarea>
            <div class="form-extra" aria-hidden="true">
                <label for="leave_empty">Leave this field empty</label>
                <input id="leave_empty" name="leave_empty" tabindex="-1" autocomplete="off" />
            </div>
            <button>Send</button>
        </form>
    }
}

async fn show_contact(
    Extension(csrf): Extension<CsrfToken>,
    Extension(guard): Extension<FormGuard>,
) -> Markup {
    contact_form(&csrf, &guard.issue(), "", "")
}

async fn send_contact(
    Extension(csrf): Extension<CsrfToken>,
    Extension(guard): Extension<FormGuard>,
    Form(form): Form<Contact>,
) -> Response {
    let looks_automated = match guard.check(&form.form_stamp, &form.leave_empty) {
        FormCheck::Accepted => false,
        FormCheck::Expired | FormCheck::Invalid => {
            // Nothing is lost: the text comes back with a new time stamp.
            let notice = "This page was open for too long. Please send your message again.";
            return contact_form(&csrf, &guard.issue(), &form.message, notice).into_response();
        }
        // `Suspicious`, and any result a later version adds.
        _ => true,
    };
    let marked = looks_automated || contains_link(&form.message);
    save_message(&form.message, marked).await;
    Redirect::to("/contact/thanks").into_response()
}

/// Your storage: a person reviews the marked messages later.
async fn save_message(message: &str, marked: bool) {
    SAVED.lock().unwrap().push((message.to_string(), marked));
}

use rullst::web::axum::{Router, body::Body, http::Request, routing::get};
use rullst::web::tower::ServiceExt;
use std::time::{Duration, SystemTime};
const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

fn field(html: &str, name: &str) -> String {
    let at = html.find(&format!("name=\"{name}\" value=\"")).expect(name);
    html[at..].split('"').nth(3).unwrap().to_string()
}
async fn text(r: Response) -> (u16, String, Option<String>) {
    let s = r.status().as_u16();
    let c = r.headers().get("set-cookie").map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let b = rullst::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
    (s, String::from_utf8(b.to_vec()).unwrap(), c)
}

#[tokio::test]
async fn journeys() {
    let guard = contact_guard(KEY).unwrap();
    let app = Router::new().route("/contact", get(show_contact).post(send_contact))
        .layer(Extension(guard.clone()))
        .layer(rullst::middleware::from_fn(rullst::security::csrf_middleware));
    let get_page = || async { text(app.clone().oneshot(Request::get("/contact").body(Body::empty()).unwrap()).await.unwrap()).await };
    let (_, page, cookie) = get_page().await;
    let cookie = cookie.unwrap();
    println!("PAGE {page}");
    let post = |body: String| { let app = app.clone(); let cookie = cookie.clone(); async move {
        text(app.oneshot(Request::post("/contact").header("cookie", cookie).header("content-type", "application/x-www-form-urlencoded").body(Body::from(body)).unwrap()).await.unwrap()).await } };
    let csrf = field(&page, "_token");
    let ago = |s: u64| guard.issue_at(SystemTime::now() - Duration::from_secs(s));
    let old = ago(3 * 3600);
    // Left open, sent, form comes back, person presses Send at once, then again after "back".
    let (s, again, _) = post(format!("_token={csrf}&message=Ol%C3%A1+%3C%2Ftextarea%3E%22&form_stamp={old}&leave_empty=")).await;
    println!("EXPIRED {s} {again}");
    let (csrf2, stamp2) = (field(&again, "_token"), field(&again, "form_stamp"));
    assert_ne!(stamp2, old);
    let (s, _, _) = post(format!("_token={csrf2}&message=again&form_stamp={stamp2}&leave_empty=")).await; println!("RESENT AT ONCE {s}");
    let (s, _, _) = post(format!("_token={csrf}&message=back&form_stamp={old}&leave_empty=")).await; println!("BACK+OLD {s}");
    let (s, _, _) = post(format!("_token={csrf}&message=ok&form_stamp={}&leave_empty=", ago(60))).await; println!("OK {s}");
    let (s, _, _) = post(format!("_token={csrf}&message=nohoney&form_stamp={}", ago(60))).await; println!("NO HONEYPOT FIELD {s}");
    let (s, _, _) = post(format!("_token={csrf}&message=filled&form_stamp={}&leave_empty=x", ago(60))).await; println!("FILLED {s}");
    let (s, b, _) = post(format!("_token={csrf}&message=nostamp&leave_empty=")).await; println!("NO STAMP {s} text back {}", b.contains("nostamp"));
    let (s, b, _) = post(format!("_token={csrf}&form_stamp={}&leave_empty=", ago(60))).await; println!("NO MESSAGE {s} {b}");
    println!("SAVED {:?}", SAVED.lock().unwrap());
}

#[test]
fn pii_masking_and_tokens() {
    let guard = contact_guard(KEY).unwrap();
    let cookie = rullst::security::generate_csrf_token();
    let base = SystemTime::now();
    let (n, mut bad, mut bad_csrf, mut example) = (100_000u64, 0, 0, None);
    for i in 0..n {
        let t = guard.issue_at(base - Duration::from_millis(5_000 + i * 60));
        let page = format!("<input type=\"hidden\" name=\"form_stamp\" value=\"{t}\" />");
        let masked = rullst::security::mask_pii(&page);
        let sent = field(&masked, "form_stamp");
        if guard.check(&sent, "") != FormCheck::Accepted { bad += 1; example.get_or_insert((t, sent)); }
        let c = rullst::security::mask_csrf_token(&cookie).unwrap();
        if rullst::security::mask_pii(&c) != c { bad_csrf += 1; }
    }
    println!("PII masking: {bad} of {n} form tokens invalid, {bad_csrf} CSRF tokens changed; {example:?}");
    println!("textarea: {}", rullst::security::mask_pii("<textarea>Me escreva: ana.silva@exemplo.com ou 11 99999-0000</textarea>"));
    for t in ["+55 11 99999-0000", "+55 (11) 99999-0000", "11 99999-0000", "12345678901234567890123"] { println!("phone/digits {t} -> {}", rullst::security::mask_pii(t)); }
}
#[tokio::test]
async fn through_the_masking_middleware() {
    let guard = contact_guard(KEY).unwrap();
    let app = Router::new().route("/contact", get(show_contact)).layer(Extension(guard.clone()))
        .layer(rullst::middleware::from_fn(rullst::security::csrf_middleware))
        .layer(rullst::middleware::from_fn(rullst::security::pii_masking_middleware));
    let mut bad = 0;
    for _ in 0..3000 {
        let (_, page, _) = text(app.clone().oneshot(Request::get("/contact").body(Body::empty()).unwrap()).await.unwrap()).await;
        if guard.check(&field(&page, "form_stamp"), "") == FormCheck::Invalid { bad += 1; }
    }
    println!("middleware: {bad} of 3000 invalid");
}
