cargo test -p rullst-core --all-features --no-fail-fast 2>&1 | grep -E "test result|FAILED|panicked|error|failed"
