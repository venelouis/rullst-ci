//! Review harness: what the second step of an application with its own user
//! contract does when the account's sessions end in between.
use rullst::db::{Orm, sqlx};
use rullst::server::{Body, Request, StatusCode};
use rullst::web::axum::{Router, routing::post};
use tower::ServiceExt;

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
async fn contract_probe() {
    Orm::init("sqlite::memory:").await.unwrap();
    for migration in crate::migrations::get_migrations() { migration.up().await.unwrap(); }
    execute("INSERT INTO users (name, email, session_epoch) VALUES ('Own', 'own@example.test', 3)").await;
    let id = crate::auth_contract::find_account_by_email("own@example.test").await.unwrap().unwrap().id;
    let key = rullst::security::runtime::generate_mfa_secret();
    execute(&format!("INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({id}, '{key}', 1)")).await;
    let app = Router::new().route("/login/mfa", post(super::challenge_submit));
    let mut results = Vec::new();
    for case in ["nothing changed", "end_sessions between", "password changed, number not increased", "account deleted", "hook called with a fixed 0"] {
        execute("DELETE FROM mfa_challenges").await;
        execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
        let started = if case.contains("fixed 0") {
            super::second_step_at(id, 0, "/dashboard").await
        } else {
            super::second_step(id, "/dashboard").await
        };
        let challenge = cookie(&started.unwrap().unwrap(), "rullst_mfa_challenge").unwrap();
        match case {
            "end_sessions between" => crate::auth_contract::end_sessions(id).await.unwrap(),
            "password changed, number not increased" => execute("UPDATE users SET password_hash = 'other'").await,
            "account deleted" => execute("UPDATE users SET id = id + 1000").await,
            _ => {}
        }
        let code = rullst::security::runtime::generate_totp_code(&key).unwrap();
        let request = Request::builder().method("POST").uri("/login/mfa")
            .header("cookie", &challenge).header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!("code={code}"))).unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        let session = cookie(&answer, "rullst_session").is_some();
        assert_eq!(session, answer.status() == StatusCode::SEE_OTHER);
        results.push(format!("{case}: {} session={session}", answer.status().as_u16()));
        if case == "account deleted" { execute("UPDATE users SET id = id - 1000").await; }
    }
    println!("RESULT contract [{}] {}", std::env::var("CASE").unwrap(), results.join("; "));
}
