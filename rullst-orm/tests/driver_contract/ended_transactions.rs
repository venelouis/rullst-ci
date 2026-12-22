//! A managed transaction that the database, or the application's own SQL,
//! ended before its closure returned: nothing after that point commits on its
//! own, and the call never reports a commit that did not happen.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use rullst_orm::post_commit::after_commit;
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, Orm, RowSnapshot};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_ended_notes")]
struct ContractEndedNote {
    id: i32,
    body: String,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

fn note(body: &str) -> ContractEndedNote {
    ContractEndedNote {
        id: 0,
        body: body.to_string(),
        snapshot: RowSnapshot::default(),
    }
}

fn insert(body: &str) -> String {
    format!("INSERT INTO contract_ended_notes (body) VALUES ('{body}')")
}

async fn run(sql: &str) {
    Orm::raw(sql).execute().await.expect(sql);
}

/// The stored notes; empties the table for the next case.
async fn take_notes() -> Vec<String> {
    let mut bodies: Vec<String> = ContractEndedNote::query()
        .get()
        .await
        .expect("read notes")
        .into_iter()
        .map(|note| note.body)
        .collect();
    bodies.sort();
    run("DELETE FROM contract_ended_notes").await;
    bodies
}

fn assert_ended<T: std::fmt::Debug>(result: Result<T, Error>, case: &str) {
    assert!(
        matches!(&result, Err(Error::DatabaseError(message))
            if message.starts_with("the database ended this whole transaction")
                || message.starts_with("PostgreSQL discarded this whole transaction")),
        "{case}: {result:?}"
    );
}

/// A PostgreSQL error, which no retry can cure, names the way out.
fn assert_discarded<T: std::fmt::Debug>(result: Result<T, Error>, failed: &str) {
    assert!(
        matches!(&result, Err(Error::DatabaseError(message))
            if message.contains(failed)
                && message.contains("nested Orm::transaction")
                && message.contains("ON CONFLICT")
                && !message.contains("again")),
        "{failed}: {result:?}"
    );
}

pub(super) async fn exercise() {
    Schema::create("contract_ended_notes", |table: &mut Blueprint| {
        table.id();
        table.string("body").not_null().unique().col_type = "VARCHAR(100)".to_string();
    })
    .await
    .expect("create notes");
    Schema::create("contract_ended_rows", |table: &mut Blueprint| {
        table.id();
        table.integer("n").not_null();
    })
    .await
    .expect("create rows");
    for _ in 0..20 {
        run("INSERT INTO contract_ended_rows (n) VALUES (0)").await;
    }

    let driver = Orm::driver().expect("driver");
    handled_postgres_errors_keep_the_13_0_result(driver).await;
    own_transaction_control_keeps_the_13_0_result(driver).await;
    for strict in [false, true] {
        Orm::set_strict_transactions(strict);
        swallowed_error(driver, strict).await;
        failed_save_after_a_recovered_one(driver, strict).await;
        recovered_error_still_commits(driver).await;
        clean_save_never_waits_for_a_held_handle(driver).await;
        savepoints_stay_available().await;
        if driver == "mysql" {
            deadlock_victim().await;
            lock_wait_timeout_keeps_the_transaction().await;
            signalled_deadlock_state_keeps_the_transaction().await;
            compound_statement_is_not_transaction_control().await;
        }
    }
    strict_transactions_report_handled_postgres_errors(driver).await;
    own_transaction_control_is_refused(driver).await;
    Orm::set_strict_transactions(false);
    spawned_work_is_outside_the_transaction(driver).await;

    for table in ["contract_ended_notes", "contract_ended_rows"] {
        Schema::drop_if_exists(table).await.expect("drop table");
    }
}

/// PostgreSQL aborts the transaction on any error and SQLite ends it for
/// `OR ROLLBACK`; MySQL keeps it for a duplicate key.
async fn swallowed_error(driver: &'static str, strict: bool) {
    run(&insert("taken")).await;
    let callbacks = Arc::new(AtomicUsize::new(0));
    let ran = callbacks.clone();
    let result = Orm::transaction(move |_| {
        Box::pin(async move {
            after_commit(move || async move {
                ran.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await?;
            run(&insert("before")).await;
            let failing = if driver == "sqlite" {
                insert("taken").replacen("INSERT", "INSERT OR ROLLBACK", 1)
            } else {
                insert("taken")
            };
            let failed = Orm::raw(failing).execute().await;
            assert!(
                matches!(failed, Err(Error::UniqueViolation { .. })),
                "{failed:?}"
            );
            let later = Orm::raw(insert("after")).execute().await;
            let saved = note("saved").save().await;
            let again = Orm::raw(insert("again")).execute().await;
            let read = ContractEndedNote::query().count().await;
            match driver {
                "mysql" => {
                    later.expect("a duplicate key keeps a MySQL transaction");
                    saved.expect("save");
                    again.expect("second raw statement");
                    read.expect("read");
                }
                _ => {
                    assert_ended(later, "raw statement");
                    assert_ended(saved, "model save");
                    assert_ended(again, "second raw statement");
                    assert_ended(read, "read");
                    let nested = Orm::transaction(|_| Box::pin(async { Ok::<_, Error>(()) })).await;
                    assert_ended(nested, "nested transaction");
                }
            }
            Ok::<_, Error>(())
        })
    })
    .await;
    if driver == "mysql" {
        result.expect("the transaction was still open");
        assert_eq!(callbacks.load(Ordering::SeqCst), 1);
        assert_eq!(
            take_notes().await,
            ["after", "again", "before", "saved", "taken"]
        );
        return;
    }
    if driver == "postgres" && !strict {
        // Nothing is stored, so 13.0's result stays.
        result.expect("13.0's result");
    } else {
        assert_ended(result, "commit after a swallowed error");
        assert_eq!(callbacks.load(Ordering::SeqCst), 0);
    }
    assert_eq!(take_notes().await, ["taken"], "{driver}");
}

/// A nested rollback leaves its savepoint on the server. A later failed save
/// must not return to it, which would store "after" without "middle".
async fn failed_save_after_a_recovered_one(driver: &'static str, strict: bool) {
    run(&insert("taken")).await;
    let result = Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            assert!(note("taken").save().await.is_err());
            run(&insert("middle")).await;
            assert!(Orm::raw(insert("taken")).execute().await.is_err());
            let saved = note("saved").save().await;
            let after = Orm::raw(insert("after")).execute().await;
            Ok::<_, Error>((saved.is_ok(), after.is_ok()))
        })
    })
    .await;
    let stored = take_notes().await;
    if driver == "postgres" {
        assert_eq!(stored, ["taken"], "strict {strict}: {result:?}");
        if strict {
            assert_discarded(result, "constraint `");
        } else {
            assert_eq!(result.ok(), Some((false, false)));
        }
    } else {
        assert_eq!(result.ok(), Some((true, true)), "{driver}");
        assert_eq!(stored, ["after", "before", "middle", "saved", "taken"]);
    }
}

