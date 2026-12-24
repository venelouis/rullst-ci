//! Review probe: does READ COMMITTED of a repeated begin that failed reach the
//! next caller of the pool? The pool is the one `SqlQuotaStore::connect` opens.
use rullst_capital::*;
use rullst_orm::sqlx::{self, AnyPool, Row, any::AnyPoolOptions};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};
const SET: &str = "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";
async fn level(pool: &AnyPool, other: &AnyPool) -> Result<String, sqlx::Error> {
    let read = "SELECT n FROM zl WHERE id = 1"; let mut tx = pool.begin().await?;
    let first: i64 = sqlx::query(read).fetch_one(&mut *tx).await?.get("n");
    sqlx::query("UPDATE zl SET n = n + 1 WHERE id = 1").execute(other).await?;
    let second: i64 = sqlx::query(read).fetch_one(&mut *tx).await?.get("n");
    tx.rollback().await?; Ok(if first == second { "REPEATABLE" } else { "COMMITTED" }.into())
}
#[tokio::main]
async fn main() {
    sqlx::any::install_default_drivers();
    let (url, safe) = (std::env::var("URL").unwrap(), std::env::var("SAFE_URL").unwrap());
    let admin = AnyPoolOptions::new().max_connections(6).connect(&safe).await.unwrap();
    for sql in ["DROP TABLE IF EXISTS zl", "CREATE TABLE zl (id BIGINT PRIMARY KEY, n BIGINT NOT NULL) ENGINE=InnoDB", "INSERT INTO zl VALUES (0,0),(1,0),(2,0),(3,0),(4,0),(5,0),(6,0),(7,0),(8,0),(9,0),(10,0),(11,0),(12,0),(13,0),(14,0),(15,0),(16,0),(17,0),(18,0),(19,0),(20,0),(21,0),(22,0),(23,0),(24,0),(25,0),(26,0),(27,0),(28,0),(29,0),(30,0),(31,0)", "INSERT INTO zl SELECT id + 32, 0 FROM zl"] { sqlx::raw_sql(sql).execute(&admin).await.unwrap(); }
    let store = SqlQuotaStore::connect(url).await.unwrap(); let pool = store.pool().clone();
    println!("  before: {:?}", level(&pool, &admin).await);
    { let mut c = pool.acquire().await.unwrap(); sqlx::raw_sql(SET).execute(&mut *c).await.unwrap(); }
    tokio::time::sleep(Duration::from_millis(50)).await; println!("  control, SET left on a connection of the pool: {:?}", level(&pool, &admin).await);
    let (stop, armed) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true)));
    let killers: Vec<_> = (0..2_u64).map(|k| { let (stop, armed, admin) = (stop.clone(), armed.clone(), admin.clone()); tokio::spawn(async move { let (mut x, mut kills) = (7 + k, 0_u64);
        while !stop.load(SeqCst) { if !armed.load(SeqCst) { tokio::time::sleep(Duration::from_micros(200)).await; continue; }
            let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE USER = 'app'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect(); if ids.is_empty() { continue; }
            for _ in 0..10 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; if armed.load(SeqCst) && sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; } } } kills }) }).collect();
    let (ok, failed, leaked, checked, hung) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)); let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        match tokio::time::timeout(Duration::from_secs(5), rullst_orm::__begin_on_with(&pool, Some(SET))).await {
            Err(_) => { hung.fetch_add(1, SeqCst); }
            Ok(Ok(tx)) => { ok.fetch_add(1, SeqCst); let _ = tx.rollback().await; }
            Ok(Err(_)) => { failed.fetch_add(1, SeqCst); armed.store(false, SeqCst); tokio::time::sleep(Duration::from_millis(3)).await;
                // Another caller, on whatever connection the pool gives out next.
                for _ in 0..2 { if let Ok(l) = level(&pool, &admin).await { checked.fetch_add(1, SeqCst); if l.contains("COMMITTED") { leaked.fetch_add(1, SeqCst); } } }
                armed.store(true, SeqCst); }
        }
    }
    stop.store(true, SeqCst); let mut kills = 0; for k in killers { kills += k.await.unwrap(); }
    println!("  kills {kills}; begins {}, refused {}, no answer {}; transactions of other callers after a refusal {}, AT READ COMMITTED {}", ok.load(SeqCst), failed.load(SeqCst), hung.load(SeqCst), checked.load(SeqCst), leaked.load(SeqCst));
}
