//! Measurement harness, not for the pull request.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use rullst_orm::{Orm, Outbox};
use std::time::{Duration, Instant};
fn env(n: &str, d: usize) -> usize {
    std::env::var(n)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(d)
}
async fn deadlocks(maria: bool) -> i64 {
    let sql = if maria {
        "SELECT CAST(VARIABLE_VALUE AS SIGNED) FROM information_schema.GLOBAL_STATUS WHERE VARIABLE_NAME = 'INNODB_DEADLOCKS'"
    } else {
        "SELECT CAST(COUNT AS SIGNED) FROM information_schema.INNODB_METRICS WHERE NAME = 'lock_deadlocks'"
    };
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(Orm::pool().unwrap())
        .await
        .unwrap()
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drain() {
    let Ok(url) = std::env::var("DRAIN_URL") else {
        return;
    };
    let label = std::env::var("DRAIN_LABEL").unwrap();
    let maria = std::env::var("DRAIN_MARIA").is_ok();
    let (runs, workers, events) = (
        env("DRAIN_RUNS", 1),
        env("DRAIN_WORKERS", 16),
        env("DRAIN_EVENTS", 1500),
    );
    Orm::init_with_options(&url, 20.max(workers as u32 + 4), 60)
        .await
        .unwrap();
    Outbox::install().await.unwrap();
    for run in 0..runs {
        let stream: &'static str =
            Box::leak(format!("d{}x{run}", std::process::id()).into_boxed_str());
        for batch in 0..events / 500 {
            let rows = (0..500)
                .map(|r| {
                    format!(
                        "('{stream}','e{}','k','{{}}','pending',0,'','',0,'',1,1,'t')",
                        batch * 500 + r
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            sqlx::query(sqlx::AssertSqlSafe(format!("INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES {rows}"))).execute(Orm::pool().unwrap()).await.unwrap();
        }
        let before = deadlocks(maria).await;
        let t = Instant::now();
        let hs: Vec<_> = (0..workers)
            .map(|w| {
                tokio::spawn(async move {
                    let (mut ids, mut ce, mut ae, mut empty, mut last) =
                        (vec![], 0, 0, 0, Instant::now());
                    let mut lat = vec![];
                    while empty < 3 {
                        let s = Instant::now();
                        match Outbox::claim_next(stream, format!("w{w}"), 60, 5).await {
                            Ok(Some(e)) => {
                                lat.push(s.elapsed().as_micros() as u64);
                                ids.push(e.id);
                                empty = 0;
                                if Outbox::acknowledge(e.id, &e.claim_key).await.is_err() {
                                    ae += 1
                                }
                                last = Instant::now();
                            }
                            Ok(None) => {
                                empty += 1;
                                tokio::time::sleep(Duration::from_millis(10)).await
                            }
                            Err(e) => {
                                if ce == 0 {
                                    eprintln!("CLAIMERR {e}")
                                }
                                ce += 1
                            }
                        }
                    }
                    (ids, ce, ae, last, lat)
                })
            })
            .collect();
        let (mut ids, mut ce, mut ae, mut end, mut lat) = (vec![], 0, 0, t, vec![]);
        for h in hs {
            let r = h.await.unwrap();
            ids.extend(r.0);
            ce += r.1;
            ae += r.2;
            end = end.max(r.3);
            lat.extend(r.4);
        }
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        lat.sort_unstable();
        let (delivered,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM rullst_outbox WHERE stream='{stream}' AND status='delivered' AND attempts=1"))).fetch_one(Orm::pool().unwrap()).await.unwrap();
        println!(
            "RUN\t{label}\t{workers}\tclaimed\t{n}\tunique\t{}\tdelivered\t{delivered}\tclaim_err\t{ce}\tack_err\t{ae}\tdeadlocks\t{}\tper_s\t{:.0}\tp50us\t{}\tp99us\t{}",
            ids.len(),
            deadlocks(maria).await - before,
            n as f64 / (end - t).as_secs_f64(),
            lat[lat.len() / 2],
            lat[lat.len() * 99 / 100]
        );
    }
    let s = Instant::now();
    for _ in 0..300 {
        assert!(
            Outbox::claim_next("idle", "w", 60, 5)
                .await
                .unwrap()
                .is_none()
        );
    }
    println!(
        "IDLE\t{label}\t{:.0}us",
        s.elapsed().as_micros() as f64 / 300.0
    );
}
