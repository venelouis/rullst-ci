export TESTCONTAINERS_RYUK_DISABLED=true RULLST_REQUIRE_TESTCONTAINERS=true
cargo test -p rullst-capital --all-features 2>&1 | grep -vE "^test .* ok$|Compiling|Download"
cargo test -p rullst-capital --features quota-sql,webhook-sql --test quota_sql_postgres --test quota_sql_mysql --test quota_sql_mariadb --test quota_sql_sqlite -- --test-threads=1 2>&1 | tail -40
