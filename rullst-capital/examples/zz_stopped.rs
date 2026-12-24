//! Review probe, SQLx alone: which ways of stopping an UPDATE or DELETE answer
//! "OK" and how many rows it had really changed. Ten rows per statement.
use rullst_orm::sqlx::{self, Connection, Row, mysql::{MySqlConnection, MySqlPoolOptions}};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};
#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap();
    let maria = std::env::var("MARIA").is_ok();
    let admin = MySqlPoolOptions::new().max_connections(20).connect(&url).await.unwrap();
    for sql in ["DROP TABLE IF EXISTS zs", "CREATE TABLE zs (id BIGINT PRIMARY KEY AUTO_INCREMENT, w BIGINT NOT NULL, n BIGINT NOT NULL, INDEX (w)) ENGINE=InnoDB"] { sqlx::raw_sql(sql).execute(&admin).await.unwrap(); }
    for stop_by in ["kill query", "kill query, waiting for a lock", "max_statement_time", "max_statement_time, waiting for a lock", "kill connection", "client closes its socket, another row reader", "lock wait timeout"] {
        if stop_by.starts_with("max") && !maria { continue; }
        for what in ["UPDATE zs SET n = n + 1 WHERE w = ?", "DELETE FROM zs WHERE w = ?"] {
            let stop = Arc::new(AtomicBool::new(false)); let ids: Arc<Mutex<Vec<i64>>> = Arc::default();
            let killer = { let (stop, ids, admin) = (stop.clone(), ids.clone(), admin.clone()); tokio::spawn(async move {
                if !stop_by.starts_with("kill") { return; } let mut x = 7_u64;
                while !stop.load(SeqCst) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let id = { let i = ids.lock().unwrap(); if i.is_empty() { None } else { Some(i[x as usize % i.len()]) } };
                    if stop_by.contains("lock") || stop_by.contains("connection") { tokio::time::sleep(Duration::from_millis(2)).await; }
                    if let Some(id) = id { let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL {} {id}", if stop_by.contains("connection") { "CONNECTION" } else { "QUERY" }))).execute(&admin).await; } else { tokio::task::yield_now().await; } }
            })};
            let seen: Arc<Mutex<BTreeMap<String, u64>>> = Arc::default(); let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
            for w in (0..8_i64).map(|w| w * 1000) { let (url, admin, ids, seen) = (url.clone(), admin.clone(), ids.clone(), seen.clone()); tasks.spawn(async move {
                let locked = stop_by.contains("lock"); let mut conn: Option<MySqlConnection> = None; let mut id = 0_i64;
                while start.elapsed() < Duration::from_secs(8) {
                    if conn.is_none() { let mut c = MySqlConnection::connect(&url).await.unwrap(); ids.lock().unwrap().retain(|i| *i != id);
                        id = sqlx::query("SELECT CAST(CONNECTION_ID() AS SIGNED) AS id").fetch_one(&mut c).await.unwrap().get("id");
                        if stop_by.starts_with("max") { sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SET SESSION max_statement_time={}", if locked { "0.02" } else { "0.0003" }))).execute(&mut c).await.unwrap(); }
                        if stop_by == "lock wait timeout" { sqlx::raw_sql("SET SESSION innodb_lock_wait_timeout=1").execute(&mut c).await.unwrap(); }
                        ids.lock().unwrap().push(id); conn = Some(c); }
                    while sqlx::query("DELETE FROM zs WHERE w = ?").bind(w).execute(&admin).await.is_err() {}
                    while sqlx::query("INSERT INTO zs (w, n) VALUES (?,0),(?,0),(?,0),(?,0),(?,0),(?,0),(?,0),(?,0),(?,0),(?,0)").bind(w).bind(w).bind(w).bind(w).bind(w).bind(w).bind(w).bind(w).bind(w).bind(w).execute(&admin).await.is_err() {}
                    // The fifth row is locked by somebody else for a moment.
                    let holder = if locked { let tx = loop { let mut tx = admin.begin().await.unwrap(); if sqlx::query("SELECT id FROM zs WHERE w = ? ORDER BY id LIMIT 4, 1 FOR UPDATE").bind(w).fetch_all(&mut *tx).await.is_ok() { break tx; } }; let hold = if stop_by == "lock wait timeout" { 1500 } else { 40 }; Some(tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(hold)).await; let _ = tx.rollback().await; })) } else { None };
                    let c = conn.as_mut().unwrap();
                    let answer = if stop_by.starts_with("client") { let _ = tokio::time::timeout(Duration::from_micros(200), sqlx::query(what).bind(w).execute(&mut *c)).await; conn = None; tokio::time::sleep(Duration::from_millis(30)).await; "no answer".to_string() }
                        else { match sqlx::query(what).bind(w).execute(&mut *c).await { Ok(done) => format!("Ok({})", done.rows_affected()), Err(error) => { let n = error.as_database_error().map(|e| e.to_string().chars().take(4).collect::<String>()); if n.is_none() || stop_by == "kill connection" { conn = None; } format!("Err({})", n.unwrap_or("connection".into())) } } };
                    if let Some(holder) = holder { holder.await.unwrap(); }
                    let left: (i64, i64) = { let r = sqlx::query("SELECT COUNT(*) AS c, CAST(COALESCE(SUM(n), 0) AS SIGNED) AS s FROM zs WHERE w = ?").bind(w).fetch_one(&admin).await.unwrap(); (r.get("c"), r.get("s")) };
                    let changed = if what.starts_with("UPDATE") { left.1 } else { 10 - left.0 };
                    *seen.lock().unwrap().entry(format!("{answer} changed {changed}")).or_default() += 1;
                }
            }); }
            while let Some(done) = tasks.join_next().await { done.unwrap(); }
            stop.store(true, SeqCst); killer.await.unwrap();
            println!("  {stop_by:44} {} | {:?}", &what[..6], seen.lock().unwrap());
        }
    }
}
