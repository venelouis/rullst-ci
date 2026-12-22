//! REVIEW throwaway.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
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

    let r = tx!({ match Orm::raw(ins("taken")).execute().await { Ok(_) => Ok("inserted"), Err(Error::UniqueViolation { .. }) => Ok("already there"), Err(e) => Err(e) } });
    done("P1 idempotent raw insert", r, d).await;
    let r = tx!({ let n = RvNote::query().count().await?; let extra = Orm::raw("SELECT id FROM rv_missing").map_to::<(i32,)>().await.is_ok(); Ok::<_, Error>((n, extra)) });
    done("P2 reads, last optional read fails", r, d).await;
    let r = tx!({ run(&ins("undo-me")).await; let _ = Orm::raw("ROLLBACK").execute().await; Ok::<_, Error>(()) });
    done("P3 ignored raw ROLLBACK, Ok", r, d).await;
    let r = tx!({ run(&ins("x")).await; Orm::raw("COMMIT").execute().await?; run(&ins("y")).await; Ok::<_, Error>(()) });
    done("P4 raw COMMIT then more", r, d).await;
    if d != "sqlite" {
        let r = tx!({ run(&ins("x")).await; Orm::raw("COMMIT AND CHAIN").execute().await?; run(&ins("y")).await; Ok::<_, Error>(()) });
        done("P5 COMMIT AND CHAIN", r, d).await;
        let r = tx!({ run(&ins("x")).await; Orm::raw("ROLLBACK AND CHAIN").execute().await?; run(&ins("y")).await; Ok::<_, Error>(()) });
        done("P5b ROLLBACK AND CHAIN", r, d).await;
    }
    for sql in ["SELECT 1; COMMIT", "# note\nCOMMIT", "/*! COMMIT */", "/* a /* b */ c */ COMMIT", "SET autocommit = 1", "BEGIN NOT ATOMIC SELECT 1; END", ";COMMIT"] {
        let r = tx!({ run(&ins("x")).await; let c = Orm::raw(sql).execute().await; let l = Orm::raw(ins("y")).execute().await; println!("RV {d:8}   [{}] -> {} | later {}", sql.replace('\n', "\\n"), short(&c), short(&l)); Err::<(), _>(Error::Internal("closure".into())) });
        done("P7 evasion, closure Err", r, d).await;
    }
    // handled errors that must stay healthy
    if d != "mysql" {
        let r = tx!({ run("SAVEPOINT mine").await; let dup = Orm::raw(ins("taken")).execute().await.is_err(); let b = Orm::raw("ROLLBACK TO SAVEPOINT mine").execute().await; println!("RV {d:8}   P9 rollback to={}", short(&b)); Orm::raw(ins("ok")).execute().await?; let n = RvNote::query().count().await?; Ok::<_, Error>((dup, n)) });
        done("P9 own savepoint handled", r, d).await;
    }
    let r = tx!({
        for i in 0..3 { let _ = Orm::transaction(move |_| Box::pin(async move { run(&ins(&format!("try{i}"))).await; Orm::raw(ins("taken")).execute().await })).await; }
        let (a, b) = tokio::join!(Orm::transaction(|_| Box::pin(async { Orm::raw(ins("taken")).execute().await })), Orm::transaction(|_| Box::pin(async { Orm::raw(ins("joined")).execute().await })));
        Orm::raw(ins("ok")).execute().await?; Ok::<_, Error>((a.is_err(), b.is_ok())) });
    done("P10 nested retries and join", r, d).await;
    let r = tx!({ let e = new("taken").save().await.is_err(); let mut n = RvNote::query().first().await?.unwrap(); n.save().await?; n.body = "renamed".into(); n.save().await?; Ok::<_, Error>(e) });
    done("P11 save dup then save", r, d).await;
    if d == "postgres" {
        let r = tx!({ run("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY").await; RvNote::query().count().await });
        done("P23 read only", r, d).await;
        let r = tx!({ run("DO $$ BEGIN PERFORM 1; END $$").await; run("SELECT CASE WHEN true THEN 1 END -- COMMIT").await; Ok::<_, Error>(()) });
        done("P24 DO/CASE END", r, d).await;
    }
    if d == "sqlite" {
        for close in [false, true] {
            let r = tx!({ run(&ins("before")).await; let _ = Orm::raw("INSERT OR ROLLBACK INTO rv_notes (body) VALUES ('taken')").execute().await; if close { let l = Orm::raw(ins("later")).execute().await; println!("RV sqlite   later={}", short(&l)); } Err::<(), _>(Error::Internal("closure".into())) });
            done("P15 OR ROLLBACK, closure Err", r, d).await;
        }
    }
    for tail in ["ROLLBACK", "ROLLBACK AND CHAIN"] {
        if d == "sqlite" && tail != "ROLLBACK" { continue; }
        let r = tx!({ run(&ins("x")).await; let e = Orm::raw(ins("taken")).execute().await.is_err(); let b = Orm::raw(tail).execute().await; let l = Orm::raw(ins("retry")).execute().await; println!("RV {d:8}   N2 {tail}={} later={}", short(&b), short(&l)); Ok::<_, Error>(e) });
        done("N2 failed, raw ROLLBACK, go on", r, d).await;
    }
    for (name, how) in [("N3 sqlx begin/rollback", 0), ("N3b sqlx begin/drop", 1), ("N3c sqlx begin/commit err", 2)] {
        let r = tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |h| Box::pin(async move {
            run(&ins("x")).await;
            let e = { use sqlx::Connection; let mut g = h.lock().await; let t = g.as_mut().unwrap();
                let mut sp = (&mut **t).begin().await?;
                let e = sqlx::query("INSERT INTO rv_notes (body) VALUES ('taken')").execute(&mut *sp).await.map_err(Error::from).is_err();
                match how { 0 => sp.rollback().await?, 1 => drop(sp), _ => { let c = sp.commit().await; println!("RV {d:8}   N3c release ok={}", c.is_ok()); } } e };
            let l = Orm::raw(ins("go")).execute().await; println!("RV {d:8}   {name} later={}", short(&l));
            Ok::<_, Error>(e) }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into())));
        done(name, r, d).await;
    }
    let r = tx!({ run(&ins("x")).await; let n = Orm::transaction(|_| Box::pin(async { let _ = Orm::raw(ins("taken")).execute().await; Ok::<_, Error>(()) })).await; let l = Orm::raw(ins("go")).execute().await; println!("RV {d:8}   N4 nested={} later={}", short(&n), short(&l)); Ok::<_, Error>(()) });
    done("N4 nested swallows, outer goes on", r, d).await;
    let r = tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |h| Box::pin(async move {
        run(&ins("x")).await;
        sqlx::raw_sql("SAVEPOINT own").execute(&mut **h.lock().await.as_mut().unwrap()).await?;
        let e = Orm::raw(ins("taken")).execute().await.is_err();
        sqlx::raw_sql("ROLLBACK TO SAVEPOINT own").execute(&mut **h.lock().await.as_mut().unwrap()).await?;
        Orm::raw(ins("go")).execute().await?; Ok::<_, Error>(e) }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into())));
    done("N6 own savepoint on handle", r, d).await;
    let r = tx!({ run(&ins("x")).await; let e = Orm::raw(ins("taken")).execute().await.is_err(); let s = new("saved").save().await.is_ok(); let n = Orm::transaction(|_| Box::pin(async { Orm::raw(ins("nest")).execute().await })).await.is_ok(); let l = Orm::raw(ins("after")).execute().await.is_ok(); println!("RV {d:8}   N7 save={s} nested={n} later={l}"); Ok::<_, Error>(e) });
    done("N7 failed, then save and nested", r, d).await;
    if d == "sqlite" {
        let r = tx!({ run("CREATE TRIGGER rv_tr AFTER INSERT ON rv_rows BEGIN UPDATE rv_rows SET n = CASE WHEN n > 0 THEN 1 ELSE 0 END; SELECT 'a;COMMIT'; END; INSERT INTO rv_notes (body) VALUES ('semi;COMMIT')").await; run("DROP TRIGGER rv_tr").await; Ok::<_, Error>(()) });
        done("N8 sqlite trigger multi", r, d).await;
    }
    if my {
        let r = tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |h| Box::pin(async move {
            run(&ins("x")).await; sqlx::raw_sql("COMMIT").execute(&mut **h.lock().await.as_mut().unwrap()).await?;
            let e = Orm::raw("INSERT INTO rv_rows (id) VALUES (901)").execute().await.is_err();
            let l = Orm::raw(ins("y")).execute().await; println!("RV {d:8}   N9 later={}", short(&l)); Ok::<_, Error>(e) }))).await.unwrap();
        done("N9 sqlx COMMIT + HY000", r, d).await;
    }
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
    for ok in [false, true] {
        hx!(if ok { "X4b nested begin fails, inner Ok" } else { "X4 nested begin fails, inner Err" }, |_h| { run(&ins("x")).await;
            let n = Orm::transaction(move |h| Box::pin(async move { run(&ins("in1")).await; fail!();
                { use sqlx::Connection; let mut g = h.lock().await; let _ = (&mut **g.as_mut().unwrap()).begin().await; }
                let b = raw!(ins("in2")); println!("RV {d:8}   X4 in2={b}");
                if ok { Ok(()) } else { Err(Error::Internal("inner".into())) } })).await;
            let b = raw!(ins("out")); println!("RV {d:8}   X4 nested={} out={b}", short(&n)); Ok::<_, Error>(()) });
        hx!(if ok { "X7b nested raw ROLLBACK, inner Ok" } else { "X7 nested raw ROLLBACK, inner Err" }, |_h| { run(&ins("x")).await;
            let n = Orm::transaction(move |_| Box::pin(async move { run(&ins("in1")).await; fail!(); let a = raw!("ROLLBACK"); let b = raw!(ins("in2")); println!("RV {d:8}   X7 {a} {b}");
                if ok { Ok(()) } else { Err(Error::Internal("inner".into())) } })).await;
            let b = raw!(ins("out")); println!("RV {d:8}   X7 nested={} out={b}", short(&n)); Ok::<_, Error>(()) });
        for tail in ["COMMIT", "COMMIT AND CHAIN", "ROLLBACK", "ROLLBACK AND CHAIN"] {
            if d == "sqlite" && tail.contains("CHAIN") { continue; }
            println!("RV {d:8}   X5 [{tail}] closure ok={ok}");
            hx!("X5 fail, raw end, ins", |_h| { run(&ins("x")).await; fail!(); let a = raw!(tail); let b = raw!(ins("go")); println!("RV {d:8}   X5 {a} {b}");
                if ok { Ok(()) } else { Err(Error::Internal("closure".into())) } });
        }
    }
    hx!("X8 fail, count/delete_all/save/get", |_h| { run(&ins("x")).await; fail!(); let c = RvNote::query().count().await.is_ok(); let e = RvRow::query().where_id(20).delete_all().await.is_ok(); let s = new("s").save().await.is_ok(); let g = RvNote::query().get().await.is_ok(); let r = raw!(ins("go"));
        println!("RV {d:8}   X8 {c} {e} {s} {g} {r}"); Ok::<_, Error>(()) });
    hx!("X9 fail, bad ROLLBACK TO, good one", |_h| { if my { return Ok(()); } run(&ins("x")).await; run("SAVEPOINT good").await; fail!(); let a = raw!("ROLLBACK TO SAVEPOINT gone"); let b = raw!("ROLLBACK TO SAVEPOINT good"); new("s").save().await?; let c = raw!(ins("go")); println!("RV {d:8}   X9 {a} {b} {c}"); Ok::<_, Error>(()) });
    // server log markers: healthy, then one handled nested failure
    direct("SELECT 'MARK healthy'").await;
    let _ = tx!({ for i in 0..4 { run(&ins(&format!("h{i}"))).await; } new("hs").save().await?; Ok::<_, Error>(()) });
    direct("SELECT 'MARK handled'").await;
    direct("DELETE FROM rv_notes WHERE body LIKE 'h%'").await;
    let _ = tx!({ run(&ins("h0")).await; let _ = Orm::transaction(|_| Box::pin(async { Orm::raw(ins("taken")).execute().await })).await; for i in 1..4 { run(&ins(&format!("h{i}"))).await; } Ok::<_, Error>(()) });
    direct("SELECT 'MARK end'").await;
    direct("DELETE FROM rv_notes WHERE body LIKE 'h%'").await;
    // holding the handle: suspect + ORM call that needs no statement
    let r = tokio::time::timeout(Duration::from_secs(5), Orm::transaction(|h| Box::pin(async move {
        let mut n = RvNote::query().first().await?.unwrap();
        let mut g = h.lock().await;
        let bad = if Orm::driver()? == "mysql" { "SELECT * FROM rv_rows WHERE n = ST_GeomFromText('x')" } else { "SELECT nope FROM rv_rows" };
        let e = sqlx::raw_sql(bad).execute(&mut **g.as_mut().unwrap()).await.map_err(Error::from).is_err();
        n.save().await?; drop(g); Ok::<_, Error>(e) }))).await.unwrap_or_else(|_| Err(Error::Internal("HANG".into())));
    done("P21 clean save, handle held", r, d).await;

    if my {
        for sig in ["40001"] {
            let r = tokio::time::timeout(Duration::from_secs(8), Orm::transaction(move |h| Box::pin(async move {
                run(&ins("before")).await;
                let mut g = h.lock().await;
                let e = tokio::spawn(async move { sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SIGNAL SQLSTATE '{sig}'"))).execute(Orm::pool().unwrap()).await }).await.unwrap().map_err(Error::from);
                let _ = &mut g; drop(g); println!("RV {d:8}   other conn: {}", short(&e));
                let l = Orm::raw(ins("after")).execute().await; println!("RV {d:8}   P12 later={}", short(&l)); Ok::<_, Error>(()) }))).await;
            done("P12 40001 from another connection", r.unwrap(), d).await;
        }
        direct("DROP TRIGGER IF EXISTS rv_t").await;
        direct("CREATE TRIGGER rv_t BEFORE UPDATE ON rv_notes FOR EACH ROW SIGNAL SQLSTATE '40001' SET MESSAGE_TEXT = 'app retry'").await;
        let r = tx!({ run(&ins("before")).await; let e = Orm::raw("UPDATE rv_notes SET body = 'z' WHERE body = 'before'").execute().await.is_err(); let l = Orm::raw(ins("after")).execute().await; println!("RV {d:8}   signal later={}", short(&l)); Ok::<_, Error>(e) });
        direct("DROP TRIGGER rv_t").await;
        done("P12b trigger SIGNAL 40001", r, d).await;
        let r = tx!({ run(&ins("before")).await; run("CREATE TABLE IF NOT EXISTS rv_ddl (id INT)").await; let e = Orm::raw("INSERT INTO rv_rows (id) VALUES (900)").execute().await.is_err(); let l = Orm::raw(ins("after")).execute().await; println!("RV {d:8}   ddl later={}", short(&l)); Ok::<_, Error>(e) });
        done("P18 DDL + ignored HY000", r, d).await;
        for c in ["deadlock delete_all", "deadlock save", "deadlock delete", "deadlock nested raw", "deadlock select for update", "deadlock handle save_with_tx", "deadlock handle rawsqlx"] { deadlock(c, d).await; }
        // snapshot isolation conflict (MariaDB error 1020, default since 11.6.2)
        let r = tx!({
            run(&ins("before")).await;
            let n = Orm::raw("SELECT id, n FROM rv_rows WHERE id = 7").map_to::<(i32, i32)>().await?;
            tokio::spawn(async { direct("UPDATE rv_rows SET n = n + 1 WHERE id = 7").await }).await.unwrap();
            let e = Orm::raw("UPDATE rv_rows SET n = 50 WHERE id = 7").execute().await;
            let l = Orm::raw(ins("after")).execute().await;
            println!("RV {d:8}   snapshot {n:?} conflict={} later={}", short(&e), short(&l)); Ok::<_, Error>(()) });
        done("P20 snapshot conflict 1020", r, d).await;
    }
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
