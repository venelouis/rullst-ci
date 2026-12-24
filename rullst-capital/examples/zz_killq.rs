//! Review probe, SQLx alone (no Rullst code): what a statement answers when
//! `KILL QUERY` interrupts it. Every row asked for exists.
use rullst_orm::sqlx::{self, Row, mysql::MySqlPoolOptions};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap();
    for way in ["select", "select-text", "select-tx", "delete-tx", "update-tx", "insert-tx"] {
        let pool = MySqlPoolOptions::new().max_connections(8).acquire_timeout(Duration::from_secs(10)).connect(&url).await.unwrap();
        for sql in ["DROP TABLE IF EXISTS zz", "CREATE TABLE zz (id BIGINT PRIMARY KEY, token VARCHAR(64) NOT NULL, n BIGINT NOT NULL) ENGINE=InnoDB"] { sqlx::raw_sql(sql).execute(&pool).await.unwrap(); }
        for id in 0..32_i64 { sqlx::query("INSERT INTO zz VALUES (?, 'token', 0)").bind(id).execute(&pool).await.unwrap(); }
        let stop = Arc::new(AtomicBool::new(false));
        let killer = { let (url, stop) = (url.clone(), stop.clone()); tokio::spawn(async move {
            let admin = MySqlPoolOptions::new().max_connections(1).connect(&url).await.unwrap(); let mut x = 7_u64; let mut kills = 0;
            while !stop.load(SeqCst) {
                let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND DB = DATABASE()").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect();
                if ids.is_empty() { continue; }
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; }
            }
            kills
        })};
        let seen: Arc<Mutex<BTreeMap<String, u64>>> = Arc::default();
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for worker in 0..16_i64 {
            let (pool, seen) = (pool.clone(), seen.clone());
            tasks.spawn(async move {
                let mut n = 0;
                while start.elapsed() < Duration::from_secs(12) {
                    n += 1;
                    let answer: Result<String, sqlx::Error> = async {
                        let mine = |row: Option<sqlx::mysql::MySqlRow>| match row { None => "WRONG: no row".to_string(), Some(row) if row.get::<i64, _>("id") == worker => "right".into(), Some(_) => "WRONG: another row".into() };
                        if way == "select" { return Ok(mine(sqlx::query("SELECT id, token FROM zz WHERE id = ?").bind(worker).fetch_optional(&pool).await?)); }
                        if way == "select-text" { return Ok(mine(sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SELECT id, token FROM zz WHERE id = {worker}"))).fetch_optional(&pool).await?)); }
                        let mut tx = pool.begin().await?;
                        let result = match way {
                            "select-tx" => mine(sqlx::query("SELECT id, token FROM zz WHERE id = ?").bind(worker).fetch_optional(&mut *tx).await?),
                            _ => {
                                let done = match way {
                                    "delete-tx" => sqlx::query("DELETE FROM zz WHERE id = ? AND token = 'token'").bind(worker).execute(&mut *tx).await?,
                                    "update-tx" => sqlx::query("UPDATE zz SET n = n + 1 WHERE id = ?").bind(worker).execute(&mut *tx).await?,
                                    _ => sqlx::query("INSERT INTO zz VALUES (?, 'token', 0) ON DUPLICATE KEY UPDATE id = id").bind(1_000 + worker * 1_000_000 + n).execute(&mut *tx).await?,
                                }.rows_affected();
                                if done == 1 { "right".into() } else { format!("WRONG: {done} rows") }
                            }
                        };
                        tx.rollback().await?;
                        Ok(result)
                    }.await;
                    let text = match answer { Ok(text) => text, Err(error) => format!("error {}", error.to_string().chars().take(70).collect::<String>()) };
                    *seen.lock().unwrap().entry(text).or_default() += 1;
                }
            });
        }
        while tasks.join_next().await.is_some() {}
        stop.store(true, SeqCst);
        println!("  {way:12} kills {} | {:?}", killer.await.unwrap(), seen.lock().unwrap());
    }
}
