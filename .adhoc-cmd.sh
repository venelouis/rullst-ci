
set -e
cargo test --locked -p rullst-security --lib honey 2>&1 | tail -5
cargo clippy --locked -p rullst-mail -p rullst-core -p rullst-security -p rullst-ai -p rullst-messaging -p rullst --all-features --all-targets -- -D warnings 2>&1 | tail -20
cargo test --locked -p rullst-mail --all-features --doc 2>&1 | tail -8
cargo test --locked -p rullst-mail --all-features --lib --tests 2>&1 | grep -E "FAILED|panicked|^error|test result" 
