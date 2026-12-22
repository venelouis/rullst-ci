//! REVIEW throwaway.
#![allow(unused, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, Orm, RowSnapshot};
use std::time::Duration;

#[derive(Debug, Clone, Orm)]
#[orm(table = "rv_notes")]
struct RvNote { id: i32, body: String, #[sqlx(skip)] snapshot: RowSnapshot }
#[derive(Debug, Clone, Orm)]
#[orm(table = "rv_rows")]
struct RvRow { id: i32, n: i32, #[sqlx(skip)] snapshot: RowSnapshot }

fn new(b: &str) -> RvNote { RvNote { id: 0, body: b.into(), snapshot: RowSnapshot::default() } }
fn ins(b: &str) -> String { format!("INSERT INTO rv_notes (body) VALUES ('{b}')") }
async fn run(s: &str) { Orm::raw(s).execute().await.expect(s); }
async fn direct(s: &str) { sqlx::raw_sql(sqlx::AssertSqlSafe(s.to_string())).execute(Orm::pool().unwrap()).await.expect(s); }
fn short<T: std::fmt::Debug>(r: &Result<T, Error>) -> String { let s = format!("{r:?}"); s.chars().take(170).collect() }

async fn done<T: std::fmt::Debug>(case: &str, r: Result<T, Error>, d: &str) {
    let mut rows: Vec<String> = RvNote::query().get().await.unwrap().into_iter().map(|n| n.body).collect();
    rows.sort();
    println!("RV {d:8} {case:34} rows={rows:?} -> {}", short(&r));
    // every pooled connection must be outside a transaction
    let mut held = vec![];
    for _ in 0..4 { held.push(Orm::pool().unwrap().acquire().await.unwrap()); }
    for c in &mut held {
        let bad = match d {
            "sqlite" => { let r = sqlx::raw_sql("BEGIN").execute(&mut **c).await; let b = r.is_err(); let _ = sqlx::raw_sql("ROLLBACK").execute(&mut **c).await; b }
            "mariadb" => sqlx::query_as::<_, (i64,)>("SELECT CAST(@@in_transaction AS SIGNED)").fetch_one(&mut **c).await.unwrap().0 != 0,
            "mysql" => sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM information_schema.innodb_trx WHERE trx_mysql_thread_id = CONNECTION_ID()").fetch_one(&mut **c).await.unwrap().0 != 0,
            _ => { let a = sqlx::query_as::<_, (i64,)>("SELECT txid_current()").fetch_one(&mut **c).await.unwrap().0; let b = sqlx::query_as::<_, (i64,)>("SELECT txid_current()").fetch_one(&mut **c).await.unwrap().0; a == b }
        };
        if bad { println!("RV {d:8} {case:34} !!! POOL CONNECTION STILL IN TRANSACTION"); }
    }
    drop(held);
    direct("DELETE FROM rv_notes").await;
    direct(&ins("taken")).await;
}

macro_rules! tx { ($b:block) => { tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |_h| Box::pin(async move { $b }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into()))) }; }

