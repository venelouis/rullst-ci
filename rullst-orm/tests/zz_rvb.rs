//! Reviewer probe, not for the pull request.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use rullst_orm::{Orm, Outbox};
use std::time::Instant;
async fn sql(q: &'static str) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(q)
        .execute(Orm::pool().unwrap())
        .await
        .map(|_| ())
}
async fn show(what: &str) {
    let rows: Vec<(i64, String, String)> = sqlx::query_as("SELECT id, stream || '/' || event_key || '/' || event_kind, left(payload_json, 40) FROM rullst_outbox ORDER BY id").fetch_all(Orm::pool().unwrap()).await.unwrap();
    println!("  {what} committed rows: {rows:?}");
}
async fn try_one(label: &str, what: &str, stream: &'static str, key: &'static str) {
    let mut tx = Orm::begin_transaction().await.unwrap();
    let r =
        Outbox::enqueue_with_tx(&mut tx, stream, key, "kind.a", &serde_json::json!({"n":1})).await;
    let r = match r {
        Ok(e) => format!("Ok(inserted={})", e.inserted),
        Err(e) => format!("Err({e})"),
    };
    let c = tx.commit().await.map_err(|e| e.to_string());
    println!("B {label} {what}: {r} commit {c:?}");
    show(what).await;
    sql("TRUNCATE rullst_outbox").await.unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rvb() {
    let Ok(url) = std::env::var("URL") else {
        return;
    };
    let label = std::env::var("LABEL").unwrap();
    let l = label.as_str();
    Orm::init_with_options(&url, 10, 30).await.unwrap();
    sql("DROP TABLE IF EXISTS rullst_outbox CASCADE")
        .await
        .unwrap();
    Outbox::install().await.unwrap();
    if std::env::var("PERF").is_ok() {
        for (size, dup) in [
            (20_usize, false),
            (200, false),
            (65_000, false),
            (900_000, false),
            (200, true),
            (65_000, true),
        ] {
            let payload = serde_json::json!({"p": "x".repeat(size)});
            let n = if size > 100_000 { 5 } else { 50 };
            let mut v = vec![];
            for round in 0..24 {
                if dup {
                    let mut tx = Orm::begin_transaction().await.unwrap();
                    for i in 0..n {
                        Outbox::enqueue_with_tx(&mut tx, "p", format!("k{i}"), "k", &payload)
                            .await
                            .unwrap();
                    }
                    tx.commit().await.unwrap();
                }
                let mut tx = Orm::begin_transaction().await.unwrap();
                let t = Instant::now();
                for i in 0..n {
                    let e = Outbox::enqueue_with_tx(&mut tx, "p", format!("k{i}"), "k", &payload)
                        .await
                        .unwrap();
                    assert_eq!(e.inserted, !dup);
                }
                if round > 3 {
                    v.push(t.elapsed().as_secs_f64() * 1e3);
                }
                tx.rollback().await.unwrap();
                sql("TRUNCATE rullst_outbox").await.unwrap();
            }
            v.sort_by(f64::total_cmp);
            println!(
                "BPERF {l} {size} bytes dup={dup} n={n} median {:.2} ms",
                v[v.len() / 2]
            );
        }
        return;
    }
    try_one(l, "plain", "s", "k").await;
    let trig = "CREATE OR REPLACE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN";
    for (what, when, body) in [
        (
            "before: payload",
            "BEFORE",
            "NEW.payload_json := '{}'; RETURN NEW;",
        ),
        (
            "before: same payload, other text",
            "BEFORE",
            "NEW.payload_json := '{ \"n\" : 1 }'; RETURN NEW;",
        ),
        (
            "before: stream",
            "BEFORE",
            "NEW.stream := 'other'; RETURN NEW;",
        ),
        (
            "before: event_key",
            "BEFORE",
            "NEW.event_key := 'other'; RETURN NEW;",
        ),
        (
            "before: insert_token",
            "BEFORE",
            "NEW.insert_token := 'other'; RETURN NEW;",
        ),
        ("before: suppressed", "BEFORE", "RETURN NULL;"),
        (
            "after: payload",
            "AFTER",
            "UPDATE rullst_outbox SET payload_json = '{}' WHERE id = NEW.id; RETURN NULL;",
        ),
        (
            "after: kind",
            "AFTER",
            "UPDATE rullst_outbox SET event_kind = 'z' WHERE id = NEW.id; RETURN NULL;",
        ),
        (
            "after: deleted",
            "AFTER",
            "DELETE FROM rullst_outbox WHERE id = NEW.id; RETURN NULL;",
        ),
        ("after: raises", "AFTER", "RAISE EXCEPTION 'no';"),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("{trig} {body} END $$; CREATE TRIGGER t {when} INSERT ON rullst_outbox FOR EACH ROW EXECUTE FUNCTION f();"))).execute(Orm::pool().unwrap()).await.unwrap();
        try_one(l, what, "s", "k").await;
        sql("DROP TRIGGER t ON rullst_outbox").await.unwrap();
    }
    // Deferred constraint trigger that raises at commit.
    sql("CREATE OR REPLACE FUNCTION g() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'late'; END $$; CREATE CONSTRAINT TRIGGER d AFTER INSERT ON rullst_outbox DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION g();").await.unwrap();
    try_one(l, "deferred raise", "s", "k").await;
    sql("DROP TRIGGER d ON rullst_outbox").await.unwrap();
    // Rules.
    sql("CREATE TABLE IF NOT EXISTS copy_of (k text); CREATE RULE r AS ON INSERT TO rullst_outbox DO ALSO INSERT INTO copy_of VALUES (NEW.event_key);").await.unwrap();
    try_one(l, "rule", "s", "k").await;
    sql("DROP RULE r ON rullst_outbox").await.unwrap();
    // Duplicates: same content, reordered JSON, other content; in one and in a later transaction, after a savepoint and in a failed transaction.
    let a = serde_json::json!({"n": 1, "m": 2});
    let mut tx = Orm::begin_transaction().await.unwrap();
    let x = Outbox::enqueue_with_tx(&mut tx, "s", "k", "kind.a", &a)
        .await
        .unwrap();
    let y = Outbox::enqueue_with_tx(&mut tx, "s", "k", "kind.a", &a)
        .await
        .unwrap();
    assert!(x.inserted && !y.inserted && x.id == y.id);
    println!(
        "B {l} dup other kind: {:?}",
        Outbox::enqueue_with_tx(&mut tx, "s", "k", "kind.b", &a)
            .await
            .map_err(|e| e.to_string())
    );
    println!(
        "B {l} dup other payload: {:?}",
        Outbox::enqueue_with_tx(&mut tx, "s", "k", "kind.a", &serde_json::json!(3))
            .await
            .map_err(|e| e.to_string())
    );
    sqlx::raw_sql("SAVEPOINT a")
        .execute(&mut *tx)
        .await
        .unwrap();
    let z = Outbox::enqueue_with_tx(&mut tx, "s", "k2", "kind.a", &a)
        .await
        .unwrap();
    sqlx::raw_sql("ROLLBACK TO a")
        .execute(&mut *tx)
        .await
        .unwrap();
    let z2 = Outbox::enqueue_with_tx(&mut tx, "s", "k2", "kind.a", &a)
        .await
        .unwrap();
    assert!(z.inserted && z2.inserted && z.id != z2.id);
    sqlx::raw_sql("SAVEPOINT b")
        .execute(&mut *tx)
        .await
        .unwrap();
    let _ = sqlx::raw_sql("SELECT 1/0").execute(&mut *tx).await;
    println!(
        "B {l} failed tx: {:?}",
        Outbox::enqueue_with_tx(&mut tx, "s", "k3", "kind.a", &a)
            .await
            .map_err(|e| e.to_string())
    );
    sqlx::raw_sql("ROLLBACK TO b")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    show("dups").await;
    // Two transactions race for one key.
    let mut t1 = Orm::begin_transaction().await.unwrap();
    let r1 = Outbox::enqueue_with_tx(&mut t1, "s", "race", "kind.a", &a)
        .await
        .unwrap();
    let h = tokio::spawn(async move {
        let mut t2 = Orm::begin_transaction().await.unwrap();
        let r = Outbox::enqueue_with_tx(
            &mut t2,
            "s",
            "race",
            "kind.a",
            &serde_json::json!({"n": 1, "m": 2}),
        )
        .await;
        t2.commit().await.unwrap();
        r.unwrap()
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    t1.commit().await.unwrap();
    let r2 = h.await.unwrap();
    println!(
        "B {l} race: first {} second {} same id {}",
        r1.inserted,
        r2.inserted,
        r1.id == r2.id
    );
    // Partitioned table.
    sql("DROP TABLE rullst_outbox; CREATE TABLE rullst_outbox (id BIGINT GENERATED BY DEFAULT AS IDENTITY, stream VARCHAR(128) NOT NULL, event_key VARCHAR(128) NOT NULL, event_kind VARCHAR(128) NOT NULL, payload_json TEXT NOT NULL, status VARCHAR(16) NOT NULL, attempts INTEGER NOT NULL, claimed_by VARCHAR(128) NOT NULL, claim_key VARCHAR(128) NOT NULL, claim_expires_at_epoch BIGINT NOT NULL, last_error VARCHAR(512) NOT NULL, available_at_epoch BIGINT NOT NULL, created_at_epoch BIGINT NOT NULL, delivered_at_epoch BIGINT, insert_token VARCHAR(32) NOT NULL, UNIQUE (stream, event_key)) PARTITION BY HASH (stream); CREATE TABLE p0 PARTITION OF rullst_outbox FOR VALUES WITH (MODULUS 2, REMAINDER 0); CREATE TABLE p1 PARTITION OF rullst_outbox FOR VALUES WITH (MODULUS 2, REMAINDER 1);").await.unwrap();
    for st in ["pa", "pb", "pc"] {
        try_one(l, "partitioned", st, "k").await;
    }
    // Triggers declared on a partitioned parent, on a sub-partitioned level and on the leaf.
    sql("ALTER TABLE rullst_outbox DETACH PARTITION p0; DROP TABLE p0; CREATE TABLE p0 PARTITION OF rullst_outbox FOR VALUES WITH (MODULUS 2, REMAINDER 0) PARTITION BY HASH (stream); CREATE TABLE p00 PARTITION OF p0 FOR VALUES WITH (MODULUS 1, REMAINDER 0);").await.unwrap();
    for (on, streams) in [
        ("rullst_outbox", ["pa", "pb", "pc", "pd"]),
        ("p0", ["pa", "pb", "pc", "pd"]),
        ("p00", ["pa", "pb", "pc", "pd"]),
        ("p1", ["pa", "pb", "pc", "pd"]),
    ] {
        for (when, level, body) in [
            ("BEFORE", "ROW", "NEW.payload_json := '{}'; RETURN NEW;"),
            ("BEFORE", "ROW", "NEW.event_key := 'other'; RETURN NEW;"),
            (
                "BEFORE",
                "ROW",
                "NEW.stream := NEW.stream || 'x'; RETURN NEW;",
            ),
            (
                "AFTER",
                "ROW",
                "UPDATE rullst_outbox SET payload_json = '{}' WHERE id = NEW.id; RETURN NULL;",
            ),
            (
                "AFTER",
                "ROW",
                "DELETE FROM rullst_outbox WHERE id = NEW.id; RETURN NULL;",
            ),
            (
                "AFTER",
                "STATEMENT",
                "UPDATE rullst_outbox SET payload_json = '{}'; RETURN NULL;",
            ),
            (
                "AFTER",
                "STATEMENT",
                "DELETE FROM rullst_outbox; RETURN NULL;",
            ),
        ] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!("{trig} {body} END $$; CREATE TRIGGER t {when} INSERT ON {on} FOR EACH {level} EXECUTE FUNCTION f();"))).execute(Orm::pool().unwrap()).await.unwrap();
            for st in streams {
                try_one(l, &format!("part {on} {when} {level} {body}"), st, "k").await;
            }
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP TRIGGER t ON {on}")))
                .execute(Orm::pool().unwrap())
                .await
                .unwrap();
        }
    }
    // An updatable view over the table, with a trigger on the table and without.
    sql("DROP TABLE rullst_outbox").await.unwrap();
    Outbox::install().await.unwrap();
    sql("ALTER TABLE rullst_outbox RENAME TO base_outbox; CREATE VIEW rullst_outbox AS SELECT * FROM base_outbox").await.unwrap();
    for key in ["v1", "v2"] {
        let mut tx = Orm::begin_transaction().await.unwrap();
        let r = Outbox::enqueue_with_tx(&mut tx, "s", key, "kind.a", &a)
            .await
            .map(|e| e.inserted)
            .map_err(|e| e.to_string());
        println!("B {l} view {key}: {r:?}");
        tx.rollback().await.unwrap();
        sql("CREATE OR REPLACE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.payload_json := '{}'; RETURN NEW; END $$; DROP TRIGGER IF EXISTS t ON base_outbox; CREATE TRIGGER t BEFORE INSERT ON base_outbox FOR EACH ROW EXECUTE FUNCTION f()").await.unwrap();
    }
    sql("DROP VIEW rullst_outbox; ALTER TABLE base_outbox RENAME TO rullst_outbox")
        .await
        .unwrap();
    // RLS, as a role that is not the owner.
    sql("DROP TABLE rullst_outbox").await.unwrap();
    Outbox::install().await.unwrap();
    sql("DO $$ BEGIN CREATE ROLE app; EXCEPTION WHEN duplicate_object THEN NULL; END $$; GRANT ALL ON rullst_outbox TO app; GRANT ALL ON SEQUENCE rullst_outbox_id_seq TO app; ALTER TABLE rullst_outbox ENABLE ROW LEVEL SECURITY; CREATE POLICY ins ON rullst_outbox FOR INSERT TO app WITH CHECK (true); CREATE POLICY sel ON rullst_outbox FOR SELECT TO app USING (stream LIKE 'mine%');").await.unwrap();
    for st in ["mine", "theirs"] {
        let mut tx = Orm::begin_transaction().await.unwrap();
        sqlx::raw_sql("SET LOCAL ROLE app")
            .execute(&mut *tx)
            .await
            .unwrap();
        let r = Outbox::enqueue_with_tx(&mut tx, st, "k", "kind.a", &a)
            .await
            .map(|e| e.inserted)
            .map_err(|e| e.to_string());
        println!(
            "B {l} rls {st}: {r:?} usable after {:?}",
            sqlx::raw_sql("SELECT 1").execute(&mut *tx).await.is_ok()
        );
        tx.rollback().await.unwrap();
    }
}
