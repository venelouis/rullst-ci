//! Review probe: is a session still accepted after a revocation answered Ok?
use rullst_auth::session_registry::*;
use sqlx::{Row, MySqlPool, mysql::MySqlPoolOptions};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};
const KEY: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCD";

async fn pool(url: &str, size: u32, first: &'static str) -> MySqlPool {
    MySqlPoolOptions::new().max_connections(size).after_connect(move |c, _| Box::pin(async move { if !first.is_empty() { sqlx::raw_sql(first).execute(c).await?; } Ok(()) })).connect(url).await.unwrap()
}

#[tokio::main]
async fn main() {
    let (url, safe) = (std::env::var("URL").unwrap(), std::env::var("SAFE_URL").unwrap());
    let secs: u64 = std::env::var("SECS").map_or(15, |v| v.parse().unwrap());
    let stop_by = std::env::var("STOP").unwrap(); // kill | kill-conn | limit | cancel | none
    let first: &'static str = if stop_by == "limit" { Box::leak(format!("SET SESSION max_statement_time={}", std::env::var("LIMIT").unwrap_or("0.002".into())).into_boxed_str()) } else { "" };
    let app = pool(&url, 10, first).await;
    let check_pool = pool(&safe, 10, "").await;
    let registry = MySqlSessionRegistry::open(app.clone()).await.unwrap_or_else(|e| panic!("{e:?}"));
    let checker = MySqlSessionRegistry::connect(check_pool.clone()).await.unwrap();
    for way in ["revoke_token (sign_out)", "revoke (current)", "revoke_session (one device)", "revoke_other_sessions", "revoke_all_sessions", "revoke_all_sessions_on, then commit"] {
        let stop = Arc::new(AtomicBool::new(false));
        let killer = { let (safe, stop, stop_by) = (safe.clone(), stop.clone(), stop_by.clone()); tokio::spawn(async move {
            let mut kills = 0_u64; if !stop_by.starts_with("kill") { return 0; }
            let admin = pool(&safe, 1, "").await; let mut x = 7_u64;
            while !stop.load(SeqCst) {
                let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE USER = 'app'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect();
                if ids.is_empty() { continue; }
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL {} {}", if stop_by == "kill" { "QUERY" } else { "CONNECTION" }, ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; }
            }
            kills
        })};
        let seen: Arc<Mutex<BTreeMap<String, u64>>> = Arc::default();
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for worker in 0..16_i32 {
            let (registry, checker, seen, app, cancel) = (registry.clone(), checker.clone(), seen.clone(), app.clone(), stop_by == "cancel");
            tasks.spawn(async move {
                let user = worker + 1; let mut x = (worker as u64 + 3) * 7919;
                while start.elapsed() < Duration::from_secs(secs) {
                    let now = unix_now().unwrap();
                    while checker.revoke_all_sessions(user).await.is_err() {}
                    let mut tokens = Vec::new();
                    for _ in 0..3 { loop { match checker.create_session(&NewSession::new(user, 0), KEY, now).await { Ok(issued) => { *seen.lock().unwrap().entry("(sign-ins)".into()).or_default() += 1; tokens.push(issued.token().to_string()); break; } Err(_) => *seen.lock().unwrap().entry("(sign-ins refused, repeated)".into()).or_default() += 1 } } }
                    let current = loop { if let Ok(c) = checker.authenticate(&tokens[0], KEY, now).await { break c; } };
                    let call = async { match way {
                        "revoke_token (sign_out)" => registry.revoke_token(&tokens[0], KEY).await.map(u64::from),
                        "revoke (current)" => registry.revoke(current.current()).await.map(u64::from),
                        "revoke_session (one device)" => registry.revoke_session(user, current.current().reference()).await.map(u64::from),
                        "revoke_other_sessions" => registry.revoke_other_sessions(current.current()).await,
                        "revoke_all_sessions" => registry.revoke_all_sessions(user).await,
                        _ => { let mut tx = app.begin().await.map_err(|_| SessionRegistryError::Unavailable)?; let n = MySqlSessionRegistry::revoke_all_sessions_on(&mut tx, user).await?; tx.commit().await.map_err(|_| SessionRegistryError::Unavailable)?; Ok(n) }
                    }};
                    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                    let answer = if cancel { match tokio::time::timeout(Duration::from_micros(x % 1500), call).await { Ok(a) => Some(a), Err(_) => { tokio::time::sleep(Duration::from_millis(20)).await; None } } } else { Some(call.await) };
                    let mut valid = Vec::new();
                    for token in &tokens { valid.push(loop { match checker.authenticate(token, KEY, now).await { Ok(_) => break true, Err(e) if e.is_signed_out() => break false, Err(_) => {} } }); }
                    let should = match way { "revoke_other_sessions" => vec![true, false, false], "revoke_all_sessions" | "revoke_all_sessions_on, then commit" => vec![false; 3], _ => vec![false, true, true] };
                    let text = match answer { Some(Ok(n)) if valid == should => format!("Ok({n}), revoked"), Some(Ok(n)) => format!("Ok({n}) BUT STILL VALID {valid:?}"), Some(Err(e)) => format!("Err({e:?}), {}", if valid == should { "revoked" } else { "still valid" }), None => format!("no answer, {}", if valid == should { "revoked" } else { "still valid" }) };
                    *seen.lock().unwrap().entry(text).or_default() += 1;
                }
            });
        }
        while let Some(done) = tasks.join_next().await { done.unwrap(); }
        stop.store(true, SeqCst);
        println!("  {way:36} stops {:5} | {:?}", killer.await.unwrap(), seen.lock().unwrap());
    }
}