async fn deadlock(case: &'static str, d: &'static str) {
    let mut other = Orm::begin_transaction().await.unwrap();
    sqlx::query("UPDATE rv_rows SET n = n + 1 WHERE id >= 2").execute(&mut *other).await.unwrap();
    let r = tokio::time::timeout(Duration::from_secs(20), Orm::transaction(move |h| Box::pin(async move {
        run(&ins("before")).await;
        run("UPDATE rv_rows SET n = n + 1 WHERE id = 1").await;
        let mut two = RvRow { id: 2, n: 5, snapshot: RowSnapshot::default() };
        let blocked = tokio::spawn(async move {
            let r = sqlx::query("UPDATE rv_rows SET n = n + 1 WHERE id = 1").execute(&mut *other).await;
            let _ = other.rollback().await; r.is_ok()
        });
        tokio::time::sleep(Duration::from_millis(500)).await;
        let victim: Result<(), Error> = match case {
            "deadlock delete_all" => RvRow::query().where_id(2).delete_all().await.map(|_| ()),
            "deadlock save" => two.save().await.map(|_| ()),
            "deadlock delete" => two.delete().await.map(|_| ()),
            "deadlock nested raw" => Orm::transaction(|_| Box::pin(async { Orm::raw("UPDATE rv_rows SET n = 9 WHERE id = 2").execute().await })).await.map(|_| ()),
            "deadlock select for update" => Orm::raw("SELECT id, n FROM rv_rows WHERE id = 2 FOR UPDATE").map_to::<(i32, i32)>().await.map(|_| ()),
            _ => { // sqlx on the handle, error converted, then *_with_tx and raw sqlx on the handle
                let mut g = h.lock().await; let t = g.as_mut().unwrap();
                sqlx::query("UPDATE rv_rows SET n = 9 WHERE id = 2").execute(&mut **t).await.map(|_| ()).map_err(Error::from)
            }
        };
        let ok = blocked.await.unwrap();
        let extra = if case.starts_with("deadlock handle") {
            let mut g = h.lock().await; let t = g.as_mut().unwrap();
            if case.ends_with("save_with_tx") { format!("{}", short(&new("withtx").save_with_tx(t).await)) }
            else { format!("{:?}", sqlx::query("INSERT INTO rv_notes (body) VALUES ('rawhandle')").execute(&mut **t).await.is_ok()) }
        } else { String::new() };
        let later = Orm::raw(ins("after")).execute().await;
        println!("RV {d:8} {case:34} survivor={ok} victim={} later={} {extra}", short(&victim), short(&later));
        Ok::<_, Error>(())
    }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into())));
    done(case, r, d).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review() {
    let Ok(url) = std::env::var("REVIEW_DB_URL") else { return };
    let d: &'static str = Box::leak(std::env::var("REVIEW_KIND").unwrap().into_boxed_str());
    Orm::init_with_options(&url, 6, 30).await.unwrap();
    if std::env::var("REVIEW_STRICT").is_ok() { Orm::set_strict_transactions(true); } // HEADONLY
    for t in ["rv_notes", "rv_rows"] { Schema::drop_if_exists(t).await.unwrap(); }
    Schema::create("rv_notes", |t: &mut Blueprint| { t.id(); t.string("body").not_null().unique().col_type = "VARCHAR(100)".into(); }).await.unwrap();
    Schema::create("rv_rows", |t: &mut Blueprint| { t.id(); t.integer("n").not_null(); }).await.unwrap();
    for _ in 0..20 { run("INSERT INTO rv_rows (n) VALUES (0)").await; }
    let my = d == "mysql" || d == "mariadb";
    direct(&ins("taken")).await;

    macro_rules! hx { ($name:expr, |$h:ident| $b:block) => { let r = tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |$h| Box::pin(async move { $b }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into()))); done($name, r, d).await; }; }
    macro_rules! fail { () => { let _ = Orm::raw(ins("taken")).execute().await; }; }
    macro_rules! raw { ($s:expr) => { Orm::raw($s).execute().await.is_ok() }; }
    hx!("X1 fail, macro ROLLBACK, macro ins", |_h| { run(&ins("x")).await; fail!();
        let a = rullst_orm::execute_query!(sqlx::query("ROLLBACK"), execute, pool).is_ok();
        let b = rullst_orm::execute_query!(sqlx::query("INSERT INTO rv_notes (body) VALUES ('m')"), execute, pool).is_ok();
        println!("RV {d:8}   X1 {a} {b}"); Ok::<_, Error>(()) });
    hx!("X1b same, closure Err", |_h| { run(&ins("x")).await; fail!();
        let _ = rullst_orm::execute_query!(sqlx::query("ROLLBACK"), execute, pool);
        let _ = rullst_orm::execute_query!(sqlx::query("INSERT INTO rv_notes (body) VALUES ('m')"), execute, pool);
        Err::<(), _>(Error::Internal("closure".into())) });
    hx!("X2 fail, handle ROLLBACK, raw ins", |h| { run(&ins("x")).await; fail!();
        let a = sqlx::raw_sql("ROLLBACK").execute(&mut **h.lock().await.as_mut().unwrap()).await.is_ok();
        let b = raw!(ins("go")); println!("RV {d:8}   X2 {a} {b}"); Ok::<_, Error>(()) });
    hx!("X3 fail, handle begin, raw+macro ins", |h| { run(&ins("x")).await; fail!();
        let a = { use sqlx::Connection; let mut g = h.lock().await; let r = (&mut **g.as_mut().unwrap()).begin().await; let ok = r.is_ok(); drop(r); ok };
        let b = raw!(ins("go")); let c = rullst_orm::execute_query!(sqlx::query("INSERT INTO rv_notes (body) VALUES ('m')"), execute, pool).is_ok();
        let e = RvRow::query().where_id(20).delete_all().await.is_ok();
        println!("RV {d:8}   X3 begin={a} raw={b} macro={c} delete_all={e}"); Ok::<_, Error>(()) });

    macro_rules! mac { ($q:expr) => { rullst_orm::execute_query!(sqlx::query($q), execute, pool).map(|_| ()).map_err(Error::from) }; }
    macro_rules! dis { ($q:expr) => { rullst_orm::dispatch_executor!(pool, |ex| sqlx::query($q).execute(ex).await.map(|_| ()).map_err(Error::from)) }; }
    hx!("Y0 handled dup, macro ok", |_h| { run(&ins("x")).await; let e = Orm::transaction(|_| Box::pin(async { mac!("INSERT INTO rv_notes (body) VALUES ('taken')") })).await.is_err(); mac!("INSERT INTO rv_notes (body) VALUES ('m')")?; assert!(e); Ok::<_, Error>(()) });
    hx!("Y1 nested 3 levels, macros", |_h| { mac!("INSERT INTO rv_notes (body) VALUES ('l1')")?;
        Orm::transaction(|_| Box::pin(async { dis!("INSERT INTO rv_notes (body) VALUES ('l2')")?; Orm::transaction(|_| Box::pin(async { mac!("INSERT INTO rv_notes (body) VALUES ('l3')") })).await })).await?;
        new("s").save().await });
    hx!("Y2 app savepoint rullst_probe", |h| { run(&ins("x")).await; for sp in ["SAVEPOINT rullst_probe", "SAVEPOINT other"] { sqlx::raw_sql(sp).execute(&mut **h.lock().await.as_mut().unwrap()).await?; } mac!("INSERT INTO rv_notes (body) VALUES ('m')") });
    if !my || d == "mariadb" {
        hx!("Y3 repaired by macro ROLLBACK TO", |_h| { run(&ins("x")).await; mac!("SAVEPOINT rullst_probe")?; let e = mac!("INSERT INTO rv_notes (body) VALUES ('taken')").is_err(); mac!("ROLLBACK TO SAVEPOINT rullst_probe")?; mac!("INSERT INTO rv_notes (body) VALUES ('m')")?; assert!(e); Ok::<_, Error>(()) });
    }
    if d != "sqlite" { hx!("Y4 read only", |h| { if Orm::driver()? == "postgres" { mac!("SET TRANSACTION READ ONLY")?; } else { let _ = &h; } mac!("SELECT 1") }); }
    if my {
        let mut c = Orm::pool().unwrap().acquire().await.unwrap(); drop(c.as_mut());drop(c);
        for q in ["SET SESSION TRANSACTION READ ONLY", "SET SESSION TRANSACTION READ WRITE"] { let mut held = vec![]; for _ in 0..6 { held.push(Orm::pool().unwrap().acquire().await.unwrap()); } for c in &mut held { sqlx::raw_sql(q).execute(&mut **c).await.unwrap(); } drop(held);
            if q.ends_with("ONLY") { let r = tx!({ let w = mac!("INSERT INTO rv_notes (body) VALUES ('ro')").is_err(); mac!("SELECT 1")?; Ok::<_, Error>(w) }); println!("RV {d:8} Y4b read-only session -> {}", short(&r)); } }
        hx!("Y5 temp table via macro", |_h| { run(&ins("x")).await; mac!("CREATE TEMPORARY TABLE rv_tmp (id INT)")?; mac!("DROP TEMPORARY TABLE rv_tmp")?; Ok::<_, Error>(()) });
        hx!("Y6 macro BEGIN", |_h| { run(&ins("x")).await; mac!("BEGIN").ok(); Orm::raw(ins("y")).execute().await?; Ok::<_, Error>(()) });
        hx!("Y6b macro START TRANSACTION", |_h| { run(&ins("x")).await; mac!("START TRANSACTION").ok(); Orm::raw(ins("y")).execute().await?; Ok::<_, Error>(()) });
    }
    hx!("Y7 macro DDL", |_h| { run(&ins("x")).await; mac!("CREATE TABLE rv_ddl2 (id INT)")?; run(&ins("y")).await; Ok::<_, Error>(()) });
    Schema::drop_if_exists("rv_ddl2").await.unwrap();
    hx!("Y7b Schema DDL", |_h| { run(&ins("x")).await; Schema::create("rv_ddl2", |t: &mut Blueprint| { t.id(); }).await?; run(&ins("y")).await; Ok::<_, Error>(()) });
    Schema::drop_if_exists("rv_ddl2").await.unwrap();
    hx!("Y8 nested macro ROLLBACK, caught", |_h| { run(&ins("x")).await; let n = Orm::transaction(|_| Box::pin(async { mac!("ROLLBACK") })).await; println!("RV {d:8}   Y8 nested={}", short(&n)); let l = Orm::raw(ins("y")).execute().await.is_ok(); println!("RV {d:8}   Y8 later={l}"); Ok::<_, Error>(()) });
    // extra statements
    direct("SELECT 'MARK orm'").await;
    hx!("Y9 ORM only", |_h| { run(&ins("o1")).await; RvNote::query().count().await?; RvNote::query().pluck_string("body").await?; RvRow::query().where_id(20).delete_all().await?; new("o2").save().await?; let _ = Orm::raw("SELECT id FROM rv_rows").map_to::<(i32,)>().await?; RvNote::query().paginate(1, 5).await?; Ok::<_, Error>(()) });
    direct("SELECT 'MARK app'").await;
    hx!("Y9b app macro", |_h| { mac!("INSERT INTO rv_notes (body) VALUES ('a')")?; dis!("INSERT INTO rv_notes (body) VALUES ('b')") });
    direct("SELECT 'MARK stop'").await;
    // migrations
    for kind in [0u8, 1, 2, 3] {
        for t in ["migrations", "rv_mig"] { Schema::drop_if_exists(t).await.unwrap(); }
        let args = vec!["artisan".to_string(), "migrate".to_string()];
        let r = rullst_orm::schema::run_artisan_with_args(&args, vec![Box::new(Mig(kind))], vec![]).await;
        let rec = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM migrations").fetch_one(Orm::pool().unwrap()).await.unwrap().0;
        done(&format!("Z{kind} migration recorded={rec}"), r, d).await;
    }
}

