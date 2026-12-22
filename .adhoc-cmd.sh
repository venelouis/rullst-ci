
f() { grep -E "test result: F|FAILED|panicked|^error|^warning|left:|right:|remote:|passed" -A4 | grep -v "0 failed" || true; }
set +e
cargo test --locked --no-fail-fast -p rullst-mail --features conformance,capital-invoice,sqlite --lib --tests 2>&1 | f
cargo test --locked -p rullst-core --lib --features queue-sqlite -- scheduler security::telemetry 2>&1 | tail -15
cargo test --locked -p rullst-security --lib honey 2>&1 | tail -12
cargo test --locked -p rullst-ai --test rag_memory_allocation 2>&1 | tail -15
cargo test --locked -p rullst-messaging --all-features --lib redis_streams 2>&1 | tail -30
cargo clippy --locked -p rullst-mail -p rullst-core -p rullst-security -p rullst-ai -p rullst-messaging --all-features --all-targets -- -D warnings 2>&1 | tail -40
python3 .github/check-messaging-redis.py 2>&1 | tail -30
