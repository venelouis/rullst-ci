export RULLST_REQUIRE_TESTCONTAINERS=true CARGO_PROFILE_DEV_DEBUG=0
for w in "new sql.rs" "old sql.rs"; do echo "## $w"; [ "$w" = "old sql.rs" ] && git show 34ca401c1:rullst-capital/src/quota/sql.rs > rullst-capital/src/quota/sql.rs
for t in sqlite postgres mariadb mysql; do echo "# $t"; cargo test -q -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_$t 2>&1 | grep -E "^error|panicked|test result|above-limit|too-many" | cut -c1-220; done; done; exit 0
