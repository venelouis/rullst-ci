set +e
export RULLST_REQUIRE_TESTCONTAINERS=true CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
C="cargo test -p rullst-capital --features quota-sql,webhook-sql,axum"; A="cargo test -p rullst-ai --features sql-memory"
G() { grep -E "^error|^warning|FAILED|failed|panicked|test result|usable|lost" -A5 | cut -c1-300 | head -${1:-60}; }
echo "== clippy"; for p in "-p rullst-orm --features drivers-all" "-p rullst-orm" "-p rullst-orm --features strict-mysql" "-p rullst-orm --features strict-postgres" "-p rullst-orm --features strict-sqlite" "-p rullst-capital --all-features" "-p rullst-capital --features webhook-sql --no-default-features" "-p rullst-ai --features sql-memory" "-p rullst-connect --no-default-features --features mysql"; do cargo clippy -q $p --all-targets -- -D warnings 2>&1 | grep -E "^error" -A8 | head -30; done
echo "== capital lib+tests"; $C 2>&1 | G
echo "== ai"; $A --test sql_chat_memory_mysql --test sql_chat_memory_mariadb --lib 2>&1 | G
echo "== orm lib"; cargo test -p rullst-orm --features drivers-all --lib pool:: 2>&1 | G
echo "== connect lib"; cargo test -p rullst-connect --no-default-features --features mysql --lib challenge 2>&1 | G
echo "== BEFORE: product code of HEAD"
git checkout -q HEAD~1 -- rullst-orm/src rullst-capital/src rullst-ai/src rullst-connect/src/challenge/sql/mysql.rs
git show HEAD:rullst-capital/src/sql_conflict_tests.rs | sed 's/Failure::during(())/Failure::during(true, ())/' > rullst-capital/src/sql_conflict_tests.rs
$C --lib one_statement 2>&1 | G 15
$C --test quota_sql_sqlite --test webhook_release_log --no-fail-fast 2>&1 | G 40
$C --test quota_sql_mysql --test quota_sql_mariadb calls_at_once --no-fail-fast 2>&1 | G 40
$A --test sql_chat_memory_mysql --test sql_chat_memory_mariadb --no-fail-fast 2>&1 | G 30
cargo test -p rullst-connect --no-default-features --features mysql --lib one_statement 2>&1 | G 15
