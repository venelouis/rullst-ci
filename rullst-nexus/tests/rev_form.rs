//! Reviewer check: the masked edit form in a browser with `nexus.js`.
#[path = "sql_matrix/masked.rs"]
#[allow(dead_code)]
mod masked;
#[path = "sql_matrix/masked_values.rs"]
#[allow(dead_code)]
mod masked_values;
mod support;
use axum::{Router, middleware::from_fn};
use rullst_core::security::pii_masking_middleware;
use rullst_nexus::{FieldKind, FieldMeta, Nexus, NexusModel, create_nexus_audit_table};
use rullst_orm::{_sqlx as sqlx, Orm};

struct F;
impl NexusModel for F {
    fn nexus_table() -> &'static str { "rev_f" }
    fn nexus_label() -> &'static str { "F" }
    fn nexus_fields() -> Vec<FieldMeta> {
        vec![
            FieldMeta::new("id", "ID", FieldKind::Number).readonly(),
            FieldMeta::new("title", "Title", FieldKind::Text),
            FieldMeta::new("email", "E", FieldKind::Email),
            FieldMeta::new("num", "N", FieldKind::Integer { min: 0, max: i64::MAX }),
            FieldMeta::new("notes", "Notes", FieldKind::Textarea),
            FieldMeta::new("owner", "O", FieldKind::Enum { options: vec!["ana@example.com", "ada@example.com", "bia@example.org", "none"] }),
            FieldMeta::new("active", "A", FieldKind::Boolean),
        ]
    }
}

fn app() -> Router {
    support::authenticated_test_router(Nexus::new().register::<F>().with_required_audit()).layer(from_fn(pii_masking_middleware))
}

#[test]
fn form_and_submissions() {
    let Ok(dir) = std::env::var("REV_DIR") else { return };
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        Orm::init_with_options("sqlite::memory:", 1, 10).await.unwrap();
        let pool = Orm::try_pool().unwrap();
        let ex = |sql: &'static str| async move { sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap(); };
        ex("CREATE TABLE rev_f (id INTEGER PRIMARY KEY, title TEXT, email TEXT, num BIGINT, notes TEXT, owner TEXT, active INTEGER)").await;
        create_nexus_audit_table().await.unwrap();
        ex("INSERT INTO rev_f VALUES (1,'old','ana@example.com',1234567890123,'call ana@example.com\nor 4111 1111 1111 1111','ana@example.com',1)").await;
        let app = app();
        let (_, form) = masked::send(&app, "GET", "/table/rev_f/record/1/edit", "").await;
        std::fs::write(format!("{dir}/form.html"), form).unwrap();
        if let Ok(bodies) = std::fs::read_to_string(format!("{dir}/bodies.txt")) {
            for line in bodies.lines() {
                let (label, body) = line.split_once('\t').unwrap();
                let (status, text) = masked::send(&app, "POST", "/table/rev_f/record/1", body).await;
                let row: (String, String, i64, String, String, i64) = sqlx::query_as("SELECT * FROM (SELECT title, email, num, notes, owner, active FROM rev_f WHERE id = 1)").fetch_one(pool).await.unwrap();
                println!("RES {label} [{body}] -> {status} {}\nROW {row:?}", &text[..text.len().min(150)]);
            }
        }
    });
}
