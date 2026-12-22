//! Reviewer probe, not for the pull request.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use rullst_orm::{Orm, Outbox};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
fn env(n: &str, d: i64) -> i64 {
    std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d)
}
fn s(n: &str) -> String {
    std::env::var(n).unwrap_or_default()
}
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}
async fn sql(q: String) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(sqlx::AssertSqlSafe(q)).execute(Orm::pool().unwrap()).await.map(|_| ())
}
async fn count(q: String) -> i64 {
    sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(q)).fetch_one(Orm::pool().unwrap()).await.unwrap()
}
const COLS: &str = "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES ";
async fn seed(stream: &str, tag: &str, n: i64, status: &str, attempts: i64, expires: i64, avail: i64) {
    let mut i = 0;
    while i < n {
        let rows = (i..n.min(i + 1000))
            .map(|r| format!("('{stream}','{tag}{r}','k','{{}}','{status}',{attempts},'','',{expires},'',{avail},1,'t')"))
            .collect::<Vec<_>>()
            .join(",");
        sql(format!("{COLS}{rows}")).await.unwrap();
        i += 1000;
    }
}
async fn dead() -> i64 {
    if s("MARIA").is_empty() {
        count("SELECT CAST(COUNT AS SIGNED) FROM information_schema.INNODB_METRICS WHERE NAME = 'lock_deadlocks'".into()).await
    } else {
        count("SELECT CAST(VARIABLE_VALUE AS SIGNED) FROM information_schema.GLOBAL_STATUS WHERE VARIABLE_NAME = 'INNODB_DEADLOCKS'".into()).await
    }
}
fn rnd(m: u64) -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() % m
}
async fn tclaim(stream: &str, max: i32) -> (Option<rullst_orm::ClaimedOutboxEvent>, f64) {
    let t = Instant::now();
    let r = Outbox::claim_next(stream, "w", 60, max).await;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    match r {
        Ok(v) => (v, ms),
        Err(e) => {
            println!("  claim error after {ms:.1} ms: {e}");
            (None, ms)
        }
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rv() {
    if s("URL").is_empty() {
        return;
    }
    let (mode, label, stream) = (s("MODE"), s("LABEL"), s("STREAM"));
    let w = env("W", 16);
    Orm::init_with_options(&s("URL"), 20.max(w as u32 + 6), 60).await.unwrap();
    match mode.as_str() {
        "install" => {
            Outbox::install().await.unwrap();
            let v: String = sqlx::query_scalar("SELECT VERSION()").fetch_one(Orm::pool().unwrap()).await.unwrap();
            println!("INSTALL {label} server {v}");
        }
        "seed" => seed(&stream, "e", env("N", 1500), "pending", 0, 0, 1).await,
        // One process of W workers; prints ids so that a script merges processes.
        "work" => {
            let lease = env("LEASE", 60);
            let hold = env("HOLD_MS", 0) as u64;
            let slow = env("IDLE_STOP", 5);
            let hs: Vec<_> = (0..w)
                .map(|i| {
                    let (stream, label) = (stream.clone(), label.clone());
                    tokio::spawn(async move {
                        let (mut ids, mut ce, mut ae, mut lost, mut empty) = (vec![], 0, 0, 0, 0);
                        while empty < slow {
                            match Outbox::claim_next(stream.clone(), format!("{label}{i}"), lease, 100).await {
                                Ok(Some(e)) => {
                                    empty = 0;
                                    ids.push(e.id);
                                    if hold > 0 {
                                        tokio::time::sleep(Duration::from_millis(rnd(hold))).await;
                                    }
                                    loop {
                                        match Outbox::acknowledge(e.id, &e.claim_key).await {
                                            Ok(true) => break,
                                            Ok(false) => { lost += 1; break }
                                            Err(_) => ae += 1,
                                        }
                                    }
                                }
                                Ok(None) => {
                                    empty += 1;
                                    tokio::time::sleep(Duration::from_millis(20)).await
                                }
                                Err(_) => ce += 1,
                            }
                        }
                        (ids, ce, ae, lost)
                    })
                })
                .collect();
            let (mut ids, mut ce, mut ae, mut lost) = (vec![], 0, 0, 0);
            for h in hs {
                let r = h.await.unwrap();
                ids.extend(r.0);
                ce += r.1;
                ae += r.2;
                lost += r.3;
            }
            println!("WORK {label} claimed {} claim_err {ce} ack_err {ae} ack_lost {lost}", ids.len());
            if !s("IDS").is_empty() {
                std::fs::write(s("IDS"), ids.iter().map(|i| format!("{i}\n")).collect::<String>()).unwrap();
            }
        }
        "check" => {
            let q = |c: &str| format!("SELECT COUNT(*) FROM rullst_outbox WHERE stream='{stream}' AND {c}");
            println!(
                "CHECK {label} rows {} delivered {} delivered_once {} other {}",
                count(q("1=1")).await,
                count(q("status='delivered'")).await,
                count(q("status='delivered' AND attempts=1")).await,
                count(q("status<>'delivered'")).await
            );
        }
        "dead" => println!("DEADLOCKS {label} {}", dead().await),
        // Short leases, handlers slower than the lease, abandoned claims and failures.
        "expire" => {
            let n = env("N", 400);
            seed(&stream, "e", n, "pending", 0, 0, 1).await;
            // id -> (expires, attempts, released, acks)
            type Seen = HashMap<i64, (i64, i32, bool, u32)>;
            let seen: Arc<Mutex<Seen>> = Arc::default();
            let bad: Arc<Mutex<Vec<String>>> = Arc::default();
            let before = dead().await;
            let t = Instant::now();
            let hs: Vec<_> = (0..w).map(|i| {
                let (stream, seen, bad) = (stream.clone(), seen.clone(), bad.clone());
                tokio::spawn(async move {
                    let (mut errs, mut claims, mut late, mut fenced) = (0, 0, 0, 0);
                    while t.elapsed() < Duration::from_secs(60) {
                        match Outbox::claim_next(stream.clone(), format!("w{i}"), 1, 100).await {
                            Ok(Some(e)) => {
                                claims += 1;
                                let at = now();
                                {
                                    let mut m = seen.lock().unwrap();
                                    let prev = m.insert(e.id, (e.claim_expires_at_epoch, e.attempts, false, 0));
                                    if let Some((exp, att, released, acks)) = prev {
                                        if acks > 0 { bad.lock().unwrap().push(format!("{} claimed after ack", e.id)); }
                                        if !released && exp > at { bad.lock().unwrap().push(format!("{} claimed while leased", e.id)); }
                                        if e.attempts != att + 1 { bad.lock().unwrap().push(format!("{} attempts {att} -> {}", e.id, e.attempts)); }
                                    }
                                }
                                let r = rnd(10);
                                if r < 2 { continue; } // crashed worker
                                if r < 5 { tokio::time::sleep(Duration::from_millis(600 + rnd(2000))).await; late += 1; }
                                if r == 9 {
                                    // released is recorded first: another worker may claim at once
                                    { let mut m = seen.lock().unwrap(); if let Some(x) = m.get_mut(&e.id) { if x.1 == e.attempts { x.2 = true; } } }
                                    if Outbox::fail(e.id, &e.claim_key, "x", 100, 0).await.is_err() { errs += 1 }
                                    continue;
                                }
                                match Outbox::acknowledge(e.id, &e.claim_key).await {
                                    Ok(true) => {
                                        let mut m = seen.lock().unwrap();
                                        let x = m.get_mut(&e.id).unwrap();
                                        if x.1 != e.attempts || x.3 > 0 { bad.lock().unwrap().push(format!("{} stale ack accepted", e.id)); }
                                        x.3 += 1;
                                    }
                                    Ok(false) => fenced += 1,
                                    Err(_) => errs += 1,
                                }
                            }
                            Ok(None) => tokio::time::sleep(Duration::from_millis(20)).await,
                            Err(_) => errs += 1,
                        }
                        if i == 0 && claims % 20 == 0 && count(format!("SELECT COUNT(*) FROM rullst_outbox WHERE stream='{stream}' AND status<>'delivered'")).await == 0 { break; }
                    }
                    (errs, claims, late, fenced)
                })
            }).collect();
            let mut tot = (0, 0, 0, 0);
            for h in hs { let r = h.await.unwrap(); tot.0 += r.0; tot.1 += r.1; tot.2 += r.2; tot.3 += r.3; }
            let left = count(format!("SELECT COUNT(*) FROM rullst_outbox WHERE stream='{stream}' AND status<>'delivered'")).await;
            let acked = seen.lock().unwrap().values().filter(|x| x.3 == 1).count();
            println!("EXPIRE {label} events {n} claims {} late {} fenced {} errors {} deadlocks {} acked_once {acked} undelivered {left} violations {:?}", tot.1, tot.2, tot.3, tot.0, dead().await - before, bad.lock().unwrap());
        }
        // Rows locked by another transaction in front of one free row.
        "starve" => {
            for n in [600_i64, 2000, 5000] {
                let st = format!("{stream}{n}");
                seed(&st, "e", n + 1, "pending", 0, 0, 1).await;
                let mut h = Orm::pool().unwrap().begin().await.unwrap();
                let l: Vec<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT id FROM rullst_outbox FORCE INDEX (PRIMARY) WHERE stream='{st}' ORDER BY id LIMIT {n} FOR UPDATE"))).fetch_all(&mut *h).await.unwrap();
                let (e, ms) = tclaim(&st, 5).await;
                println!("STARVE {label} locked {} in front of a free row: claimed {:?} in {ms:.1} ms", l.len(), e.map(|e| e.event_key));
                h.rollback().await.unwrap();
                let (e, ms) = tclaim(&st, 5).await;
                println!("STARVE {label} after release: {:?} in {ms:.1} ms", e.map(|e| e.event_key));
            }
            for (n, what, status, exp, avail) in [
                (5000_i64, "scheduled-later", "pending", 0, now() + 9000),
                (5000, "leased", "processing", now() + 9000, 1),
                (50000, "scheduled-later", "pending", 0, now() + 9000),
            ] {
                let st = format!("{stream}{what}{n}");
                seed(&st, "b", n, status, 1, exp, avail).await;
                seed(&st, "free", 1, "pending", 0, 0, 1).await;
                sql("ANALYZE TABLE rullst_outbox".into()).await.ok();
                let (e, ms) = tclaim(&st, 5).await;
                println!("AHEAD {label} {n} {what} rows ahead: claimed {:?} in {ms:.1} ms", e.map(|e| e.event_key));
                let mut v = vec![];
                for _ in 0..15 { v.push(tclaim(&st, 5).await.1); }
                v.sort_by(f64::total_cmp);
                println!("AHEAD {label} {n} {what} rows, nothing free: p50 {:.2} ms", v[7]);
            }
        }
        // Many exhausted rows, then one free row.
        "sweep" => {
            let n = env("N", 50000);
            seed(&stream, "x", n, "pending", 9, 0, 1).await;
            seed(&stream, "free", 1, "pending", 0, 0, 1).await;
            let c = (0..env("C", 1)).map(|_| { let st = stream.clone(); tokio::spawn(async move {
                let (e, ms) = tclaim(&st, 5).await;
                (e.map(|e| (e.event_key.clone(), e.claim_expires_at_epoch - now())), ms)
            })}).collect::<Vec<_>>();
            for h in c { let (e, ms) = h.await.unwrap(); println!("SWEEP {label} {n} exhausted: claimed (key, lease seconds left) {e:?} in {ms:.0} ms"); }
            println!("SWEEP {label} dead letters {}", count(format!("SELECT COUNT(*) FROM rullst_outbox WHERE stream='{stream}' AND status='dead_letter'")).await);
        }
        "perf" => {
            for _ in 0..50 { tclaim("nothing", 5).await; }
            let mut v = vec![];
            for _ in 0..300 { v.push(tclaim("nothing", 5).await.1); }
            v.sort_by(f64::total_cmp);
            println!("PERF {label} empty stream p50 {:.2} p95 {:.2} ms", v[150], v[285]);
            let mut v = vec![];
            for _ in 0..300 { v.push(tclaim(&stream, 5).await.1); }
            v.sort_by(f64::total_cmp);
            println!("PERF {label} history, nothing pending p50 {:.2} p95 {:.2} ms", v[150], v[285]);
            seed(&stream, &format!("n{}", rnd(1 << 40)), 300, "pending", 0, 0, 1).await;
            let mut v = vec![];
            for _ in 0..300 { let (e, ms) = tclaim(&stream, 5).await; let e = e.unwrap(); v.push(ms); Outbox::acknowledge(e.id, &e.claim_key).await.unwrap(); }
            v.sort_by(f64::total_cmp);
            println!("PERF {label} history, 300 pending: claim p50 {:.2} p95 {:.2} ms", v[150], v[285]);
        }
        // A lease shorter than the sweep.
        "short" => {
            let n = env("N", 50000);
            seed(&stream, "x", n, "pending", 9, 0, 1).await;
            seed(&stream, "free", 1, "pending", 0, 0, 1).await;
            for round in 0..3 {
                let t = Instant::now();
                match Outbox::claim_next(stream.clone(), "w", 5, 5).await {
                    Ok(Some(e)) => { let ms = t.elapsed().as_millis(); println!("SHORT {label} {n} exhausted, lease 5 s, claim {round}: {} attempts {} in {ms} ms, lease left {} s, acknowledge {:?}", e.event_key, e.attempts, e.claim_expires_at_epoch - now(), Outbox::acknowledge(e.id, &e.claim_key).await); }
                    o => println!("SHORT {label} claim {round}: {:?} in {} ms", o.map(|_| ()).map_err(|e| e.to_string()), t.elapsed().as_millis()),
                }
            }
        }
        // Rows that the lock statement locks, with the text of claim_mysql.rs.
        "locks" => {
            for (rows, live) in [(20_i64, 0_i64), (3000, 0), (3000, 1)] {
                for window in [32_usize, 128, 512] {
                    let st = format!("{stream}{rows}l{live}w{window}");
                    sql("DELETE FROM rullst_outbox".into()).await.unwrap();
                    seed("other", &format!("o{st}"), rows, "pending", 0, 0, 1).await;
                    seed(&st, "d", rows, "delivered", 1, 0, 1).await;
                    // live = 1: the listed rows were taken since the survey
                    seed(&st, "p", rows, if live == 1 { "processing" } else { "pending" }, 0, now() + 900, 1).await;
                    seed("other", &format!("q{st}"), rows, "pending", 0, 0, 1).await;
                    sql("ANALYZE TABLE rullst_outbox".into()).await.ok();
                    let ids: Vec<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT id FROM rullst_outbox WHERE stream='{st}' AND event_key LIKE 'p%' ORDER BY id LIMIT {window}"))).fetch_all(Orm::pool().unwrap()).await.unwrap();
                    let q = format!("SELECT id FROM rullst_outbox FORCE INDEX (PRIMARY) WHERE id IN ({}) AND stream = ? AND attempts < ? AND ((status = 'pending' AND available_at_epoch <= ?) OR (status = 'processing' AND claim_expires_at_epoch <= ?)) ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED", vec!["?"; 2 * window].join(", "));
                    let bind = |q: String| { let mut x = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(q)); for i in 0..2 * window { x = x.bind(ids.get(i).or(ids.last()).copied()); } x.bind(st.clone()).bind(5_i32).bind(now()).bind(now()) };
                    let mut c = Orm::pool().unwrap().begin().await.unwrap();
                    let t = Instant::now();
                    let got = bind(q.clone()).fetch_optional(&mut *c).await.unwrap();
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let r: Result<Option<(i64, i64)>, _> = sqlx::query_as("SELECT CAST(trx_rows_locked AS SIGNED), CAST(trx_lock_structs AS SIGNED) FROM information_schema.INNODB_TRX WHERE trx_mysql_thread_id = CONNECTION_ID()").fetch_optional(&mut *c).await;
                    let (locked, structs) = match r { Ok(Some(x)) => x, o => { println!("LOCKS {label} no trx row: {o:?}"); (-1, -1) } };
                    c.rollback().await.unwrap();
                    let mut c = Orm::pool().unwrap().acquire().await.unwrap();
                    let mut plan = String::new();
                    let mut x = sqlx::query(sqlx::AssertSqlSafe(format!("EXPLAIN {q}")));
                    for i in 0..2 * window { x = x.bind(ids.get(i).or(ids.last()).copied()); }
                    use sqlx::Row;
                    for r in x.bind(st.clone()).bind(5_i32).bind(now()).bind(now()).fetch_all(&mut *c).await.unwrap() {
                        plan += &format!("[{:?} {:?} key={:?}] ", r.try_get::<Option<String>, _>("table").ok().flatten(), r.try_get::<Option<String>, _>("type").ok().flatten(), r.try_get::<Option<String>, _>("key").ok().flatten());
                    }
                    println!("LOCKS {label} table {} rows, listed {} live {live} window {window}: got {:?} rows_locked {locked} structs {structs} {ms:.1} ms plan {plan}", 4 * rows, ids.len(), got.map(|g| g - ids[0]));
                }
            }
        }
        other => panic!("mode {other}"),
    }
}
