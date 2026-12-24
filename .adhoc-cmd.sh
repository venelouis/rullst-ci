cargo clippy -p rullst-ai -p rullst-security --all-features --lib --tests -- -D warnings
cargo test -p rullst-security --all-features --lib
cargo test -p rullst-ai --lib
