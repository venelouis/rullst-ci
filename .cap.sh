set +e
cargo clippy -p rullst-capital --all-features --all-targets -- -D warnings 2>&1 | grep -E "^(error|warning)|-->|Finished"
for f in webhook-sql quota-sql quota-sql,webhook-sql axum; do cargo clippy -p rullst-capital --no-default-features --features $f --all-targets -- -D warnings 2>&1 | grep -E "^(error|warning)|-->|Finished"; done
cargo test -p rullst-capital --all-features --lib 2>&1 | grep -E "test result|FAILED|panicked"
T() { cargo test -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_mysql --test quota_sql_mariadb --no-fail-fast -- --test-threads=1 2>&1 | grep -E "^error|^test |panicked|lost|left|right|InnoDB" | cut -c1-200; }
echo "== after"; T; T; T; T; T
python3 - <<'P'
p='rullst-capital/src/webhook/sql.rs'
s=open(p).read()
a=s.index("        repeat_conflicts(|_| async {"); b=s.index("        .await\n    }",a)
s=s[:a]+'''        async {
            sqlx::query(delete_claim_sql(self.backend))
                .bind(provider)
                .bind(key)
                .bind(accepted_at)
                .execute(&self.pool)
                .await
                .map_err(|_| CapitalError::WebhookReplayStoreUnavailable)?;
            Ok(())
        }
'''+s[b:]
open(p,'w').write(s)
P
echo "== release not repeated"; T
