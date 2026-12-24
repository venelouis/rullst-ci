//! Review probe: concurrent quota and webhook load with cancelled calls,
//! killed connections and lock timeouts; checks every total.
use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use rullst_capital::providers::StripeProvider;
use rullst_capital::webhook::{WebhookMiddlewareState, verify_webhook_with_state};
use rullst_capital::*;
use rullst_orm::sqlx::{self, AnyPool, Row, any::AnyPoolOptions};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower::ServiceExt;

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}
#[derive(Default)]
struct Stats {
    latency: Mutex<Vec<u32>>,
    errors: Mutex<BTreeMap<String, u64>>,
    cancelled: AtomicU64,
}
impl Stats {
    async fn call<T, E: std::fmt::Debug>(
        &self,
        limit: Option<Duration>,
        what: &str,
        future: impl Future<Output = Result<T, E>>,
    ) -> Option<Result<T, E>> {
        let start = Instant::now();
        let result = match limit {
            None => Some(future.await),
            Some(limit) => tokio::time::timeout(limit, future).await.ok(),
        };
        self.latency
            .lock()
            .unwrap()
            .push(start.elapsed().as_micros() as u32);
        match &result {
            None => drop(self.cancelled.fetch_add(1, SeqCst)),
            Some(Err(error)) => {
                let name: String = format!("{what} {error:?}").chars().take(40).collect();
                let name = name.split(['{', '(']).next().unwrap().to_string();
                *self.errors.lock().unwrap().entry(name).or_default() += 1;
            }
            _ => {}
        }
        result
    }
    fn print(&self, seconds: f64) {
        let mut all = self.latency.lock().unwrap().clone();
        all.sort_unstable();
        let at = |q: f64| all[((all.len() - 1) as f64 * q) as usize] as f64 / 1000.0;
        println!(
            "    calls {} ({:.0}/s) ms p50 {:.1} p99 {:.1} p99.9 {:.1} max {:.1}; cancelled {}; errors {:?}",
            all.len(),
            all.len() as f64 / seconds,
            at(0.5),
            at(0.99),
            at(0.999),
            at(1.0),
            self.cancelled.load(SeqCst),
            self.errors.lock().unwrap()
        );
    }
}

fn arg(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or(default.into())
}

async fn pool(url: &str, size: u32) -> AnyPool {
    rullst_orm::__settle_on_release(AnyPoolOptions::new())
        .max_connections(size)
        .acquire_timeout(Duration::from_secs(20))
        .connect(url)
        .await
        .unwrap()
}

/// Kills random connections of the load until `stop`.
async fn killer(url: String, kind: String, stop: Arc<AtomicBool>) -> u64 {
    let admin = pool(&url, 1).await;
    let mut rng = Rng(77);
    let mut killed = 0;
    while !stop.load(SeqCst) {
        tokio::time::sleep(Duration::from_millis(4)).await;
        if kind == "postgres" {
            if sqlx::query("SELECT pg_terminate_backend(pid)::text FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid() AND state <> 'idle' ORDER BY random() LIMIT 1").execute(&admin).await.is_ok() { killed += 1 }
            continue;
        }
        let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND DB = DATABASE() AND COMMAND <> 'Sleep'")
            .fetch_all(&admin).await.unwrap_or_default().iter().map(|row| row.get::<i64, _>("id")).collect();
        if ids.is_empty() {
            continue;
        }
        let id = ids[rng.next(ids.len() as u64) as usize];
        let how = if rng.next(3) == 0 { "QUERY " } else { "" };
        if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL {how}{id}")))
            .execute(&admin)
            .await
            .is_ok()
        {
            killed += 1
        }
    }
    killed
}

