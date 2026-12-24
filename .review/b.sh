cargo test -p rullst-orm --features strict-sqlite --lib schema 2>&1 | grep -E "test result|FAILED|panicked"
grep -ln "driver_contract" rullst-orm/tests/*.rs
cargo test -p rullst-orm --features strict-sqlite --test driver_contract_sqlite 2>&1 | grep -E "^test |test result|panicked|error"
cargo test -p rullst-orm --features strict-postgres --test matrix_postgres 2>&1 | grep -E "^test |test result|panicked|error"
cargo test -p rullst-orm --features strict-mysql --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot 2>&1 | grep -E "^test |test result|panicked|error"
cargo test -p rullst-orm --test matrix_mysql --test matrix_mariadb 2>&1 | grep -E "^test |test result|panicked|error"
cargo test -p cargo-rullst --lib -- format_written rustfmt migration_index orm_feature doctor chat 2>&1 | grep -E "test result|FAILED|panicked"
cargo test -p cargo-rullst --test generated_format_cli 2>&1 | grep -E "^test |test result|panicked"
cargo clippy -p rullst-orm -p cargo-rullst --all-features --all-targets -- -D warnings 2>&1 | tail -4; cargo fmt --all --check && echo fmt ok
