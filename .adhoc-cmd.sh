cargo clippy -q -p rullst-ai -p rullst-security --all-features --all-targets -- -D warnings
cargo test -q -p rullst-security --all-features --lib -- ai_firewall rasp inspection
cargo test -q -p rullst-ai --all-features --lib -- off_worker messages streaming evaluation rag
cargo test -q -p rullst-ai --test guardrail_off_worker
B=$(ls -t target/debug/build/rullst-ai/*/out/guardrail_off_worker-* | grep -v '\.d$' | head -1); L=$(ls -t target/debug/build/rullst-ai/*/out/rullst_ai-* | grep -vE '\.(d|rmeta|rlib)$' | head -1); echo $B $L
fails=0; for i in $(seq 12); do for j in 1 2 3 4 5 6; do (timeout 300 $B -q >/tmp/o$j 2>&1 || { echo FAIL-int; tail -20 /tmp/o$j; }) & (timeout 300 $L -q off_worker >/tmp/l$j 2>&1 || { echo FAIL-lib; tail -20 /tmp/l$j; }) & done; wait; done; echo stress done
cargo test -q --release -p rullst-ai --test guardrail_off_worker
RUSTDOCFLAGS="-D warnings" cargo doc -q --no-deps --all-features -p rullst-ai -p rullst-security
python3 .github/public-api.py --check rullst-ai || true
