//! Review probe: connections are killed at random while quotas are reserved and
//! released; prints the whole history of every key whose claim and callers disagree.
use rullst_capital::*;
use rullst_orm::sqlx::{self, Row, any::AnyPoolOptions};
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::SeqCst},
};
use std::time::{Duration, Instant};

type Log = Arc<Mutex<BTreeMap<String, Vec<String>>>>;

#[tokio::main]
async fn main() {
    sqlx::any::install_default_drivers();
    let url = std::env::var("URL").unwrap();
    let rounds: u32 = std::env::var("ROUNDS").map_or(40, |v| v.parse().unwrap());
    let how = std::env::var("KILL").unwrap_or("mix".into());
    let (mut bad_rounds, mut total) = (0, 0);
    for round in 0..rounds {
        let pool = AnyPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(20))
            .connect(&url)
            .await
            .unwrap();
        let store = SqlQuotaStore::from_pool(pool.clone(), SqlQuotaBackend::Mysql);
        store.prepare_schema().await.unwrap();
        for table in ["claims", "counters"] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DELETE FROM rullst_capital_quota_{table}"
            )))
            .execute(&pool)
            .await
            .unwrap();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let killer = {
            let (url, stop, how) = (url.clone(), stop.clone(), how.clone());
            tokio::spawn(async move {
                let admin = AnyPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .unwrap();
                let mut x = 88_172_645_463_325_252_u64 + u64::from(round);
                while !stop.load(SeqCst) {
                    tokio::time::sleep(Duration::from_millis(4)).await;
                    let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND DB = DATABASE() AND COMMAND <> 'Sleep'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect();
                    if ids.is_empty() {
                        continue;
                    }
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    let query = match how.as_str() {
                        "query" => true,
                        "conn" => false,
                        _ => x % 3 == 0,
                    };
                    let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                        "KILL {}{}",
                        if query { "QUERY " } else { "" },
                        ids[(x >> 8) as usize % ids.len()]
                    )))
                    .execute(&admin)
                    .await;
                }
            })
        };
        let (log, held): (Log, Arc<Mutex<Vec<QuotaGrant>>>) = Default::default();
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for worker in 0..32_u64 {
            let (store, log, held) = (store.clone(), log.clone(), held.clone());
            tasks.spawn(async move {
                let mut x =
                    0x9E37_79B9_7F4A_7C15 ^ ((worker + 1) * 7919 + u64::from(round) * 104_729);
                let mut next = move |n: u64| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x >> 5) % n
                };
                let mut sequence = 0;
                let note = |key: &str, from: Instant, text: String| {
                    log.lock()
                        .unwrap()
                        .entry(key.into())
                        .or_default()
                        .push(format!("{:?}..{:?} {text}", from - start, start.elapsed()))
                };
                while start.elapsed() < Duration::from_secs(5) {
                    if next(2) == 0 {
                        sequence += 1;
                        let key = format!("k-{worker}-{sequence}");
                        let request = QuotaRequest::try_new(
                            BillingSubject::try_new("workspace", format!("s{}", next(3))).unwrap(),
                            "seats",
                            &key,
                            1 + next(3),
                            60,
                        )
                        .unwrap();
                        let caller = |who: &'static str| {
                            let (store, request, note, key) = (&store, &request, &note, &key);
                            async move {
                                loop {
                                    let from = Instant::now();
                                    match store.reserve(request).await {
                                        Ok(grant) => {
                                            note(
                                                key,
                                                from,
                                                format!(
                                                    "{who} reserve {} units {}",
                                                    request.units(),
                                                    if grant.is_replay() {
                                                        "REPLAY"
                                                    } else {
                                                        "FRESH"
                                                    }
                                                ),
                                            );
                                            return Some(grant);
                                        }
                                        Err(QuotaError::LimitExceeded { used, .. }) => {
                                            if used + request.units() <= 60 {
                                                println!(
                                                    "WRONG refusal: used {used} + {}",
                                                    request.units()
                                                );
                                            }
                                            note(
                                                key,
                                                from,
                                                format!(
                                                    "{who} reserve {} units LIMIT used {used}",
                                                    request.units()
                                                ),
                                            );
                                            return None;
                                        }
                                        Err(error) => {
                                            note(key, from, format!("{who} reserve ERR {error:?}"))
                                        }
                                    }
                                }
                            }
                        };
                        let (a, b) = if next(2) == 0 {
                            tokio::join!(caller("A"), caller("B"))
                        } else {
                            (caller("A").await, None)
                        };
                        if let Some(grant) = a.or(b) {
                            held.lock().unwrap().push(grant);
                        }
                    } else {
                        let Some(grant) = ({
                            let mut held = held.lock().unwrap();
                            if held.is_empty() {
                                None
                            } else {
                                let at = next(held.len() as u64) as usize;
                                Some(held.swap_remove(at))
                            }
                        }) else {
                            tokio::task::yield_now().await;
                            continue;
                        };
                        let key = grant.request().event_key().to_string();
                        let caller = |who: &'static str| {
                            let (store, grant, note, key) = (&store, &grant, &note, &key);
                            async move {
                                loop {
                                    let from = Instant::now();
                                    match store.release(grant).await {
                                        Ok(done) => {
                                            note(key, from, format!("{who} release {done}"));
                                            return;
                                        }
                                        Err(error) => {
                                            note(key, from, format!("{who} release ERR {error:?}"))
                                        }
                                    }
                                }
                            }
                        };
                        if next(3) == 0 {
                            tokio::join!(caller("A"), caller("B"));
                        } else {
                            caller("A").await;
                        }
                    }
                }
            });
        }
        let watchdog = {
            let (url, log, stop) = (url.clone(), log.clone(), stop.clone());
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(20)).await;
                println!("round {round} STUCK after 20 s; the killing stops now");
                stop.store(true, SeqCst);
                let admin = AnyPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .unwrap();
                for wait in [0_u64, 10, 70] {
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    println!("  --- {:?}", start.elapsed());
                    for sql in [
                        "SELECT CONCAT_WS(' | ', ID, COMMAND, TIME, IFNULL(STATE, ''), LEFT(IFNULL(INFO, ''), 90)) AS line FROM information_schema.PROCESSLIST WHERE DB = DATABASE()",
                        "SELECT CONCAT_WS(' | ', trx_mysql_thread_id, trx_state, trx_started, trx_isolation_level, trx_rows_locked, trx_rows_modified, LEFT(IFNULL(trx_query, ''), 90)) AS line FROM information_schema.INNODB_TRX",
                        "SELECT CONCAT_WS(' ', subject_id, used_units) AS line FROM rullst_capital_quota_counters",
                    ] {
                        match sqlx::query(sql).fetch_all(&admin).await {
                            Ok(rows) => {
                                for r in rows {
                                    println!(
                                        "    {}",
                                        r.try_get::<String, _>("line")
                                            .or_else(|_| r
                                                .try_get::<Vec<u8>, _>("line")
                                                .map(|b| String::from_utf8_lossy(&b).into_owned()))
                                            .unwrap_or_default()
                                    );
                                }
                            }
                            Err(e) => println!("    {e}"),
                        }
                    }
                    let log = log.lock().unwrap();
                    let recent = start.elapsed().saturating_sub(Duration::from_secs(12));
                    let mut shown = 0;
                    for (key, lines) in log.iter() {
                        let last = lines.last().unwrap();
                        if last.contains("ERR") && shown < 8 {
                            shown += 1;
                            println!(
                                "    {key}: {} answers, first {} ... last {}",
                                lines.len(),
                                lines[0],
                                last
                            );
                        }
                    }
                    let _ = recent;
                }
                std::process::exit(3);
            })
        };
        while let Some(done) = tasks.join_next().await {
            done.unwrap();
        }
        watchdog.abort();
        stop.store(true, SeqCst);
        killer.await.unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let rows = sqlx::query("SELECT event_key, subject_id, CAST(units AS SIGNED) AS units FROM rullst_capital_quota_claims").fetch_all(&pool).await.unwrap();
        let claims: BTreeMap<String, (String, i64)> = rows
            .iter()
            .map(|r| (r.get("event_key"), (r.get("subject_id"), r.get("units"))))
            .collect();
        let held: BTreeMap<String, u64> = held
            .lock()
            .unwrap()
            .iter()
            .map(|g| (g.request().event_key().to_string(), g.request().units()))
            .collect();
        let log = log.lock().unwrap();
        total += log.len();
        let mut bad = false;
        for key in claims.keys().filter(|k| !held.contains_key(*k)) {
            bad = true;
            println!(
                "round {round}: claim {key} {:?} has no holder:",
                claims[key]
            );
            for l in &log[key] {
                println!("      {l}");
            }
        }
        for key in held.keys().filter(|k| !claims.contains_key(*k)) {
            bad = true;
            println!("round {round}: holder of {key} has no claim:");
            for l in &log[key] {
                println!("      {l}");
            }
        }
        for s in ["s0", "s1", "s2"] {
            let used = store
                .usage(&BillingSubject::try_new("workspace", s).unwrap(), "seats")
                .await
                .unwrap();
            let sum: i64 = claims.values().filter(|c| c.0 == s).map(|c| c.1).sum();
            if used as i64 != sum || used > 60 {
                bad = true;
                println!("round {round}: {s} counter {used}, claims {sum}");
            }
        }
        bad_rounds += u32::from(bad);
    }
    println!("  rounds {rounds}, keys {total}, rounds with a mismatch {bad_rounds}");
}
