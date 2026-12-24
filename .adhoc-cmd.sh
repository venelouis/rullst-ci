cargo test -p cargo-rullst --bins --lib migration 2>&1 | tail -15; cargo clippy -p cargo-rullst --all-features --all-targets -- -D warnings 2>&1 | tail -5
