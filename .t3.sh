set +e
export RULLST_REQUIRE_TESTCONTAINERS=true CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
G() { grep -E "^error|^warning|FAILED|panicked|test result|usable|exact|connection [0-9]" -A2 | cut -c1-200 | head -60; }
C="cargo test -p rullst-capital --features quota-sql,webhook-sql,axum --no-fail-fast"; A="cargo test -p rullst-ai --features sql-memory --no-fail-fast --test sql_chat_memory_mysql --test sql_chat_memory_mariadb"
echo "== now"; $C --test quota_sql_mysql --test quota_sql_mariadb --test quota_sql_postgres --test quota_sql_sqlite --test webhook_release_log 2>&1 | G
for i in 1 2 3; do $A cancelled 2>&1 | G; done
$C --lib webhook 2>&1 | G
echo "== hook out"; sed -i 's/rullst_orm::__settle_on_release(options)/options/' rullst-ai/src/ai/memory/sql.rs
for i in 1 2 3; do $A cancelled 2>&1 | G; done