struct Mig(u8);
#[rullst_orm::async_trait]
impl rullst_orm::schema::Migration for Mig {
    fn name(&self) -> &'static str { "m1" }
    fn within_transaction(&self) -> bool { self.0 != 3 }
    async fn down(&self) -> Result<(), Error> { Ok(()) }
    async fn up(&self) -> Result<(), Error> {
        let ddl = "CREATE TABLE rv_mig (id INT NOT NULL, n INT)";
        match self.0 {
            0 => { rullst_orm::execute_query!(sqlx::query(ddl), execute, pool)?; } // DDL through the macro
            1 => { run(&ins("lost")).await; rullst_orm::execute_query!(sqlx::query("ROLLBACK"), execute, pool)?; }
            2 => { Orm::raw(ddl).execute().await?; if Orm::driver()? == "mysql" { let _ = Orm::raw("INSERT INTO rv_mig (n) VALUES (1)").execute().await; } } // ignored HY000 1364
            _ => { return Orm::transaction(move |_| Box::pin(async move { rullst_orm::execute_query!(sqlx::query(ddl), execute, pool)?; Ok(()) })).await; }
        }
        Ok(())
    }
}

#[rullst_orm::test]
async fn sandbox() -> Result<(), Error> {
    if std::env::var("REVIEW_STRICT").is_err() { return Ok(()); }
    Orm::set_strict_transactions(true); // HEADONLY
    Orm::raw("CREATE TEMPORARY TABLE rv_sb (id INT)").execute().await?;
    rullst_orm::execute_query!(sqlx::query("INSERT INTO rv_sb (id) VALUES (1)"), execute, pool)?;
    Orm::transaction(|_| Box::pin(async { rullst_orm::execute_query!(sqlx::query("INSERT INTO rv_sb (id) VALUES (2)"), execute, pool)?; Ok::<_, Error>(()) })).await?;
    let n = Orm::raw("SELECT id FROM rv_sb").map_to::<(i32,)>().await?.len();
    println!("RV sandbox rows={n}"); assert_eq!(n, 2);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bench() {
    let Ok(url) = std::env::var("REVIEW_BENCH_URL") else { return };
    Orm::init_with_options(&url, 1, 30).await.unwrap();
    Schema::create("rv_rows", |t: &mut Blueprint| { t.id(); t.integer("n").not_null(); }).await.unwrap();
    run("INSERT INTO rv_rows (n) VALUES (0)").await;
    let us = Orm::transaction(|_| Box::pin(async move {
        for _ in 0..2000 { Orm::raw("SELECT id, n FROM rv_rows WHERE id = 1").map_to::<(i32, i32)>().await?; }
        let t = std::time::Instant::now();
        for _ in 0..30000 { Orm::raw("SELECT id, n FROM rv_rows WHERE id = 1").map_to::<(i32, i32)>().await?; }
        let a = t.elapsed(); let t = std::time::Instant::now();
        for _ in 0..30000 { RvRow::query().where_id(1).first().await?; }
        Ok::<_, Error>((a.as_nanos() / 30000, t.elapsed().as_nanos() / 30000)) })).await.unwrap();
    println!("BENCH raw_ns={} model_ns={}", us.0, us.1);
}
