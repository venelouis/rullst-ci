//! Review probe: the outbox under KILL QUERY. Every event must be handled at
//! least once; counts the ones handled more often and the ones never handled.
use rullst_orm::{Orm, Outbox, sqlx::{self, Row, mysql::MySqlPoolOptions}};
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
#[tokio::main]
async fn main() {
    let (url, safe) = (std::env::var("URL").unwrap(), std::env::var("SAFE_URL").unwrap()); let events: i64 = 12_000;
    Orm::init(&url).await.unwrap(); Outbox::install().await.unwrap();
    let admin = MySqlPoolOptions::new().max_connections(3).connect(&safe).await.unwrap();
    for n in 0..events / 500 { let mut tx = Orm::begin_transaction().await.unwrap(); for k in 0..500 { Outbox::enqueue_with_tx(&mut tx, "s", format!("e{}", n * 500 + k), "kind", &serde_json::json!({"n": k})).await.unwrap(); } tx.commit().await.unwrap(); }
    let stop = Arc::new(AtomicBool::new(false)); let count = Arc::new(Mutex::new(BTreeMap::<String, u64>::new())); let handled = Arc::new(Mutex::new(BTreeMap::<i64, u64>::new()));
    let killer = { let (stop, admin) = (stop.clone(), admin.clone()); tokio::spawn(async move { let (mut x, mut kills) = (7_u64, 0_u64); if std::env::var("CALM").is_ok() { return 0; }
        while !stop.load(SeqCst) { let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE USER = 'app'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect(); if ids.is_empty() { continue; } x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; } } kills }) };
    let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new(); let last = Arc::new(Mutex::new(Instant::now()));
    for w in 0..8 { let (count, handled, last) = (count.clone(), handled.clone(), last.clone()); tasks.spawn(async move { let note = |t: String| *count.lock().unwrap().entry(t).or_default() += 1;
        while start.elapsed() < Duration::from_secs(150) && last.lock().unwrap().elapsed() < Duration::from_secs(9) {
            match Outbox::claim_next("s", format!("w{w}"), 3, 100).await { Ok(Some(e)) => { *last.lock().unwrap() = Instant::now(); *handled.lock().unwrap().entry(e.id).or_default() += 1;
                    match Outbox::acknowledge(e.id, e.claim_key.clone()).await { Ok(true) => note("acknowledge Ok(true)".into()), Ok(false) => note("acknowledge Ok(false): LEASE STILL OURS, sent again later".into()), Err(_) => note("acknowledge error".into()) } }
                Ok(None) => { note("claim None".into()); tokio::time::sleep(Duration::from_millis(5)).await; } Err(_) => note("claim error".into()) }
        } }); }
    while let Some(d) = tasks.join_next().await { d.unwrap(); } stop.store(true, SeqCst);
    let handled = handled.lock().unwrap(); let twice = handled.values().filter(|n| **n > 1).count();
    let rest = sqlx::query("SELECT CONCAT(status, ' ', COUNT(*), ', most attempts ', MAX(attempts)) AS t FROM rullst_outbox GROUP BY status").fetch_all(&admin).await.unwrap().iter().map(|r| r.get::<String, _>("t")).collect::<Vec<_>>();
    println!("  kills {}, events {events}, handled {} ({twice} more than once), rows {rest:?}, {:?}", killer.await.unwrap(), handled.len(), count.lock().unwrap());
}
