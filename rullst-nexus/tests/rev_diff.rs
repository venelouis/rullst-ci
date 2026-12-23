//! Reviewer transcript: the panel without response masking.
mod support;
use axum::body::Body;
use rullst_nexus::{FieldKind, FieldMeta, Nexus, NexusModel, create_nexus_audit_table};
use rullst_orm::{_sqlx as sqlx, Orm};
use std::fmt::Write as _;
use support::{authenticated_test_router, local_request};
use tower::ServiceExt;

struct Thing;
impl NexusModel for Thing {
    fn nexus_table() -> &'static str {
        "rev_things"
    }
    fn nexus_label() -> &'static str {
        "Things"
    }
    fn nexus_fields() -> Vec<FieldMeta> {
        vec![
            FieldMeta::new("id", "ID", FieldKind::Number).readonly(),
            FieldMeta::new("name", "Name", FieldKind::Text),
            FieldMeta::new("email", "E-mail", FieldKind::Email),
            FieldMeta::new("site", "Site", FieldKind::Url),
            FieldMeta::new("num", "Num", FieldKind::Number),
            FieldMeta::new("big", "Big", FieldKind::Integer { min: i64::MIN, max: i64::MAX }),
            FieldMeta::new("rel", "Rel", FieldKind::ForeignKey { table: "x", label_col: "y" }),
            FieldMeta::new("notes", "Notes", FieldKind::Textarea),
            FieldMeta::new("doc", "Doc", FieldKind::Json),
            FieldMeta::new("active", "Active", FieldKind::Boolean),
            FieldMeta::new("state", "State", FieldKind::Enum { options: vec!["new", "a**@b.com", "1234567890123"] }),
            FieldMeta::new("day", "Day", FieldKind::Date),
            FieldMeta::new("at", "At", FieldKind::DateTime),
            FieldMeta::new("utc", "Utc", FieldKind::DateTimeUtc),
            FieldMeta::new("tm", "Tm", FieldKind::Time),
            FieldMeta::new("secret", "Secret", FieldKind::Password),
            FieldMeta::new("fixed", "Fixed", FieldKind::Text).readonly(),
            FieldMeta::new("hid", "Hid", FieldKind::Text).hidden(),
        ]
    }
}

#[test]
fn transcript() {
    let Ok(path) = std::env::var("REV_OUT") else { return };
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        Orm::init_with_options("sqlite::memory:", 1, 10).await.unwrap();
        let pool = Orm::try_pool().unwrap();
        for sql in [
            "CREATE TABLE rev_things (id INTEGER PRIMARY KEY, name TEXT, email TEXT, site TEXT, num REAL, big BIGINT, rel BIGINT, notes TEXT, doc TEXT, active INTEGER, state TEXT, day TEXT, at TEXT, utc TEXT, tm TEXT, secret TEXT, fixed TEXT, hid TEXT)",
            "INSERT INTO rev_things VALUES (1,'4111 1111 1111 1111','ana@example.com','https://e.com/?a=bob@example.com',1234567890123.5,9876543210123,1234567890123456,'a\nana@example.com','{\"a\":1234567890123}',1,'1234567890123','2026-01-02','2026-01-02 03:04:05','2026-01-02T03:04:05Z','03:04:05','s','x@example.com','h')",
            "INSERT INTO rev_things VALUES (2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL)",
            "INSERT INTO rev_things VALUES (1234567890123,'a**@b.com',' x@y.com ','u','abc','zz','q','l1\r\nl2','x',7,'other','bad','bad','1700000000000','bad','s','f','h')",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap();
        }
        create_nexus_audit_table().await.unwrap();
        let app = authenticated_test_router(Nexus::new().register::<Thing>().with_required_audit());
        let mut out = String::new();
        let t = "/table/rev_things";
        let edits = [
            "name=a**%40example.com&email=a**%40example.com&site=https://e.com/*********0123",
            "num=*********0123", "big=*********0123", "rel=*********0123", "notes=*%0D%0A*********0123",
            "doc=%22*********0123%22", "doc=*", "state=a**%40b.com", "state=*", "secret=*********0123",
            "fixed=*", "hid=*", "id=*", "nope=*", "name=*&name=*", "day=*", "at=*", "utc=*", "tm=*",
            "active=0&active=1", "active=*", "_token=*", "", "name=", "num=&big=&rel=",
        ];
        let mut requests: Vec<(String, String, String)> = vec![];
        for id in ["1", "2", "1234567890123", "*********0123", "a**%40example.com", "99"] {
            requests.push(("GET".into(), format!("{t}/record/{id}/edit"), String::new()));
            requests.push(("GET".into(), format!("{t}/{id}/edit"), String::new()));
            for body in edits {
                requests.push(("POST".into(), format!("{t}/record/{id}"), body.into()));
            }
            requests.push(("GET".into(), format!("{t}/record/{id}/edit"), String::new()));
        }
        requests.push(("GET".into(), t.into(), String::new()));
        requests.push(("GET".into(), format!("{t}/new"), String::new()));
        for body in edits {
            requests.push(("POST".into(), t.into(), body.into()));
        }
        requests.push(("GET".into(), t.into(), String::new()));
        for body in ["action=delete&selected_ids=*********0123", "action=deactivate&selected_ids=*********0123", "action=deactivate&selected_ids=1"] {
            requests.push(("POST".into(), format!("{t}/batch"), body.into()));
        }
        requests.push(("DELETE".into(), format!("{t}/record/*********0123"), String::new()));
        requests.push(("DELETE".into(), format!("{t}/record/1234567890123"), String::new()));
        requests.push(("GET".into(), t.into(), String::new()));
        for (method, uri, body) in requests {
            let request = local_request()
                .method(method.as_str()).uri(&uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", "rullst_csrf=rev_fixture_token_abc")
                .header("x-csrf-token", "rev_fixture_token_abc")
                .body(Body::from(body.clone())).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let mut headers: Vec<_> = response.headers().iter().filter(|(n, _)| !matches!(n.as_str(), "content-security-policy" | "set-cookie")).map(|(n, v)| format!("{n}: {v:?}")).collect();
            headers.sort();
            let bytes = axum::body::to_bytes(response.into_body(), 4 << 20).await.unwrap();
            writeln!(out, "## {method} {uri} [{body}] -> {status} {headers:?}\n{}", blank(&String::from_utf8_lossy(&bytes))).unwrap();
        }
        let audits: Vec<(String, Option<String>)> = sqlx::query_as("SELECT action, record_key FROM rullst_nexus_audits ORDER BY rowid").fetch_all(pool).await.unwrap();
        writeln!(out, "{audits:?}").unwrap();
        std::fs::write(path, out).unwrap();
    });
}

/// Blanks the per-request CSRF form token and script nonce.
fn blank(html: &str) -> String {
    let mut out = html.to_owned();
    for start in ["name=\"_token\" value=\"", "nonce=\""] {
        let mut from = 0;
        while let Some(at) = out[from..].find(start) {
            let begin = from + at + start.len();
            let end = begin + out[begin..].find('"').unwrap();
            assert!(!out[begin..end].is_empty());
            out.replace_range(begin..end, "X");
            from = begin;
        }
    }
    out
}
