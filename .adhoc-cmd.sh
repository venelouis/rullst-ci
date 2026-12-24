set -e
nproc
rm -f rullst-ai/examples/zz_* rullst-security/examples/zz_*
cargo fmt --all --check && echo "fmt ok"
cargo clippy -q -p rullst-ai -p rullst-security --all-features --all-targets -- -D warnings && echo "clippy ok"
cargo test -q -p rullst-ai -p rullst-security --all-features 2>&1 | grep -E "test result|FAILED|panicked|failed" | sort | uniq -c
for c in rullst-ai rullst-security; do python3 .github/public-api.py --check $c 2>&1 | tail -3; done || true
# the new tests, repeated, with the CPUs busy
cargo test -q -p rullst-ai --lib --no-run; cargo test -q -p rullst-ai --test guardrail_off_worker --no-run; cargo test -q -p rullst-security --lib --no-run
for i in 1 2 3 4 5 6 7 8; do ( while :; do :; done ) & done
f=0; for i in $(seq 40); do cargo test -q -p rullst-ai --lib off_worker > o 2>&1 || { f=$((f+1)); tail -20 o; }; cargo test -q -p rullst-ai --test guardrail_off_worker > o 2>&1 || { f=$((f+1)); tail -20 o; }; cargo test -q -p rullst-security --lib large_body > o 2>&1 || { f=$((f+1)); tail -20 o; }; cargo test -q -p rullst-security --lib rasp > o 2>&1 || { f=$((f+1)); tail -20 o; }; done
echo "failures in 40 rounds under load: $f"
kill $(jobs -p) || true
