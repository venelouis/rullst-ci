//! Review probe, SQLx alone: SET TRANSACTION, then BEGIN, under KILL QUERY.
//! Which of the two is refused, and which level has the connection's next transaction?
use rullst_orm::sqlx::{self, Connection, Row, mysql::MySqlConnection};
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI64, Ordering::SeqCst}}, time::{Duration, Instant}};
async fn level(c: &mut MySqlConnection, id: i64) -> Result<String, sqlx::Error> {
    let mut tx = c.begin().await?; sqlx::query("UPDATE zg SET n = n + 1 WHERE id = ?").bind(id).execute(&mut *tx).await?;
    let l = sqlx::query("SELECT CONCAT(trx_isolation_level, '') AS l FROM information_schema.INNODB_TRX WHERE trx_mysql_thread_id = CONNECTION_ID()").fetch_one(&mut *tx).await?.get::<String, _>("l"); tx.rollback().await?; Ok(l)
}
#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap(); let mut a = MySqlConnection::connect(&url).await.unwrap();
    for s in ["DROP TABLE IF EXISTS zg", "CREATE TABLE zg (id BIGINT PRIMARY KEY, n BIGINT NOT NULL) ENGINE=InnoDB", "INSERT INTO zg VALUES (0,0),(1,0),(2,0),(3,0)"] { sqlx::raw_sql(s).execute(&mut a).await.unwrap(); }
    let count = Arc::new(Mutex::new(BTreeMap::<String, u64>::new())); let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
    for w in 0..4_i64 { let (url, count) = (url.clone(), count.clone()); tasks.spawn(async move {
        let mut c = MySqlConnection::connect(&url).await.unwrap(); let me: i64 = sqlx::query("SELECT CAST(CONNECTION_ID() AS SIGNED) AS i").fetch_one(&mut c).await.unwrap().get("i");
        let (stop, armed, hits) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicI64::new(0)));
        let killers: Vec<_> = (0..2).map(|_| { let (url, stop, armed, hits) = (url.clone(), stop.clone(), armed.clone(), hits.clone()); tokio::spawn(async move { let mut k = MySqlConnection::connect(&url).await.unwrap(); while !stop.load(SeqCst) { if armed.load(SeqCst) { let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {me}"))).execute(&mut k).await; hits.fetch_add(1, SeqCst); } else { tokio::task::yield_now().await; } } }) }).collect();
        while start.elapsed() < Duration::from_secs(40) {
            let first = sqlx::raw_sql("SET TRANSACTION ISOLATION LEVEL READ COMMITTED"); // unarmed: always answered
            if first.execute(&mut c).await.is_err() { continue; }
            armed.store(true, SeqCst);
            let refused = match c.begin().await {
                Ok(tx) => { armed.store(false, SeqCst); let _ = tx.rollback().await; false }
                Err(_) => { armed.store(false, SeqCst); true }
            };
            tokio::time::sleep(Duration::from_millis(2)).await; // the last KILL has landed
            let next = loop { match level(&mut c, w).await { Ok(l) => break l, Err(_) => {} } };
            *count.lock().unwrap().entry(format!("BEGIN {}: next transaction {next}", if refused { "refused" } else { "ok" })).or_default() += 1;
        }
        stop.store(true, SeqCst); for k in killers { k.await.unwrap(); }
    }); }
    while let Some(d) = tasks.join_next().await { d.unwrap(); } println!("  {:?}", count.lock().unwrap());
}
