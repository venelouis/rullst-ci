cargo test -p rullst-core -p rullst-capital -p rullst-connect -p rullst-orm --all-features --lib 2>&1 | grep -E "^error|test result|FAILED|panicked" -A3
