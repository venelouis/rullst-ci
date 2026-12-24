//! Probe: an `Orm::init*` pool of 5 under cancelled calls, through one route.
//! URL is the route under test, OTHER the server without Docker's published port.
use rullst_orm::sqlx::{self, Connection, Row};
use rullst_orm::Orm;
use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};

const SIZE: u32 = 5;
const LOCK: &str = "SELECT n FROM zz_counter WHERE id = ? FOR UPDATE";

async fn one(way: &str, n: i64) -> Result<(), String> {
    let e = |e: sqlx::Error| e.to_string();
    let pool = Orm::pool().map_err(|e| e.to_string())?;
    let got: i64 = if way == "select" {
        sqlx::query("SELECT CAST(? AS SIGNED) AS n, SLEEP(0.02) AS s").bind(n).fetch_one(pool).await.map_err(e)?.get("n")
    } else {
        let mut tx = Orm::begin_transaction().await.map_err(|e| e.to_string())?;
        sqlx::query(LOCK).bind(n).fetch_all(&mut *tx).await.map_err(e)?;
        let got = sqlx::query("SELECT CAST(? AS SIGNED) AS n, SLEEP(0.02) AS s").bind(n).fetch_one(&mut *tx).await.map_err(e)?.get("n");
        tx.commit().await.map_err(|e| e.to_string())?;
        got
    };
    if got == n { Ok(()) } else { Err(format!("WRONG {got} for {n}")) }
}

/// How many of five connections answer when all are taken at once.
async fn usable() -> (u32, Duration, String) {
    let start = Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    let gate = Arc::new(tokio::sync::Barrier::new(SIZE as usize));
    for n in 0..SIZE as i64 {
        let gate = gate.clone();
        tasks.spawn(async move {
            let taken = Orm::pool().unwrap().acquire().await;
            gate.wait().await;
            match taken {
                Ok(mut c) => sqlx::query("SELECT CAST(? AS SIGNED) AS n").bind(n).fetch_one(&mut *c).await.map(|_| ()).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            }
        });
    }
    let (mut ok, mut why) = (0, String::new());
    while let Some(r) = tasks.join_next().await { match r.unwrap() { Ok(()) => ok += 1, Err(e) => why = e } }
    (ok, start.elapsed(), why)
}

async fn client(url: &str) -> String {
    let start = Instant::now();
    let r = tokio::time::timeout(Duration::from_secs(10), async {
        let mut c = sqlx::MySqlConnection::connect(url).await?;
        c.ping().await
    }).await;
    match r { Err(_) => "no answer in 10 s".into(), Ok(Ok(())) => format!("ok in {:.0?}", start.elapsed()), Ok(Err(e)) => format!("FAILED {e}") }
}

fn state() { let _ = std::process::Command::new("bash").args(["diag.sh"]).status(); }

#[tokio::main]
async fn main() {
    let env = |k: &str| std::env::var(k).unwrap();
    let (url, other, way, mode) = (env("URL"), env("OTHER"), env("WAY"), env("MODE"));
    {
        let mut c = sqlx::MySqlConnection::connect(&other).await.unwrap();
        for sql in ["CREATE TABLE IF NOT EXISTS zz_counter (id BIGINT PRIMARY KEY, n BIGINT NOT NULL)", "INSERT IGNORE INTO zz_counter VALUES (0,0),(1,0),(2,0)"] { sqlx::raw_sql(sql).execute(&mut c).await.unwrap(); }
    }
    let ordinary = mode == "ordinary";
    Orm::init_with_options(&url, SIZE, if ordinary { 30 } else { 4 }).await.unwrap();
    let (done, stopped) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let errors = Arc::new(Mutex::new(std::collections::BTreeMap::<String, u64>::new()));
    let waits = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let start = Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    let seconds = if ordinary { 60 } else { 8 };
    let workers = if ordinary { 0 } else { 32_u64 };
    for worker in 0..workers {
        let (done, stopped, errors, way) = (done.clone(), stopped.clone(), errors.clone(), way.clone());
        tasks.spawn(async move {
            let mut x = 0x9E37_79B9_7F4A_7C15 ^ ((worker + 1) * 7919);
            let mut n = worker as i64 * 1_000_000;
            while start.elapsed() < Duration::from_secs(seconds) {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17; n += 1;
                match tokio::time::timeout(Duration::from_micros(x % 3000), one(&way, n)).await {
                    Err(_) => { stopped.fetch_add(1, SeqCst); }
                    Ok(Ok(())) => { done.fetch_add(1, SeqCst); }
                    Ok(Err(e)) => *errors.lock().unwrap().entry(e.chars().take(110).collect()).or_default() += 1,
                }
            }
        });
    }
    if ordinary {
        let mut x = 88_172_645_463_325_252_u64;
        let mut tick = tokio::time::interval(Duration::from_millis(20));
        for n in 0..3000_i64 {
            tick.tick().await;
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            let limit = (x % 10 == 0).then(|| Duration::from_micros((x >> 8) % 20_000));
            let (done, stopped, errors, waits, way) = (done.clone(), stopped.clone(), errors.clone(), waits.clone(), way.clone());
            tasks.spawn(async move {
                let from = Instant::now();
                let r = match limit { Some(limit) => tokio::time::timeout(limit, one(&way, n)).await.ok(), None => Some(one(&way, n).await) };
                match r {
                    None => { stopped.fetch_add(1, SeqCst); }
                    Some(r) => {
                        if limit.is_none() { waits.lock().unwrap().push(from.elapsed()); }
                        match r { Ok(()) => { done.fetch_add(1, SeqCst); } Err(e) => *errors.lock().unwrap().entry(e.chars().take(110).collect()).or_default() += 1 }
                    }
                }
            });
        }
    }
    while tasks.join_next().await.is_some() {}
    let ended = Instant::now();
    let (first, took, why) = usable().await;
    let mut line = String::new();
    if ordinary {
        let mut w = waits.lock().unwrap().clone(); w.sort_unstable();
        line = format!(" waits p50 {:.1?} p99 {:.1?} longest {:.1?}, over 1 s: {};", w[w.len() / 2], w[w.len() * 99 / 100], w[w.len() - 1], w.iter().filter(|w| w.as_secs() >= 1).count());
    }
    println!("  {way:7} done {} stopped {} errors {:?};{line} right after: {first} of 5 usable in {took:.2?} {why}", done.load(SeqCst), stopped.load(SeqCst), errors.lock().unwrap());
    if first == 5 { return; }
    println!("    NEW CLIENT this route: {} | container address: {}", client(&url).await, client(&other).await);
    state();
    let mut last = first;
    while ended.elapsed() < Duration::from_secs(125) {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let (now, took, _) = usable().await;
        if now != last { println!("    {:.0?} after the load: {now} of 5 usable (asked for {took:.1?}); new client this route: {}", ended.elapsed(), client(&url).await); last = now; }
        if now == 5 { println!("    RECOVERED after {:.0?}", ended.elapsed()); return; }
    }
    println!("    NOT RECOVERED in 2 minutes: {last} of 5; new client this route: {} | container address: {}", client(&url).await, client(&other).await);
    state();
}
