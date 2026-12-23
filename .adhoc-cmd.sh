cargo test -p cargo-rullst --lib 2>&1 | grep -E "test result|FAILED|panicked"; cargo clippy -p cargo-rullst --all-targets -- -D warnings 2>&1 | tail -3; cargo fmt --all -- --check && echo fmt
