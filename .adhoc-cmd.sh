set +e
cargo fetch --locked >/dev/null 2>&1
cargo test -p cargo-rullst --lib -- migration oauth mfa chat 2>&1 | grep -v "\.\.\. ok" | tail -120
cargo clippy -p cargo-rullst --all-targets --all-features -- -D warnings 2>&1 | grep -vE "Checking|Compiling|Download" | tail -60
cargo test -p cargo-rullst --test generator_overwrite_cli --test generated_format_cli --test cli_scaffold_behaviors 2>&1 | grep -vE "Compiling|Download|\.\.\. ok" | tail -60
cargo test -p rullst-orm --features strict-sqlite --lib schema::migration 2>&1 | tail -20
cargo test -p rullst-orm --features strict-sqlite --test integration_extra --test migration_pool_tests 2>&1 | grep "test result"
cargo clippy -p rullst-orm --features strict-sqlite --all-targets -- -D warnings 2>&1 | tail -5
true
