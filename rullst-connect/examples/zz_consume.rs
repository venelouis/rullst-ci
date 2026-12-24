//! Review probe: what `take` answers when KILL QUERY stops a statement.
use rullst_connect::challenge::*;
use sqlx::{Row, mysql::MySqlPoolOptions};
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
const NOW: u64 = 1_800_000_000;
#[tokio::main]
async fn main() {
    let (url, safe) = (std::env::var("URL").unwrap(), std::env::var("SAFE_URL").unwrap());
    let checker = SqlChallengeStore::open(MySqlPoolOptions::new().max_connections(8).connect(&safe).await.unwrap(), 100_000).await.unwrap();
    let store = SqlChallengeStore::open(MySqlPoolOptions::new().max_connections(8).connect(&url).await.unwrap(), 100_000).await.unwrap();
    let stop = Arc::new(AtomicBool::new(false)); let count = Arc::new(Mutex::new(BTreeMap::<String, u64>::new()));
    let killer = { let stop = stop.clone(); tokio::spawn(async move { let admin = MySqlPoolOptions::new().max_connections(1).connect(&safe).await.unwrap(); let (mut x, mut kills) = (7_u64, 0_u64);
        while !stop.load(SeqCst) { let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE USER = 'app'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect(); if ids.is_empty() { continue; } x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; } } kills }) };
    let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..8 { let (store, checker, count) = (store.clone(), checker.clone(), count.clone()); tasks.spawn(async move { while start.elapsed() < Duration::from_secs(25) {
        let c = LoginChallenge::new("google", "s1234567890123456789012345678901", None, "v123456789012345678901234567890123456789012", None, NOW, NOW + 600).unwrap();
        let id = loop { if let Ok(id) = checker.save(&c).await { break id; } };
        let first = match tokio::time::timeout(Duration::from_secs(5), store.take(&id, NOW)).await { Ok(Ok(_)) => "Ok".to_string(), Ok(Err(e)) => format!("{e:?}"), Err(_) => "no answer in 5 s".into() };
        let again = loop { match checker.take(&id, NOW).await { Ok(_) => break "consumed only by the second take", Err(ChallengeError::NotFound) => break "gone", Err(_) => {} } };
        *count.lock().unwrap().entry(format!("take {first}: {again}")).or_default() += 1;
    } }); }
    while let Some(d) = tasks.join_next().await { d.unwrap(); } stop.store(true, SeqCst);
    println!("  kills {}", killer.await.unwrap()); for (t, n) in count.lock().unwrap().iter() { println!("  {n:7} {t}"); }
}
