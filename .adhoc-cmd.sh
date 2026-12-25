cargo clippy -q -p rullst-core -p rullst-security -p rullst-auth -p rullst-ai -p rullst-mail --all-features --all-targets -- -D warnings && echo clippy ok
cargo test -q -p rullst-core --lib --all-features work_queue 2>&1 | grep -E "test result|FAILED|panicked at|^test " 
for i in $(seq 100); do cargo test -q -p rullst-core --lib --all-features work_queue > o 2>&1 || { echo "round $i failed"; tail -30 o; exit 1; }; done; echo "100 rounds ok"
cargo test -q -p rullst-security -p rullst-auth --all-features 2>&1 | grep -E "test result|FAILED|failed" | sort | uniq -c
RUSTDOCFLAGS="-D warnings" cargo doc -q --no-deps -p rullst-core -p rullst-security --all-features --document-private-items 2>&1 | tail -20 || true
