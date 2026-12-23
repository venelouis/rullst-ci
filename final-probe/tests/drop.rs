#![allow(clippy::all)]
use rullst_orm::{Error, Orm};
use std::{future::Future, task::Poll, time::Duration};
use sqlx::AnyConnection;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, rullst_orm::Orm)]
#[orm(table = "drop_items")]
pub struct Item { pub id: i32, pub name: String, pub qty: i32, pub other: i32, #[sqlx(skip)] #[serde(skip)] pub snapshot: rullst_orm::RowSnapshot }
fn item(name: &str) -> Item { Item { name: name.into(), ..Default::default() } }

async fn polled<F: Future>(polls: usize, f: F) -> Option<F::Output> {
    let mut f = Box::pin(f);
    let mut left = polls;
    std::future::poll_fn(move |cx| {
        if left == 0 { return Poll::Ready(None); }
        left -= 1;
        match f.as_mut().poll(cx) { Poll::Ready(r) => Poll::Ready(Some(r)), Poll::Pending if left == 0 => Poll::Ready(None), Poll::Pending => Poll::Pending }
    }).await
}
async fn rows(c: &mut AnyConnection) -> Vec<(String, i32, i32)> {
    sqlx::query_as("SELECT name, qty, other FROM drop_items ORDER BY id").fetch_all(c).await.unwrap()
}
#[tokio::test(flavor = "multi_thread")]
async fn nothing_half_stored() {
    let url = std::env::var("ORM_URL").unwrap();
    let pg = url.starts_with("postgres");
    for (single_pool, size) in [(true, std::env::var("POOL").unwrap().parse::<u32>().unwrap())] {
        let _ = single_pool;
        Orm::init_with_options(&url, size, 20).await.unwrap();
    }
    let mut c = <AnyConnection as sqlx::Connection>::connect(&url).await.unwrap();
    let id = if pg { "SERIAL PRIMARY KEY" } else { "INT AUTO_INCREMENT PRIMARY KEY" };
    sqlx::raw_sql("DROP TABLE IF EXISTS drop_items").execute(&mut c).await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE TABLE drop_items (id {id}, name VARCHAR(64) NOT NULL UNIQUE, qty INT NOT NULL, other INT NOT NULL)"))).execute(&mut c).await.unwrap();
    let open_sql = if pg { "SELECT COUNT(*) FROM pg_stat_activity WHERE xact_start IS NOT NULL AND datname = current_database() AND pid <> pg_backend_pid()" } else { "SELECT COUNT(*) FROM information_schema.innodb_trx WHERE trx_mysql_thread_id <> CONNECTION_ID()" };
    for single in [false, true] { for strict in [false, true] {
        Orm::set_single_statement_save(single); Orm::set_strict_transactions(strict);
        let tag = format!("pool={} single={single} strict={strict}", std::env::var("POOL").unwrap());
        let (mut dropped, mut stored, mut max_settle) = (0, 0, 0u128);
        for kind in ["pair", "nested", "insert", "update"] {
            let mut done = 0; let mut polls = 0; let (mut kd, mut ks) = (0, 0);
            while done < 4 {
                sqlx::raw_sql("DELETE FROM drop_items").execute(&mut c).await.unwrap();
                let mut base = item("base"); base.save().await.unwrap();
                let before = vec![("base".to_string(), 0, 0)];
                let r: Option<Result<(), Error>> = match kind {
                    "pair" => polled(polls, Orm::transaction(|_| Box::pin(async move { base.qty = 7; base.save().await?; item("two").save().await?; Ok(()) }))).await,
                    "nested" => polled(polls, Orm::transaction(|_| Box::pin(async move { base.qty = 7; base.save().await?;
                        Orm::transaction(|_| Box::pin(async move { item("two").save().await?; Ok::<_, Error>(()) })).await?; Ok(()) }))).await,
                    "insert" => polled(polls, async { let mut x = item("two"); x.qty = 1; x.save().await.map(|_| ()) }).await,
                    _ => polled(polls, async { base.qty = 7; base.other = 7; base.save().await.map(|_| ()) }).await,
                };
                let finished = match r { Some(r) => { r.unwrap(); done += 1; true } None => { kd += 1; false } };
                // the very next pooled statement must commit on its own, at once
                let t = std::time::Instant::now();
                item("next").save().await.unwrap();
                let seen = rows(&mut c).await;
                assert!(seen.iter().any(|r| r.0 == "next"), "{tag} {kind} polls={polls}: autocommit row not visible: {seen:?}");
                let mut open: i64;
                loop {
                    open = sqlx::query_scalar(open_sql).fetch_one(&mut c).await.unwrap();
                    if open == 0 || t.elapsed() > Duration::from_secs(8) { break; }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                max_settle = max_settle.max(t.elapsed().as_millis());
                assert_eq!(open, 0, "{tag} {kind} polls={polls}: transaction left open");
                let seen: Vec<_> = rows(&mut c).await.into_iter().filter(|r| r.0 != "next").collect();
                let after = match kind {
                    "pair" | "nested" => vec![("base".to_string(), 7, 0), ("two".to_string(), 0, 0)],
                    "insert" => vec![("base".to_string(), 0, 0), ("two".to_string(), 1, 0)],
                    _ => vec![("base".to_string(), 7, 7)],
                };
                let whole = seen == after;
                assert!(whole || (!finished && seen == before), "{tag} {kind} polls={polls} finished={finished}: {seen:?}");
                if whole && !finished { ks += 1; }
                polls += 1;
            }
            print!("{kind}:{kd}d/{ks}s ");
            dropped += kd; stored += ks;
        }
        println!("\nMIX drop {tag}: dropped={dropped} of these fully stored={stored} max settle {max_settle} ms");
    }}
}
