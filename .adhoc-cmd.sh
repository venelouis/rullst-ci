cargo fmt --all --check && echo fmt-ok; cargo test -p cargo-rullst --lib 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3
