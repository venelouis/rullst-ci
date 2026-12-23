cargo clippy -p rullst-core -p rullst-nexus --all-targets -- -D warnings
cargo clippy -p rullst-core -p rullst-nexus --all-features --all-targets -- -D warnings
cargo clippy -p rullst-nexus --no-default-features --features strict-postgres --lib -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc -p rullst-core -p rullst-nexus --all-features --no-deps
