cargo test -p rullst-core -p rullst-nexus 2>&1 | grep -E "FAILED|panicked|test result|Running|error"
cargo test -p rullst-nexus --all-features --lib 2>&1 | grep -E "FAILED|panicked|test result|error"
