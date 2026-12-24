cargo test -p rullst-orm --features strict-sqlite --lib schema; cargo test -p rullst-orm --features strict-sqlite --test driver_contract_sqlite
cargo test -p rullst-orm --no-default-features --features strict-mysql --test matrix_mariadb --test matrix_mariadb_snapshot --test matrix_mysql -- --test-threads=1
cargo test -p rullst-orm --no-default-features --features strict-postgres --test matrix_postgres
cargo test -p rullst-orm --features drivers-all --test matrix_mariadb --test matrix_mysql --test matrix_postgres -- --test-threads=1
cargo clippy -p rullst-orm --features drivers-all --all-targets -- -D warnings
echo MYSQL-8.4; sed -i "s/with_tag(\"8.0\")/with_tag(\"8.4\")/" rullst-orm/tests/matrix_mysql.rs; cargo test -p rullst-orm --no-default-features --features strict-mysql --test matrix_mysql
echo EXPECT-FAILURE; git show HEAD^1:rullst-orm/src/schema/ddl.rs > rullst-orm/src/schema/ddl.rs; ! cargo test -p rullst-orm --no-default-features --features strict-mysql --test matrix_mariadb 2>&1 | tee o | grep -A3 "1064" | head; grep "test result" o
