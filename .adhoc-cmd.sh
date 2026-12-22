set +e; cargo test -p rullst-ai --lib durable -- --nocapture --test-threads=1 2>&1 | grep -E "^error|-->|(^|\.\.\. )K |panicked|test result|FAILED"; true
