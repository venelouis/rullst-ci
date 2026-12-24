#![cfg(all(feature = "postgres", feature = "mysql"))]
use rullst_connect::challenge::*;
use std::time::{Duration, Instant};
const STATE: &str = "s1234567890123456789012345678901";
const VERIFIER: &str = "v123456789012345678901234567890123456789012";
const NOW: u64 = 1_800_000_000;
fn challenge(e: u64) -> LoginChallenge {
    LoginChallenge::new("google", STATE, None, VERIFIER, None, NOW, NOW + e).unwrap()
}
async fn run<DB: ChallengeDatabase>(
    name: &str,
    store: SqlChallengeStore<DB>,
    limit: u64,
    tasks: usize,
    each: usize,
) {
    let begin = Instant::now();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watch = {
        let (s, d) = (store.clone(), done.clone());
        tokio::spawn(async move {
            let mut max = 0;
            while !d.load(std::sync::atomic::Ordering::SeqCst) {
                max = max.max(s.count().await.unwrap_or(0));
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            max
        })
    };
    let handles: Vec<_> = (0..tasks)
        .map(|t| {
            let s = store.clone();
            tokio::spawn(async move {
                let mut times = vec![];
                let mut failed = 0;
                for i in 0..each {
                    let b = Instant::now();
                    if s.save(&challenge(100 + ((t * each + i) % 400) as u64))
                        .await
                        .is_err()
                    {
                        failed += 1
                    }
                    times.push(b.elapsed());
                }
                (times, failed)
            })
        })
        .collect();
    let mut times = vec![];
    let mut failed = 0;
    for h in handles {
        let (t, f) = h.await.unwrap();
        times.extend(t);
        failed += f;
    }
    let total = begin.elapsed();
    done.store(true, std::sync::atomic::Ordering::SeqCst);
    let max = watch.await.unwrap();
    times.sort();
    println!(
        "BENCH {name:<34} tasks={tasks:<3} saves/s={:>7.0} p50={:>8.2?} p99={:>8.2?} failed={failed} max_seen={max} left={} limit={limit}",
        times.len() as f64 / total.as_secs_f64(),
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        store.count().await.unwrap()
    );
}
async fn all<DB: ChallengeDatabase>(name: &str, pool: sqlx::Pool<DB>, clear: impl AsyncFn()) {
    for round in 0..2 {
        for tasks in [1, 4, 16, 64] {
            let each = 1600 / tasks;
            let store = SqlChallengeStore::open(pool.clone(), 1_000_000)
                .await
                .unwrap();
            clear().await;
            run(
                &format!("{name} r{round} far refuse"),
                store.clone(),
                1_000_000,
                tasks,
                each,
            )
            .await;
            clear().await;
            run(
                &format!("{name} r{round} far replace"),
                store.replace_oldest_when_full(),
                1_000_000,
                tasks,
                each,
            )
            .await;
            clear().await;
            let full = SqlChallengeStore::open(pool.clone(), 20)
                .await
                .unwrap()
                .replace_oldest_when_full();
            run(
                &format!("{name} r{round} full replace"),
                full,
                20,
                tasks,
                each,
            )
            .await;
        }
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn bench() {
    if let Ok(url) = std::env::var("PG") {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(20)
            .acquire_timeout(Duration::from_secs(60))
            .connect(&url)
            .await
            .unwrap();
        all("postgres", pool.clone(), async || {
            sqlx::query("TRUNCATE rullst_connect_login_challenges")
                .execute(&pool)
                .await
                .unwrap();
        })
        .await;
    }
    for (name, var) in [
        ("mysql8.4", "MY84"),
        ("mariadb11.8", "MA118"),
        ("mariadb11.4", "MA114"),
        ("mysql8.4-stmt", "MYS"),
        ("mariadb11.8-stmt", "MAS"),
    ] {
        if let Ok(url) = std::env::var(var) {
            let pool = sqlx::mysql::MySqlPoolOptions::new()
                .max_connections(20)
                .acquire_timeout(Duration::from_secs(60))
                .connect(&url)
                .await
                .unwrap();
            all(name, pool.clone(), async || {
                sqlx::query("TRUNCATE TABLE rullst_connect_login_challenges")
                    .execute(&pool)
                    .await
                    .unwrap();
            })
            .await;
        }
    }
}
