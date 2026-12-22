set +e; r=0
cargo fetch --locked >/dev/null 2>&1; cargo install --locked cargo-mutants 2>&1 | tail -1
cargo test -p rullst-connect --all-features --lib challenge 2>&1 | grep -E "test result|panicked|^error"
cargo clippy -p rullst-connect --all-features --all-targets -- -D warnings > o 2>&1 || { r=1; tail -30 o; }
cargo mutants --in-place -p rullst-connect --features mysql -f rullst-connect/src/challenge/sql/mysql.rs -F 'repeat_conflicts|classify' -- --lib challenge 2>&1 | grep -E "MISSED|TIMEOUT|mutants tested|FAILED|ERROR"
exit $r