/// An error whose savepoint was rolled back leaves the transaction usable.
async fn recovered_error_still_commits(driver: &str) {
    run(&insert("taken")).await;
    Orm::transaction(|_| {
        Box::pin(async move {
            run(&insert("before")).await;
            let nested = Orm::transaction(|_| Box::pin(async { note("taken").save().await })).await;
            assert!(
                matches!(nested, Err(Error::UniqueViolation { .. })),
                "{nested:?}"
            );
            assert!(note("taken").save().await.is_err());
            run(&insert("after")).await;
            Ok::<_, Error>(())
        })
    })
    .await
    .unwrap_or_else(|error| panic!("{driver}: {error}"));
    assert_eq!(take_notes().await, ["after", "before", "taken"]);
}

/// Locks every row but the first in another transaction, which then waits for
/// the first row while the managed transaction asks for the second. InnoDB
/// rolls back the transaction that changed fewer rows.
async fn deadlock_victim() {
    for closure_fails in [false, true] {
        let mut other = Orm::begin_transaction().await.expect("other transaction");
        sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id >= 2")
            .execute(&mut *other)
            .await
            .expect("lock rows");
        let result = Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                run("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1").await;
                let blocked = tokio::spawn(async move {
                    sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
                        .execute(&mut *other)
                        .await
                        .expect("the survivor of the deadlock");
                    other.rollback().await.expect("rollback");
                });
                tokio::time::sleep(Duration::from_millis(500)).await;
                let victim = Orm::raw("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 2")
                    .execute()
                    .await;
                assert!(
                    matches!(&victim, Err(Error::DatabaseError(message)) if message.contains("1213")),
                    "{victim:?}"
                );
                blocked.await.expect("survivor");
                assert_ended(Orm::raw(insert("after")).execute().await, "raw after deadlock");
                assert_ended(note("saved").save().await, "save after deadlock");
                if closure_fails {
                    return Err(Error::Internal("closure failed".to_string()));
                }
                Ok(())
            })
        })
        .await;
        if closure_fails {
            assert!(
                matches!(&result, Err(Error::Internal(message)) if message == "closure failed"),
                "{result:?}"
            );
        } else {
            assert_ended(result, "commit after a deadlock");
        }
        assert_eq!(take_notes().await, Vec::<String>::new());
    }
}

