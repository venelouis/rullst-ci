export TESTCONTAINERS_RYUK_DISABLED=true
f() { grep -E "^test result|FAILED|panicked|^error|^warning|skipping|^test shared|^test caller" || true; }
F=quota-sql,webhook-sql
for s in postgres mysql sqlite; do echo "== strict-$s, every target"; cargo test -p rullst-capital --features $F,invoice-pdf,actix,conformance,rullst-orm/strict-$s --locked -- --test-threads=1 2>&1 | f; done
export RULLST_REQUIRE_TESTCONTAINERS=true
echo "== CI strict-postgres"; cargo test -p rullst-capital --features $F,rullst-orm/strict-postgres --test quota_sql_postgres --locked -- --test-threads=1 2>&1 | f
echo "== CI strict-mysql"; cargo test -p rullst-capital --features $F,rullst-orm/strict-mysql --test quota_sql_mysql --test quota_sql_mariadb --locked -- --test-threads=1 2>&1 | f
echo "== CI strict-sqlite"; RULLST_REQUIRE_SQLITE_INBOX=1 cargo test -p rullst-capital --features $F,rullst-orm/strict-sqlite --test stripe_inbox_sql --test quota_sql_sqlite --locked 2>&1 | f
echo "== quota only"; cargo clippy -p rullst-capital --features quota-sql --all-targets --locked -- -D warnings 2>&1 | tail -3
echo "== webhook only"; cargo clippy -p rullst-capital --features webhook-sql --all-targets --locked -- -D warnings 2>&1 | tail -3
echo "== lms"; cargo test -p rullst-lms-example --locked 2>&1 | f
