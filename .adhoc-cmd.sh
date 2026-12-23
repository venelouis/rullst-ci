set +e; cargo fetch --locked; cargo test --locked --no-fail-fast -p cargo-rullst --lib > o 2>&1; r=$?; grep -E "FAILED|panicked at|^error" -A4 o | head -45; grep "test result" o; exit $r
