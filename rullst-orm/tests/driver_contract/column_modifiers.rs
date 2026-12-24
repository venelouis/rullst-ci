//! Every column helper with every combination of modifiers creates a table,
//! and is added to one, on every driver.

use rullst_orm::schema::{Blueprint, Column, ColumnDefault, Schema};
use rullst_orm::{Error, Orm};

#[derive(rullst_orm::Enum, Debug, Clone, Copy, PartialEq, Eq)]
#[rullst_enum(type_name = "contract_modifier_state", rename_all = "snake_case")]
enum State {
    Draft,
    Sent,
}

type Helper = fn(&mut Blueprint, &str) -> &mut Column;

/// A helper, a default of its type, and whether MySQL/MariaDB can index it.
fn helpers(driver: &str) -> Vec<(&'static str, Helper, ColumnDefault, bool)> {
    let text = || ColumnDefault::Text("draft".to_string());
    let mut helpers: Vec<(_, Helper, _, _)> = vec![
        ("string", |t, n| t.string(n), text(), false),
        (
            "integer",
            |t, n| t.integer(n),
            ColumnDefault::Integer(1),
            true,
        ),
        (
            "big_integer",
            |t, n| t.big_integer(n),
            ColumnDefault::Integer(1),
            true,
        ),
        ("float", |t, n| t.float(n), ColumnDefault::Float(1.5), true),
        (
            "boolean",
            |t, n| t.boolean(n),
            ColumnDefault::Integer(1),
            true,
        ),
        (
            "enum_col",
            |t, n| t.enum_col(n, vec!["draft", "it's"]),
            text(),
            false,
        ),
        (
            "native_enum",
            |t, n| t.native_enum::<State>(n),
            text(),
            true,
        ),
    ];
    // The SQLx `Any` pool refuses date/time columns on the servers.
    if driver == "sqlite" || cfg!(any(feature = "strict-postgres", feature = "strict-mysql")) {
        let now = || ColumnDefault::CurrentTimestamp;
        helpers.extend([
            ("date", (|t, n| t.date(n)) as Helper, now(), true),
            ("time", |t, n| t.time(n), now(), true),
            ("timestamp", |t, n| t.timestamp(n), now(), true),
            ("timestamp_tz", |t, n| t.timestamp_tz(n), now(), true),
        ]);
    }
    helpers
}

pub async fn exercise() {
    let driver = Orm::driver().expect("initialized driver");
    for (helper, add, value, indexable) in helpers(driver) {
        for not_null in [false, true] {
            for default in [None, Some(ColumnDefault::Null), Some(value.clone())] {
                if not_null && default == Some(ColumnDefault::Null) {
                    continue; // Contradictory: MySQL refuses it.
                }
                for unique in [false, true] {
                    if unique && driver == "mysql" && !indexable {
                        continue; // Refused before any DDL runs.
                    }
                    let case = format!(
                        "{driver} {helper} not_null={not_null} default={default:?} unique={unique}"
                    );
                    let modify = |column: &mut Column| {
                        if not_null {
                            column.not_null();
                        }
                        if let Some(default) = &default {
                            column.default(default.clone());
                        }
                        if unique {
                            column.unique();
                        }
                    };
                    created(&case, |table| modify(add(table, "value"))).await;
                    // SQLite cannot add these to a table that exists.
                    let refused = driver == "sqlite"
                        && (not_null && default.is_none()
                            || default == Some(ColumnDefault::CurrentTimestamp));
                    if !refused {
                        added(&case, |table| modify(add(table, "value"))).await;
                    }
                }
            }
        }
    }
    enum_check_applies(driver).await;
}

async fn created(case: &str, column: impl FnOnce(&mut Blueprint)) {
    Schema::create("contract_modifiers", |table| {
        table.id();
        column(table);
    })
    .await
    .unwrap_or_else(|error| panic!("create {case}: {error}"));
    drop_table().await;
}

async fn added(case: &str, column: impl FnOnce(&mut Blueprint)) {
    Schema::create("contract_modifiers", |table| {
        table.id();
    })
    .await
    .expect("create table");
    Schema::table("contract_modifiers", column)
        .await
        .unwrap_or_else(|error| panic!("add {case}: {error}"));
    drop_table().await;
}

async fn drop_table() {
    Schema::drop_if_exists("contract_modifiers")
        .await
        .expect("drop table");
}

/// The constraint still holds, with the default and NOT NULL beside it.
async fn enum_check_applies(driver: &str) {
    Schema::create("contract_modifiers", |table| {
        table.id();
        table.integer("n").not_null();
        table
            .enum_col("value", vec!["draft", "it's"])
            .not_null()
            .default(ColumnDefault::Text("draft".to_string()));
    })
    .await
    .expect("create enum table");
    let insert = |sql: &'static str| async move { Orm::raw(sql).execute().await };
    for accepted in [
        "INSERT INTO contract_modifiers (n) VALUES (1)",
        "INSERT INTO contract_modifiers (n, value) VALUES (2, 'it''s')",
    ] {
        insert(accepted).await.expect(accepted);
    }
    for refused in [
        "INSERT INTO contract_modifiers (n, value) VALUES (3, 'other')",
        "INSERT INTO contract_modifiers (n, value) VALUES (4, NULL)",
    ] {
        let result: Result<_, Error> = insert(refused).await;
        assert!(result.is_err(), "{driver}: {refused}");
    }
    let rows: Vec<(String,)> = Orm::raw("SELECT value FROM contract_modifiers ORDER BY n")
        .map_to()
        .await
        .expect("stored values");
    assert_eq!(
        rows,
        [("draft".to_string(),), ("it's".to_string(),)],
        "{driver}"
    );
    drop_table().await;
}
