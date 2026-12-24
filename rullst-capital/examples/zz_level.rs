//! Review probe, SQLx alone: the isolation level of the transaction after
//! `SET TRANSACTION` + a refused `BEGIN`, told by behaviour: two plain reads
//! with a commit of another connection between them (changed: READ COMMITTED).
use rullst_orm::sqlx::{self, Connection, Row, mysql::MySqlConnection};
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
const SET: &str = "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";
async fn level(c: &mut MySqlConnection, other: &mut MySqlConnection, id: i64) -> Result<&'static str, sqlx::Error> {
    let read = "SELECT n FROM zv WHERE id = ?";
    let mut tx = c.begin().await?;
    let first: i64 = sqlx::query(read).bind(id).fetch_one(&mut *tx).await?.get("n");
    sqlx::query("UPDATE zv SET n = n + 1 WHERE id = ?").bind(id).execute(other).await?;
    let second: i64 = sqlx::query(read).bind(id).fetch_one(&mut *tx).await?.get("n");
    tx.rollback().await?;
    Ok(if first == second { "REPEATABLE" } else { "COMMITTED" })
}
#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap(); let mut a = MySqlConnection::connect(&url).await.unwrap();
    for s in ["DROP TABLE IF EXISTS zv", "CREATE TABLE zv (id BIGINT PRIMARY KEY, n BIGINT NOT NULL) ENGINE=InnoDB", "INSERT INTO zv VALUES (0,0),(1,0),(2,0),(3,0)"] { sqlx::raw_sql(s).execute(&mut a).await.unwrap(); }
    let count = Arc::new(Mutex::new(BTreeMap::<String, u64>::new())); let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
    for w in 0..4_i64 { let (url, count) = (url.clone(), count.clone()); tasks.spawn(async move {
        let mut other = MySqlConnection::connect(&url).await.unwrap(); let mut round = 0_u64;
        while start.elapsed() < Duration::from_secs(30) {
            // A fresh connection every 200 rounds, so that a broken one cannot spoil the run.
            let mut c = MySqlConnection::connect(&url).await.unwrap(); let me: i64 = sqlx::query("SELECT CAST(CONNECTION_ID() AS SIGNED) AS i").fetch_one(&mut c).await.unwrap().get("i");
            let (stop, armed) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
            let killers: Vec<_> = (0..2).map(|_| { let (url, stop, armed) = (url.clone(), stop.clone(), armed.clone()); tokio::spawn(async move { let mut k = MySqlConnection::connect(&url).await.unwrap(); while !stop.load(SeqCst) { if armed.load(SeqCst) { let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {me}"))).execute(&mut k).await; } else { tokio::time::sleep(Duration::from_micros(50)).await; } } }) }).collect();
            for _ in 0..200 { round += 1; if start.elapsed() > Duration::from_secs(30) { break; }
                if tokio::time::timeout(Duration::from_secs(5), sqlx::raw_sql(SET).execute(&mut c)).await.map_or(true, |r| r.is_err()) { *count.lock().unwrap().entry("SET failed or unanswered".into()).or_default() += 1; break; }
                let way = if round % 20 == 0 { "control, no BEGIN".to_string() } else {
                    armed.store(true, SeqCst);
                    let begun = tokio::time::timeout(Duration::from_secs(5), async { match c.begin().await { Ok(tx) => { armed.store(false, SeqCst); let _ = tx.rollback().await; Ok(()) } Err(e) => Err(e.to_string()) } }).await;
                    armed.store(false, SeqCst);
                    match begun { Err(_) => { *count.lock().unwrap().entry("BEGIN without answer in 5 s".into()).or_default() += 1; break; } Ok(Ok(())) => "BEGIN ok".into(), Ok(Err(e)) => format!("BEGIN refused ({})", e.chars().take(60).collect::<String>()) }
                };
                tokio::time::sleep(Duration::from_millis(2)).await; // the last KILL has landed
                let mut seen = vec![]; for _ in 0..2 { seen.push(match tokio::time::timeout(Duration::from_secs(5), level(&mut c, &mut other, w)).await { Ok(Ok(l)) => l, Ok(Err(_)) => "error", Err(_) => "NO ANSWER" }); }
                *count.lock().unwrap().entry(format!("{way}: next {}, then {}", seen[0], seen[1])).or_default() += 1;
                if seen.contains(&"NO ANSWER") { break; }
            }
            stop.store(true, SeqCst); for k in killers { let _ = k.await; }
        }
    }); }
    while let Some(d) = tasks.join_next().await { d.unwrap(); }
    for (k, v) in count.lock().unwrap().iter() { println!("  {v:>6}  {k}"); }
}
