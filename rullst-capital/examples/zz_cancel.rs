//! Review probe: what a caller that stops waiting leaves in a pool.
//! WAY: any-select, any-tx, native-select, native-tx (SQLx alone), begin (rullst_orm's), store, spawned.
use rullst_capital::*;
use rullst_orm::sqlx::{self, AnyPool, Row, any::AnyPoolOptions};
use std::sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};

const LOCK: &str = "SELECT used_units FROM rullst_capital_quota_counters WHERE subject_id = ? FOR UPDATE";

async fn one(way: &str, any: &AnyPool, native: &sqlx::MySqlPool, store: &SqlQuotaStore, n: i64) -> Result<Option<i64>, String> {
    let e = |e: sqlx::Error| e.to_string();
    let subject = format!("s{}", n % 3);
    Ok(match way {
        "any-select" => Some(sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(any).await.map_err(e)?.get("n")),
        "native-select" => Some(sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(native).await.map_err(e)?.get("n")),
        "any-tx" | "begin" => {
            let mut tx = if way == "begin" { rullst_orm::__begin_on(any).await.map_err(|e| e.to_string())? } else { any.begin().await.map_err(e)? };
            sqlx::query(LOCK).bind(subject).fetch_all(&mut *tx).await.map_err(e)?;
            let got = sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(&mut *tx).await.map_err(e)?.get("n");
            tx.commit().await.map_err(e)?;
            Some(got)
        }
        "native-tx" => {
            let mut tx = native.begin().await.map_err(e)?;
            sqlx::query(LOCK).bind(subject).fetch_all(&mut *tx).await.map_err(e)?;
            let got = sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(&mut *tx).await.map_err(e)?.get("n");
            tx.commit().await.map_err(e)?;
            Some(got)
        }
        _ => {
            let request = QuotaRequest::try_new(BillingSubject::try_new("workspace", subject).unwrap(), "seats", format!("c-{n}"), 1, 60).unwrap();
            let work = { let store = store.clone(); async move {
                match store.reserve(&request).await { Ok(grant) => { let _ = store.release(&grant).await; Ok(None) }, Err(QuotaError::LimitExceeded { .. }) => Ok(None), Err(error) => Err(error.to_string()) }
            }};
            if way == "spawned" { tokio::spawn(work).await.unwrap()? } else { work.await? }
        }
    })
}

#[tokio::main]
async fn main() {
    sqlx::any::install_default_drivers();
    let url = std::env::var("URL").unwrap();
    let max: u64 = std::env::var("MAX_US").map_or(12_000, |v| v.parse().unwrap());
    let schema = SqlQuotaStore::from_pool(AnyPoolOptions::new().max_connections(1).connect(&url).await.unwrap(), SqlQuotaBackend::Mysql);
    schema.prepare_schema().await.unwrap();
    for way in std::env::var("WAYS").unwrap().split(',') {
        const SIZE: u32 = 5;
        let orm = std::env::var("ORM").is_ok();
        let any = if orm {
            // One way per process: the global pool is set once.
            rullst_orm::Orm::init_with_options(&url, SIZE, 4).await.unwrap();
            rullst_orm::Orm::pool().unwrap().clone()
        } else if std::env::var("OPEN").is_ok() {
            SqlQuotaStore::connect(url.as_str()).await.unwrap().pool().clone()
        } else {
            AnyPoolOptions::new().max_connections(SIZE).acquire_timeout(Duration::from_secs(4)).connect(&url).await.unwrap()
        };
        let native = sqlx::mysql::MySqlPoolOptions::new().max_connections(SIZE).acquire_timeout(Duration::from_secs(4)).connect(&url).await.unwrap();
        let store = SqlQuotaStore::from_pool(any.clone(), SqlQuotaBackend::Mysql);
        for s in 0..3 { let _ = store.reserve(&QuotaRequest::try_new(BillingSubject::try_new("workspace", format!("s{s}")).unwrap(), "seats", "base", 1, 60).unwrap()).await; }
        let (done, stopped, failed, wrong) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
        let c = Arc::new((done, stopped, failed, wrong));
        let errors = Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::<String, u64>::new()));
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for worker in 0..32_u64 {
            let (any, native, store, c, errors, way) = (any.clone(), native.clone(), store.clone(), c.clone(), errors.clone(), way.to_string());
            tasks.spawn(async move {
                let mut x = 0x9E37_79B9_7F4A_7C15 ^ ((worker + 1) * 7919);
                let mut n = worker as i64 * 1_000_000;
                while start.elapsed() < Duration::from_secs(8) {
                    x ^= x << 13; x ^= x >> 7; x ^= x << 17; n += 1;
                    match tokio::time::timeout(Duration::from_micros(x % max), one(&way, &any, &native, &store, n)).await {
                        Err(_) => c.1.fetch_add(1, SeqCst),
                        Ok(Ok(got)) => { if got.is_some_and(|got| got != n) { c.3.fetch_add(1, SeqCst); } c.0.fetch_add(1, SeqCst) }
                        Ok(Err(error)) => { *errors.lock().unwrap().entry(error.chars().take(110).collect()).or_default() += 1; c.2.fetch_add(1, SeqCst) }
                    };
                }
            });
        }
        while tasks.join_next().await.is_some() {}
        tokio::time::sleep(Duration::from_secs(8)).await; // nobody uses the pool now
        // Every connection must be available again, and answer its own question.
        let (mut usable, mut wrong_after, mut held_any, mut held_native) = (0, 0, Vec::new(), Vec::new());
        for n in 0..SIZE as i64 {
            let got = if way.starts_with("native") {
                match native.acquire().await { Ok(mut conn) => { let r = sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(&mut *conn).await.map(|r| r.get::<i64, _>("n")); held_native.push(conn); r } Err(e) => Err(e) }
            } else {
                match any.acquire().await { Ok(mut conn) => { let r = sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(&mut *conn).await.map(|r| r.get::<i64, _>("n")); held_any.push(conn); r } Err(e) => Err(e) }
            };
            match got { Ok(got) => { usable += 1; if got != n { wrong_after += 1 } } Err(error) => println!("     acquire {n}: {error}") }
        }
        println!("     pool: size {} idle {}; a new connection: {:?}", any.size(), any.num_idle(), <sqlx::MySqlConnection as sqlx::Connection>::connect(&url).await.map(|_| "ok").map_err(|e| e.to_string()));
        println!("  {} {way:14} done {:6} stopped {:6} failed {:4} wrong answers {} | after 8 s idle: {usable} of {SIZE} connections usable, wrong {wrong_after} | {:?}", if orm { "ORM  " } else if std::env::var("OPEN").is_ok() { "connect" } else { "plain" },
            c.0.load(SeqCst), c.1.load(SeqCst), c.2.load(SeqCst), c.3.load(SeqCst), errors.lock().unwrap());
    }
}
