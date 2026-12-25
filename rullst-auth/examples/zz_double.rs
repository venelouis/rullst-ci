//! Sign-ins of one account that start together, as from a double click; no kills.
use rullst_auth::session_registry::*;
use std::sync::Arc;
use std::time::Duration;
const KEY: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCD";

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let url = std::env::var("URL").unwrap();
    let groups: i32 = std::env::var("GROUPS").map_or(1_000, |v| v.parse().unwrap());
    let pool = sqlx::mysql::MySqlPoolOptions::new().max_connections(10).min_connections(10).connect(&url).await.unwrap();
    for sql in ["DROP TABLE IF EXISTS rullst_auth_sessions"] { sqlx::raw_sql(sql).execute(&pool).await.unwrap(); }
    let registry = MySqlSessionRegistry::open(pool).await.unwrap();
    let sign_in = |user: i32| { let registry = registry.clone(); async move { registry.create_session(&NewSession::new(user, 0), KEY, unix_now().unwrap()).await.is_ok() } };
    // 1,000 accounts with two sessions each, and one with 50, the most an account keeps.
    for user in 1..=1_000 { for _ in 0..2 { assert!(sign_in(user).await); } }
    for _ in 0..50 { assert!(sign_in(5_000).await); }
    println!("ready");
    for full in [false, true] {
        for size in [2_usize, 3, 5] {
            let (mut refused, mut none, mut some_refused) = (0, 0, 0); let mut times = Vec::new();
            for group in 0..groups {
                eprintln!("CELL full={full} size={size}");
                let user = if full { 5_000 } else { (group * 617) % 1_000 + 1 };
                let gate = Arc::new(tokio::sync::Barrier::new(size));
                let mut tasks = tokio::task::JoinSet::new();
                for _ in 0..size { let (gate, call) = (gate.clone(), sign_in(user)); tasks.spawn(async move { gate.wait().await; let from = std::time::Instant::now(); (call.await, from.elapsed()) }); }
                let mut ok = 0;
                while let Some(done) = tasks.join_next().await { let (good, time) = done.unwrap(); ok += usize::from(good); times.push(time); }
                refused += size - ok; none += usize::from(ok == 0); some_refused += usize::from(ok < size);
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            times.sort_unstable(); let at = |part: usize| times[(times.len() - 1) * part / 1000]; let over = times.iter().filter(|t| t.as_millis() >= 50).count(); let slowest = format!("p50 {:.1?} p99 {:.1?} p99.9 {:.1?} max {:.0?}, over 50 ms: {over}", at(500), at(990), at(999), at(1000));
            println!("{} | {size} at once | refused {refused:5} of {:5} | groups with a refusal {some_refused:4} of {groups} | groups with none signed in {none} | slowest {slowest}", if full { "account at its limit of 50" } else { "account with a few sessions" }, size as i32 * groups);
        }
    }
}
