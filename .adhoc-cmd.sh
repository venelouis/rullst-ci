set +e; r=0
export RULLST_REQUIRE_TESTCONTAINERS=1
F="-p rullst-orm --features drivers-all"
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
cargo test $F --no-fail-fast --lib --test strict_transaction_statements_test --test driver_contract_sqlite --test matrix_postgres --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot || r=1
cargo test -p rullst-orm --all-features --no-fail-fast --test ended_transactions_postgres --lib || r=1
exit $r