/// Lock wait timeout (1205) undoes only its own statement by default, so the
/// transaction goes on.
async fn lock_wait_timeout_keeps_the_transaction() {
    let mut other = Orm::begin_transaction().await.expect("other transaction");
    sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
        .execute(&mut *other)
        .await
        .expect("lock a row");
    Orm::transaction(|_| {
        Box::pin(async move {
            run("SET SESSION innodb_lock_wait_timeout = 1").await;
            run(&insert("before")).await;
            let waited = Orm::raw("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
                .execute()
                .await;
            assert!(
                matches!(&waited, Err(Error::DatabaseError(message)) if message.contains("1205")),
                "{waited:?}"
            );
            run(&insert("after")).await;
            run("SET SESSION innodb_lock_wait_timeout = 50").await;
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("commit after a lock wait timeout");
    other.rollback().await.expect("rollback");
    assert_eq!(take_notes().await, ["after", "before"]);
}

/// A closure that handles an error itself: a duplicate mapped to a value, and
/// an optional read whose table does not exist.
async fn handle_a_duplicate() -> Result<&'static str, Error> {
    Orm::transaction(|_| {
        Box::pin(async {
            match Orm::raw(insert("taken")).execute().await {
                Ok(_) => Ok("inserted"),
                Err(Error::UniqueViolation { .. }) => Ok("already there"),
                Err(error) => Err(error),
            }
        })
    })
    .await
}

async fn ignore_an_optional_read() -> Result<(i64, bool), Error> {
    Orm::transaction(|_| {
        Box::pin(async {
            let count = ContractEndedNote::query().count().await?;
            let optional = Orm::raw("SELECT id FROM contract_missing_table")
                .map_to::<(i32,)>()
                .await;
            Ok((count, optional.is_ok()))
        })
    })
    .await
}

/// Counts the ORM's warnings on this thread until the guard drops.
#[derive(Clone, Default)]
struct Warnings(Arc<AtomicUsize>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let metadata = event.metadata();
        if *metadata.level() == tracing::Level::WARN && metadata.target() == "rullst_orm" {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Warnings {
    fn watch() -> (Self, tracing::subscriber::DefaultGuard) {
        use tracing_subscriber::prelude::*;
        let warnings = Self::default();
        let guard =
            tracing::subscriber::set_default(tracing_subscriber::registry().with(warnings.clone()));
        (warnings, guard)
    }

    fn take(&self) -> usize {
        self.0.swap(0, Ordering::SeqCst)
    }
}

async fn handled_postgres_errors_keep_the_13_0_result(driver: &str) {
    let (warnings, _guard) = Warnings::watch();
    let expected = usize::from(driver == "postgres");
    run(&insert("taken")).await;
    assert_eq!(
        handle_a_duplicate().await.ok(),
        Some("already there"),
        "{driver}"
    );
    assert_eq!(warnings.take(), expected, "{driver}");
    assert_eq!(
        ignore_an_optional_read().await.ok(),
        Some((1, false)),
        "{driver}"
    );
    assert_eq!(warnings.take(), expected, "{driver}");
    assert_eq!(take_notes().await, ["taken"]);
}

async fn strict_transactions_report_handled_postgres_errors(driver: &str) {
    run(&insert("taken")).await;
    let duplicate = handle_a_duplicate().await;
    let read = ignore_an_optional_read().await;
    if driver == "postgres" {
        assert_discarded(duplicate, "constraint `");
        assert_discarded(read, "SQLSTATE 42P01");
    } else {
        assert_eq!(duplicate.ok(), Some("already there"), "{driver}");
        assert_eq!(read.ok(), Some((1, false)), "{driver}");
    }
    assert_eq!(take_notes().await, ["taken"]);
}

/// Without strict transactions the application's own statement decides, as in
/// 13.0, where SQLite's final commit then finds no transaction.
async fn own_transaction_control_keeps_the_13_0_result(driver: &'static str) {
    let mut cases: Vec<(&'static str, &[&str])> =
        vec![("ROLLBACK", &["after"]), ("COMMIT", &["after", "before"])];
    if driver != "sqlite" {
        cases.push(("COMMIT AND CHAIN", &["after", "before"]));
        cases.push(("ROLLBACK AND CHAIN", &["after"]));
    }
    let (warnings, _guard) = Warnings::watch();
    for (sql, stored) in cases {
        let result = Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                Orm::raw(sql).execute().await?;
                // An error of the application's own work is not judged.
                assert!(
                    Orm::raw("SELECT nope FROM contract_ended_rows")
                        .execute()
                        .await
                        .is_err()
                );
                if driver == "postgres" && sql.ends_with("CHAIN") {
                    run("ROLLBACK AND CHAIN").await;
                }
                run(&insert("after")).await;
                Ok::<_, Error>(())
            })
        })
        .await;
        if driver == "sqlite" {
            assert!(
                matches!(&result, Err(Error::DatabaseError(message)) if message.contains("cannot commit")),
                "{sql}: {result:?}"
            );
        } else {
            result.unwrap_or_else(|error| panic!("{driver} {sql}: {error}"));
        }
        assert_eq!(warnings.take(), 1, "one warning for each transaction");
        assert_eq!(take_notes().await, stored, "{driver} {sql}");
    }
}

async fn own_transaction_control_is_refused(driver: &'static str) {
    let mut statements = vec!["ROLLBACK", "commit;", "/* done */ COMMIT"];
    match driver {
        "mysql" => statements.extend([
            "BEGIN",
            "START TRANSACTION",
            "COMMIT AND CHAIN",
            "# note\nCOMMIT",
            "/*! COMMIT */",
        ]),
        "postgres" => statements.extend(["ROLLBACK AND CHAIN", "/* a /* b */ c */ COMMIT"]),
        _ => statements.push("SELECT 1; COMMIT"),
    }
    let refused = |result: &Result<(), Error>| matches!(result, Err(Error::Validation(message)) if message.contains("Orm::transaction"));
    for sql in statements {
        for ignored in [false, true] {
            let result = Orm::transaction(move |_| {
                Box::pin(async move {
                    run(&insert("before")).await;
                    let control = Orm::raw(sql).execute().await;
                    if !ignored {
                        control?;
                    }
                    assert!(Orm::raw(insert("after")).execute().await.is_err());
                    Ok::<_, Error>(())
                })
            })
            .await;
            assert!(refused(&result), "{driver} {sql} {ignored}: {result:?}");
            // An ignored ROLLBACK never turns into a commit.
            assert_eq!(take_notes().await, Vec::<String>::new(), "{driver} {sql}");
        }
    }
}

/// Savepoints of the application's own stay available, except that MySQL (not
/// MariaDB) cannot prepare the statement, which is its own answer.
async fn savepoints_stay_available() {
    Orm::transaction(|_| {
        Box::pin(async move {
            if let Err(error) = Orm::raw("SAVEPOINT mine").execute().await {
                assert!(
                    matches!(&error, Error::DatabaseError(message) if message.contains("1295")),
                    "SAVEPOINT mine: {error:?}"
                );
                run(&insert("kept")).await;
                return Ok(());
            }
            run(&insert("undone")).await;
            run("ROLLBACK TO SAVEPOINT mine").await;
            run(&insert("kept")).await;
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("application savepoint");
    assert_eq!(take_notes().await, ["kept"]);
}

/// A save that has nothing to send returns, also while the closure holds the
/// shared handle after a failed statement on it.
async fn clean_save_never_waits_for_a_held_handle(driver: &str) {
    run(&insert("clean")).await;
    let result = tokio::time::timeout(
        Duration::from_secs(20),
        Orm::transaction(|handle| {
            Box::pin(async move {
                let mut stored = ContractEndedNote::query()
                    .first()
                    .await?
                    .ok_or(Error::RecordNotFound)?;
                let mut held = handle.lock().await;
                let transaction = held.as_mut().ok_or(Error::RecordNotFound)?;
                // An HY000 error on MySQL and MariaDB: `n` has no default.
                let failing = if Orm::driver()? == "mysql" {
                    "INSERT INTO contract_ended_rows (id) VALUES (900)"
                } else {
                    "SELECT nope FROM contract_ended_rows"
                };
                let failed = sqlx::raw_sql(failing).execute(&mut **transaction).await;
                assert!(failed.map_err(Error::from).is_err());
                stored.save().await?;
                drop(held);
                // Undoes PostgreSQL's failed statement.
                Err::<(), _>(Error::Internal("done".to_string()))
            })
        }),
    )
    .await
    .unwrap_or_else(|_| panic!("{driver}: a clean save waited for the held handle"));
    assert!(
        matches!(&result, Err(Error::Internal(message)) if message == "done"),
        "{result:?}"
    );
    assert_eq!(take_notes().await, ["clean"]);
}

/// A trigger may signal the deadlock's SQLSTATE 40001; InnoDB then undoes only
/// the statement.
async fn signalled_deadlock_state_keeps_the_transaction() {
    let pool = Orm::pool().expect("pool");
    sqlx::raw_sql(
        "CREATE TRIGGER contract_ended_signal BEFORE UPDATE ON contract_ended_notes \
         FOR EACH ROW SIGNAL SQLSTATE '40001' SET MESSAGE_TEXT = 'refused'",
    )
    .execute(pool)
    .await
    .expect("create trigger");
    let result = Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            let signalled = Orm::raw("UPDATE contract_ended_notes SET body = 'changed'")
                .execute()
                .await;
            assert!(signalled.is_err(), "{signalled:?}");
            run(&insert("after")).await;
            Ok::<_, Error>(())
        })
    })
    .await;
    sqlx::raw_sql("DROP TRIGGER contract_ended_signal")
        .execute(pool)
        .await
        .expect("drop trigger");
    result.expect("commit after a signalled error");
    assert_eq!(take_notes().await, ["after", "before"]);
}

/// MariaDB's `BEGIN NOT ATOMIC` opens a block; MySQL has no such statement.
async fn compound_statement_is_not_transaction_control() {
    Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            let compound = Orm::raw("BEGIN NOT ATOMIC SELECT 1; END").execute().await;
            if let Err(error) = compound {
                assert!(
                    matches!(&error, Error::DatabaseError(message) if message.contains("1064")),
                    "{error:?}"
                );
            }
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("commit after a compound statement");
    assert_eq!(take_notes().await, ["before"]);
}

/// `tokio::spawn` starts a task without the caller's transaction: its writes
/// commit on their own. `Orm::ensure_in_transaction` makes that an error.
async fn spawned_work_is_outside_the_transaction(driver: &'static str) {
    assert!(matches!(
        Orm::ensure_in_transaction(),
        Err(Error::Validation(_))
    ));
    let result = Orm::transaction(move |_| {
        Box::pin(async move {
            Orm::ensure_in_transaction()?;
            let guarded = tokio::spawn(async {
                Orm::ensure_in_transaction()?;
                Orm::raw(insert("guarded")).execute().await
            })
            .await
            .expect("guarded task");
            assert!(matches!(guarded, Err(Error::Validation(_))), "{guarded:?}");
            // SQLite allows one writer: spawn before this transaction writes.
            tokio::spawn(async { run(&insert("spawned")).await })
                .await
                .expect("spawned task");
            run(&insert("inside")).await;
            Err::<(), _>(Error::Internal("roll back".to_string()))
        })
    })
    .await;
    assert!(
        matches!(result, Err(Error::Internal(_))),
        "{driver}: {result:?}"
    );
    assert_eq!(take_notes().await, ["spawned"], "{driver}");
    assert!(Orm::ensure_in_transaction().is_err());
}
