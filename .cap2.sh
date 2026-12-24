export RULLST_REQUIRE_TESTCONTAINERS=1
T='cargo test -p rullst-capital --features quota-sql,webhook-sql --test quota_sql_mysql --test quota_sql_mariadb --no-fail-fast -- calls_at_once --test-threads=1 --nocapture'
echo "== after"; $T 2>&1 | grep -E "webhooks|test |panick|left|right|error|-->" || true
cp rullst-capital/src/webhook/sql.rs /tmp/new.rs
git show HEAD~1:rullst-capital/src/webhook/sql.rs > rullst-capital/src/webhook/sql.rs; touch rullst-capital/src/lib.rs
echo "== before (webhook/sql.rs of main)"; $T 2>&1 | grep -E "webhooks|test |panick|left|right|error|-->" || true
