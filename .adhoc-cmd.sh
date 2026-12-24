cargo clippy -q -p rullst-core -p rullst-ai -p rullst-security -p rullst-auth -p rullst-mail -p cargo-rullst --all-features --all-targets -- -D warnings
cargo test -q -p rullst-core --all-features --lib work_queue
cargo test -q -p rullst-auth --all-features --lib password
cargo test -q -p rullst-mail --all-features --lib inspection
cargo test -q -p rullst-ai --all-features --lib -- off_worker messages streaming evaluation rag
cargo test -q -p rullst-ai --test guardrail_off_worker
cargo test -q -p cargo-rullst --bin rullst chat || cargo test -q -p cargo-rullst chat
