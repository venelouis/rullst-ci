cargo test -q -p rullst-core --all-features --lib work_queue
cargo test -q -p rullst-auth --all-features --lib password
cargo test -q -p rullst-mail --all-features --lib inspection
cargo test -q -p rullst-ai --all-features --lib -- off_worker messages streaming evaluation rag
cargo test -q -p rullst-ai --test guardrail_off_worker
L=$(ls -t target/debug/build/rullst-core/*/out/rullst_core-* | grep -vE "\.(d|rmeta|rlib)$" | head -1); for i in $(seq 40); do for j in 1 2 3 4 5 6 7 8; do (timeout 120 $L -q work_queue >/tmp/l$j 2>&1 || { echo FAIL; tail -20 /tmp/l$j; }) & done; wait; done; echo stress done
cargo clippy -q -p rullst-core -p rullst-ai -p rullst-security -p rullst-auth -p rullst-mail -p cargo-rullst --all-features --all-targets --keep-going -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc -q --no-deps --all-features -p rullst-core -p rullst-ai
