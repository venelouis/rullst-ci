//! Review probe: how far concurrent saves of several "processes" pass the limit.
use rullst_connect::challenge::*;
use sqlx::{Pool, pool::PoolOptions};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
const NOW: u64 = 1_800_000_000;
fn challenge(life: u64) -> LoginChallenge {
    LoginChallenge::new("google", "s1234567890123456789012345678901", None, "v123456789012345678901234567890123456789012", None, NOW, NOW + life).unwrap()
}
async fn one<DB: ChallengeDatabase>(name: &str, url: &str, limit: u32, replaces: bool, takes: bool, expired: bool) {
    let mut stores = Vec::new();
    let mut pools: Vec<Pool<DB>> = Vec::new();
    for _ in 0..2 {
        let pool = PoolOptions::<DB>::new().max_connections(10).acquire_timeout(Duration::from_secs(60)).connect(url).await.unwrap();
        let store = SqlChallengeStore::open(pool.clone(), limit).await.unwrap();
        stores.push(if replaces { store.replace_oldest_when_full() } else { store });
        pools.push(pool);
    }
    stores[0].purge_expired(u64::MAX / 4, 1_000_000).await.unwrap();
    let watch = PoolOptions::<DB>::new().max_connections(1).connect(url).await.unwrap();
    let watcher = SqlChallengeStore::open(watch, limit).await.unwrap();
    for _ in 0..limit - 1 { stores[0].save(&challenge(if expired { 1 } else { 100 })).await.unwrap(); }
    let stop = Arc::new(AtomicBool::new(false));
    let (saved, refused, failed) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let mut tasks = tokio::task::JoinSet::new();
    for worker in 0..40u64 {
        let (store, stop, saved, refused, failed) = (stores[worker as usize % 2].clone(), stop.clone(), saved.clone(), refused.clone(), failed.clone());
        tasks.spawn(async move {
            let mut n = worker;
            while !stop.load(SeqCst) {
                n += 1;
                match store.save(&challenge(100 + n % 300)).await {
                    Ok(id) => { saved.fetch_add(1, SeqCst); if takes && n % 3 != 0 { let _ = store.take(&id, NOW).await; } }
                    Err(ChallengeError::CapacityExceeded) => { refused.fetch_add(1, SeqCst); tokio::time::sleep(Duration::from_millis(1)).await; }
                    Err(_) => drop(failed.fetch_add(1, SeqCst)),
                }
            }
        });
    }
    let start = Instant::now();
    let mut most = 0;
    while start.elapsed() < Duration::from_secs(4) { most = most.max(watcher.count().await.unwrap()); }
    stop.store(true, SeqCst);
    while tasks.join_next().await.is_some() {}
    let left = watcher.count().await.unwrap();
    let next = match stores[0].save(&challenge(590)).await { Ok(_) => "saved".to_string(), Err(e) => format!("{e:?}") };
    let after = watcher.count().await.unwrap();
    let bound = u64::from(limit) + 19;
    println!("{name} limit {limit} replaces {replaces} takes {takes} expired {expired}: saved {} refused {} failed {}; most {most}, left {left} (documented {bound}{}); next save {next}: {after}{}",
        saved.load(SeqCst), refused.load(SeqCst), failed.load(SeqCst), if limit < 400 { ", more while running" } else { "" },
        if left > bound || (limit >= 400 && most > bound) || (replaces && after > u64::from(limit)) { "   <<<< PASSED" } else { "" });
    for pool in pools { pool.close().await; }
}
#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let servers: Vec<(String, String)> = std::env::args().skip(1).map(|a| { let (n, u) = a.split_once('=').unwrap(); (n.to_string(), u.to_string()) }).collect();
    for (name, url) in &servers {
        for limit in [400, 60] { for (replaces, takes, expired) in [(true, false, false), (true, true, false), (true, false, true), (false, false, false), (false, true, false)] {
            if url.starts_with("postgres") { one::<sqlx::Postgres>(name, url, limit, replaces, takes, expired).await } else { one::<sqlx::MySql>(name, url, limit, replaces, takes, expired).await }
        } }
    }
}