async fn quota(url: &str, kind: &str, mode: &str, size: u32, workers: u64, seconds: u64) -> bool {
    let backend = match kind {
        "postgres" => SqlQuotaBackend::Postgres,
        "sqlite" => SqlQuotaBackend::Sqlite,
        _ => SqlQuotaBackend::Mysql,
    };
    let store = SqlQuotaStore::from_pool(pool(url, size).await, backend);
    store.prepare_schema().await.unwrap();
    for table in [
        "rullst_capital_quota_claims",
        "rullst_capital_quota_counters",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}")))
            .execute(store.pool())
            .await
            .unwrap();
    }
    const LIMIT: u64 = 60;
    let stats = Arc::new(Stats::default());
    let bad = Arc::new(Mutex::new(Vec::<String>::new()));
    let held: Arc<Mutex<Vec<QuotaGrant>>> = Arc::default();
    let stop = Arc::new(AtomicBool::new(false));
    let kills =
        (mode == "kill").then(|| tokio::spawn(killer(url.into(), kind.into(), stop.clone())));
    let blocker = (mode == "lockwait").then(|| {
        let (pool, stop) = (store.pool().clone(), stop.clone());
        tokio::spawn(async move {
            while !stop.load(SeqCst) {
                if let Ok(mut tx) = pool.begin().await {
                    let _ = sqlx::query("SELECT used_units FROM rullst_capital_quota_counters WHERE subject_id = 's0' FOR UPDATE").fetch_all(&mut *tx).await;
                    tokio::time::sleep(Duration::from_millis(1300)).await;
                    let _ = tx.rollback().await;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            0
        })
    });
    let start = Instant::now();
    let limit_of = |rng: &mut Rng, mode: &str| {
        (mode == "cancel").then(|| Duration::from_micros(rng.next(12_000)))
    };
    let mut tasks = tokio::task::JoinSet::new();
    let doubled_replay = Arc::new(AtomicU64::new(0));
    for worker in 0..workers {
        let (store, stats, bad, held, mode, replays) = (
            store.clone(),
            stats.clone(),
            bad.clone(),
            held.clone(),
            mode.to_string(),
            doubled_replay.clone(),
        );
        tasks.spawn(async move {
            let mut rng = Rng(0x9E3779B97F4A7C15 ^ (worker + 1) * 7919);
            let mut sequence = 0;
            while start.elapsed() < Duration::from_secs(seconds) {
                if rng.next(2) == 0 {
                    sequence += 1;
                    let subject =
                        BillingSubject::try_new("workspace", format!("s{}", rng.next(3))).unwrap();
                    let request = QuotaRequest::try_new(
                        subject,
                        "seats",
                        format!("k-{worker}-{sequence}"),
                        1 + rng.next(3),
                        LIMIT,
                    )
                    .unwrap();
                    // Two callers with the same key, each repeating until the answer is definite.
                    let twice = 1 + rng.next(2);
                    let mut calls = Vec::new();
                    for _ in 0..twice {
                        let limits: Vec<_> = (0..40).map(|_| limit_of(&mut rng, &mode)).collect();
                        let (store, stats, request) =
                            (store.clone(), stats.clone(), request.clone());
                        calls.push(async move {
                            let mut unsure = false;
                            let mut turn = 0;
                            loop {
                                let limit = if turn < 40 { limits[turn] } else { None };
                                turn += 1;
                                match stats.call(limit, "reserve", store.reserve(&request)).await {
                                    Some(Ok(grant)) => return (Some(grant), unsure),
                                    Some(Err(QuotaError::LimitExceeded {
                                        used,
                                        requested,
                                        ..
                                    })) => {
                                        assert!(
                                            used <= LIMIT && used + requested > LIMIT,
                                            "used {used} + {requested}"
                                        );
                                        return (None, unsure);
                                    }
                                    _ => unsure = true,
                                }
                            }
                        });
                    }
                    let mut results = Vec::new();
                    if calls.len() == 2 {
                        let second = calls.pop().unwrap();
                        let (a, b) = tokio::join!(calls.pop().unwrap(), second);
                        results.extend([a, b]);
                    } else {
                        results.push(calls.pop().unwrap().await);
                    }
                    let unsure = results.iter().any(|(_, unsure)| *unsure);
                    let grants: Vec<_> =
                        results.into_iter().filter_map(|(grant, _)| grant).collect();
                    let fresh = grants.iter().filter(|grant| !grant.is_replay()).count();
                    if fresh > 1 || (fresh == 0 && !grants.is_empty() && !unsure) {
                        bad.lock().unwrap().push(format!(
                            "key {:?}: {fresh} fresh of {}",
                            request.event_key(),
                            grants.len()
                        ));
                    }
                    if fresh == 0 && !grants.is_empty() {
                        replays.fetch_add(1, SeqCst);
                    }
                    if let Some(grant) = grants.into_iter().next() {
                        held.lock().unwrap().push(grant);
                    }
                } else {
                    let grant = {
                        let mut held = held.lock().unwrap();
                        if held.is_empty() {
                            continue;
                        }
                        let at = rng.next(held.len() as u64) as usize;
                        held.swap_remove(at)
                    };
                    let mut unsure = false;
                    let once = |limits: Vec<Option<Duration>>| {
                        let (store, stats, grant) = (store.clone(), stats.clone(), grant.clone());
                        async move {
                            let mut unsure = false;
                            let mut turn = 0;
                            loop {
                                let limit = if turn < 40 { limits[turn] } else { None };
                                turn += 1;
                                match stats.call(limit, "release", store.release(&grant)).await {
                                    Some(Ok(done)) => return (done, unsure),
                                    _ => unsure = true,
                                }
                            }
                        }
                    };
                    let l1: Vec<_> = (0..40).map(|_| limit_of(&mut rng, &mode)).collect();
                    let l2: Vec<_> = (0..40).map(|_| limit_of(&mut rng, &mode)).collect();
                    let mut done = 0;
                    if rng.next(3) == 0 {
                        let ((a, ua), (b, ub)) = tokio::join!(once(l1), once(l2));
                        done += u32::from(a) + u32::from(b);
                        unsure |= ua | ub;
                    } else {
                        let (a, ua) = once(l1).await;
                        done += u32::from(a);
                        unsure |= ua;
                    }
                    if done > 1 || (done == 0 && !unsure) {
                        bad.lock().unwrap().push(format!(
                            "release {:?} done {done}",
                            grant.request().event_key()
                        ));
                    }
                }
            }
        });
    }
    while let Some(result) = tasks.join_next().await {
        if let Err(error) = result {
            bad.lock().unwrap().push(format!("{error}"));
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    stop.store(true, SeqCst);
    let mut killed = 0;
    if let Some(kills) = kills {
        killed = kills.await.unwrap();
    }
    if let Some(blocker) = blocker {
        let _: u64 = blocker.await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    println!(
        "  quota {mode} pool {size} workers {workers}: killed {killed}, unsure commits seen as replay {}",
        doubled_replay.load(SeqCst)
    );
    stats.print(elapsed);
    // Totals: what the callers hold, the counters and the claims are equal.
    let mut expected: HashMap<String, (u64, u64)> = HashMap::new();
    for grant in held.lock().unwrap().iter() {
        let entry = expected
            .entry(grant.request().subject().id().to_string())
            .or_default();
        entry.0 += grant.request().units();
        entry.1 += 1;
    }
    for subject in ["s0", "s1", "s2"] {
        let (units, count) = expected.get(subject).copied().unwrap_or_default();
        let used = store
            .usage(
                &BillingSubject::try_new("workspace", subject).unwrap(),
                "seats",
            )
            .await
            .unwrap();
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT CAST(COALESCE(SUM(units), 0) AS {}) AS units, COUNT(*) AS claims FROM rullst_capital_quota_claims WHERE subject_id = '{subject}'", if kind == "mysql" { "SIGNED" } else { "BIGINT" }))).fetch_one(store.pool()).await.unwrap();
        let (claimed, claims): (i64, i64) = (row.get("units"), row.get("claims"));
        if (used, used, claims as u64) != (units, claimed as u64, count) || used > LIMIT {
            bad.lock().unwrap().push(format!(
                "{subject}: held {units} in {count}, counter {used}, claims {claimed} in {claims}"
            ));
        }
    }
    let open = match kind {
        "mysql" => sqlx::query("SELECT COUNT(*) AS n FROM information_schema.innodb_trx").fetch_one(store.pool()).await.unwrap().get::<i64, _>("n"),
        "postgres" => sqlx::query("SELECT COUNT(*) AS n FROM pg_stat_activity WHERE state LIKE 'idle in transaction%' AND datname = current_database()").fetch_one(store.pool()).await.unwrap().get::<i64, _>("n"),
        _ => 0,
    };
    if open != 0 {
        bad.lock()
            .unwrap()
            .push(format!("{open} transactions left open"));
    }
    let bad = bad.lock().unwrap();
    println!(
        "    totals {}: {:?}",
        if bad.is_empty() { "EXACT" } else { "WRONG" },
        bad.iter().take(8).collect::<Vec<_>>()
    );
    store.pool().close().await;
    bad.is_empty()
}

async fn deliver(app: &Router, event: &str, limit: Option<Duration>) -> Option<StatusCode> {
    let payload = serde_json::json!({"type": "customer.subscription.updated", "data": { "object": {
        "object": "subscription", "id": event, "customer": "cus_load", "customer_email": "a@example.com",
        "items": { "has_more": false, "data": [{ "price": { "id": "price_1" } }] },
        "status": "active", "current_period_end": 1_900_000_000_i64 } } });
    let request = Request::post("/webhook")
        .header("stripe-signature", "mock_signature")
        .body(Body::from(payload.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request);
    match limit {
        None => Some(response.await.unwrap().status()),
        Some(limit) => tokio::time::timeout(limit, response)
            .await
            .ok()
            .map(|r| r.unwrap().status()),
    }
}

async fn webhook(url: &str, kind: &str, mode: &str, size: u32, workers: u64, seconds: u64) {
    let backend = match kind {
        "postgres" => SqlWebhookBackend::Postgres,
        "sqlite" => SqlWebhookBackend::Sqlite,
        _ => SqlWebhookBackend::Mysql,
    };
    let store = SqlWebhookReplayStore::from_pool(
        pool(url, size).await,
        backend,
        1_000_000,
        Duration::from_secs(600),
    )
    .unwrap();
    store.prepare_schema().await.unwrap();
    // Handled events, and how often the handler refuses each one first.
    let handled: Arc<Mutex<HashMap<Bytes, (u32, u32)>>> = Arc::default();
    let app = {
        let handled = handled.clone();
        let state = WebhookMiddlewareState::local_mock_with_provider(
            Arc::new(StripeProvider::new("mock_api", "mock_signature")),
            Arc::new(store.clone()),
        )
        .with_retry_after_server_error();
        Router::new()
            .route(
                "/webhook",
                post(move |body: Bytes| {
                    let handled = handled.clone();
                    async move {
                        let mut handled = handled.lock().unwrap();
                        let failures =
                            u32::from(body.iter().map(|b| u32::from(*b)).sum::<u32>() % 2 == 0);
                        let entry = handled.entry(body).or_insert((0, failures));
                        if entry.1 > 0 {
                            entry.1 -= 1;
                            StatusCode::INTERNAL_SERVER_ERROR
                        } else {
                            entry.0 += 1;
                            StatusCode::NO_CONTENT
                        }
                    }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(
                state,
                verify_webhook_with_state,
            ))
    };
    let stop = Arc::new(AtomicBool::new(false));
    let kills =
        (mode == "kill").then(|| tokio::spawn(killer(url.into(), kind.into(), stop.clone())));
    let start = Instant::now();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_micros();
    let (events, unavailable, conflicts, claims_twice, lost) = (
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        Arc::new(Mutex::new(Vec::new())),
    );
    let counters = Arc::new((events, unavailable, conflicts, claims_twice));
    let stats = Arc::new(Stats::default());
    let mut tasks = tokio::task::JoinSet::new();
    for worker in 0..workers {
        let (app, store, counters, lost, stats, mode) = (
            app.clone(),
            store.clone(),
            counters.clone(),
            lost.clone(),
            stats.clone(),
            mode.to_string(),
        );
        tasks.spawn(async move {
            let mut rng = Rng(0xABCDEF ^ (worker + 1) * 104_729);
            let mut sequence = 0;
            while start.elapsed() < Duration::from_secs(seconds) {
                sequence += 1;
                if rng.next(3) == 0 {
                    // One event claimed by three callers at once.
                    let key = format!("{stamp}-{worker}-{sequence}");
                    let limits: Vec<_> = (0..3)
                        .map(|_| (mode == "cancel").then(|| Duration::from_micros(rng.next(9_000))))
                        .collect();
                    let claim = |limit| {
                        stats.call(
                            limit,
                            "claim",
                            store.check_and_record_event_key("stripe", &key),
                        )
                    };
                    let (a, b, c) =
                        tokio::join!(claim(limits[0]), claim(limits[1]), claim(limits[2]));
                    let accepted = [&a, &b, &c]
                        .iter()
                        .filter(|r| matches!(r, Some(Ok(()))))
                        .count();
                    let clean = [&a, &b, &c]
                        .iter()
                        .all(|r| matches!(r, Some(Ok(()) | Err(CapitalError::WebhookReplay(_)))));
                    if accepted > 1 || (clean && accepted != 1) {
                        counters.3.fetch_add(1, SeqCst);
                    }
                    continue;
                }
                let event = format!("sub_{stamp}_{worker}_{sequence}");
                counters.0.fetch_add(1, SeqCst);
                let begun = Instant::now();
                let mut turns = 0;
                loop {
                    turns += 1;
                    let limit = (mode == "cancel" && turns < 4)
                        .then(|| Duration::from_micros(rng.next(9_000)));
                    match deliver(&app, &event, limit).await {
                        Some(StatusCode::NO_CONTENT) => break,
                        Some(StatusCode::CONFLICT) => drop(counters.2.fetch_add(1, SeqCst)),
                        Some(StatusCode::SERVICE_UNAVAILABLE) => {
                            drop(counters.1.fetch_add(1, SeqCst))
                        }
                        Some(StatusCode::INTERNAL_SERVER_ERROR) | None => {}
                        Some(other) => panic!("{other}"),
                    }
                    if begun.elapsed() > Duration::from_secs(3) {
                        lost.lock().unwrap().push(event.clone());
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(5 + rng.next(20))).await;
                }
            }
        });
    }
    while let Some(result) = tasks.join_next().await {
        result.unwrap();
    }
    stop.store(true, SeqCst);
    let mut killed = 0;
    if let Some(kills) = kills {
        killed = kills.await.unwrap();
    }
    let handled = handled.lock().unwrap();
    let never = lost
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            !handled.iter().any(|(body, (done, _))| {
                *done > 0 && String::from_utf8_lossy(body).contains(event.as_str())
            })
        })
        .count();
    let twice = handled.values().filter(|(done, _)| *done > 1).count();
    println!(
        "  webhook {mode} pool {size} workers {workers}: killed {killed}; events {}, 503 answers {}, 409 answers {}; never handled {never}, handled twice {twice}, claims not exactly once {}",
        counters.0.load(SeqCst),
        counters.1.load(SeqCst),
        counters.2.load(SeqCst),
        counters.3.load(SeqCst)
    );
    stats.print(start.elapsed().as_secs_f64());
    store.close().await;
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    sqlx::any::install_default_drivers();
    let (url, kind) = (arg("URL", ""), arg("KIND", "mysql"));
    let seconds = arg("SECS", "8").parse().unwrap();
    let workers = arg("WORKERS", "32").parse().unwrap();
    for size in arg("POOLS", "16,5,1")
        .split(',')
        .map(|size| size.parse::<u32>().unwrap())
    {
        for mode in arg("MODES", "plain,cancel,kill").split(',') {
            if arg("WHAT", "quota,webhook").contains("quota") {
                quota(&url, &kind, mode, size, workers, seconds).await;
            }
            if arg("WHAT", "quota,webhook").contains("webhook") && mode != "lockwait" {
                webhook(&url, &kind, mode, size, workers, seconds).await;
            }
        }
    }
}
