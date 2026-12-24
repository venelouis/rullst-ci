//! Review harness: a password change at every point of the second step of an
//! application with its own user contract. The contract calls `at(n)`.
use rullst::db::{Orm, sqlx};
use rullst::server::{Body, Request, StatusCode};
use rullst::web::axum::{Router, middleware::from_fn, routing::{get, post}};
use std::sync::Mutex;
use tower::ServiceExt;

/// The point at which each half of the change runs; -1 when none is left.
static HALVES: Mutex<[i32; 2]> = Mutex::new([-1, -1]);
pub async fn at(point: i32) {
    for half in 0..2 {
        let due = { let mut halves = HALVES.lock().unwrap(); let due = halves[half] == point; if due { halves[half] = -1; } due };
        if due { crate::auth_contract::change(half).await; }
    }
}
async fn execute(sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(Orm::pool().unwrap()).await.unwrap();
}
fn cookie(response: &rullst::server::Response, name: &str) -> Option<String> {
    response.headers().get_all("set-cookie").iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .find(|p| p.starts_with(&format!("{name}=")) && p.len() > name.len() + 1)
        .map(str::to_owned)
}

#[tokio::test]
async fn contract_points() {
    Orm::init("sqlite::memory:").await.unwrap();
    for migration in crate::migrations::get_migrations() { migration.up().await.unwrap(); }
    execute("CREATE TABLE own_sessions (token TEXT PRIMARY KEY, user_id INTEGER NOT NULL)").await;
    execute("INSERT INTO users (id, name, email, session_epoch) VALUES (1, 'Own', 'own@example.test', 3)").await;
    let key = rullst::security::runtime::generate_mfa_secret();
    execute(&format!("INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES (1, '{key}', 1)")).await;
    let app = Router::new().route("/login/mfa", post(super::challenge_submit))
        .route("/private", get(|| async { "in" }).layer(from_fn(crate::auth_contract::require_account)));
    let (mut refused, mut dead, mut usable, mut rows_left, mut runs) = (0, 0, Vec::new(), Vec::new(), 0);
    // Points: 0 before the code, 1 and 2 around the read of the contract's
    // sign_in_cookie, 3 after its cookie is made, 4 and 5 around the read of
    // find_account, 6 after the answer. 9: no change at all.
    for first in 0..=6 {
        for second in first..=6 {
            runs += 1;
            execute("DELETE FROM mfa_challenges").await;
            execute("DELETE FROM own_sessions").await;
            execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
            let started = super::second_step(1, "/dashboard").await.unwrap().unwrap();
            let challenge = cookie(&started, "rullst_mfa_challenge").unwrap();
            *HALVES.lock().unwrap() = [first, second];
            at(0).await;
            let code = rullst::security::runtime::generate_totp_code(&key).unwrap();
            let request = Request::builder().method("POST").uri("/login/mfa").header("cookie", &challenge)
                .header("content-type", "application/x-www-form-urlencoded").body(Body::from(format!("code={code}"))).unwrap();
            let answer = app.clone().oneshot(request).await.unwrap();
            // Points that this order of the function never reached.
            for point in 1..=6 { at(point).await; }
            let (rows,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM own_sessions").fetch_one(Orm::pool().unwrap()).await.unwrap();
            match cookie(&answer, "rullst_session") {
                None => { refused += 1; if rows > 0 { rows_left.push((first, second)); } }
                Some(session) => {
                    let request = Request::builder().uri("/private").header("cookie", session).body(Body::empty()).unwrap();
                    if app.clone().oneshot(request).await.unwrap().status() == StatusCode::OK { usable.push((first, second)); } else { dead += 1; }
                }
            }
        }
    }
    // Without a change the session works.
    execute("DELETE FROM mfa_challenges").await;
    execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
    let started = super::second_step(1, "/dashboard").await.unwrap().unwrap();
    let challenge = cookie(&started, "rullst_mfa_challenge").unwrap();
    let code = rullst::security::runtime::generate_totp_code(&key).unwrap();
    let request = Request::builder().method("POST").uri("/login/mfa").header("cookie", &challenge)
        .header("content-type", "application/x-www-form-urlencoded").body(Body::from(format!("code={code}"))).unwrap();
    let session = cookie(&app.clone().oneshot(request).await.unwrap(), "rullst_session").unwrap();
    let request = Request::builder().uri("/private").header("cookie", session).body(Body::empty()).unwrap();
    let works = app.clone().oneshot(request).await.unwrap().status() == StatusCode::OK;
    println!("RESULT points [{}] {runs} orders: refused {refused}, session issued but ended {dead}, usable after the change {usable:?}; session rows left behind on refusal {rows_left:?}; without a change it works: {works}", std::env::var("CASE").unwrap());
}
