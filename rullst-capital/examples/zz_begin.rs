//! Review probe, SQLx alone: does beginning a transaction always answer when
//! `KILL QUERY` arrives? One packet with two statements against two packets.
use rullst_orm::sqlx::{self, Connection, Row, mysql::MySqlConnection};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};
const SET: &str = "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";
const START: &str = "START TRANSACTION READ WRITE";

#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap();
    for way in ["one packet", "two packets"] {
        let stop = Arc::new(AtomicBool::new(false));
        let killers: Vec<_> = (0..3_u64).map(|k| { let (url, stop) = (url.clone(), stop.clone()); tokio::spawn(async move {
            let mut admin = MySqlConnection::connect(&url).await.unwrap(); let mut x = 7 + k; let mut kills = 0_u64;
            while !stop.load(SeqCst) {
                let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND DB = DATABASE()").fetch_all(&mut admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect();
                if ids.is_empty() { continue; }
                for _ in 0..20 { x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                    if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&mut admin).await.is_ok() { kills += 1; } }
            }
            kills
        })}).collect();
        let c = Arc::new((AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)));
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..8 {
            let (url, c) = (url.clone(), c.clone());
            tasks.spawn(async move {
                let mut conn = MySqlConnection::connect(&url).await.unwrap();
                while start.elapsed() < Duration::from_secs(20) {
                    let begin = async {
                        if way == "one packet" { sqlx::raw_sql(sqlx::AssertSqlSafe(format!("{SET}; {START}"))).execute(&mut conn).await?; }
                        else { sqlx::raw_sql(SET).execute(&mut conn).await?; sqlx::raw_sql(START).execute(&mut conn).await?; }
                        sqlx::raw_sql("ROLLBACK").execute(&mut conn).await.map(drop)
                    };
                    match tokio::time::timeout(Duration::from_secs(5), begin).await {
                        Ok(Ok(())) => c.0.fetch_add(1, SeqCst),
                        Ok(Err(_)) => c.1.fetch_add(1, SeqCst),
                        Err(_) => { conn = MySqlConnection::connect(&url).await.unwrap(); c.2.fetch_add(1, SeqCst) }
                    };
                }
            });
        }
        while let Some(done) = tasks.join_next().await { done.unwrap(); }
        stop.store(true, SeqCst); let mut kills = 0; for k in killers { kills += k.await.unwrap_or(0); }
        println!("  {way}: kills {kills}, answered {}, refused {}, NO ANSWER within 5 s {}", c.0.load(SeqCst), c.1.load(SeqCst), c.2.load(SeqCst));
    }
}
