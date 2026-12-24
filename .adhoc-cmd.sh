nproc
git worktree add -q ../clean 28baa37a1; cd ../clean
cargo fmt --all --check && echo "fmt ok"
cargo clippy -q -p rullst-core -p rullst-auth -p rullst-mail -p rullst-ai -p rullst-security --all-features --all-targets -- -D warnings && echo "clippy ok"
cargo test -q -p rullst-core --lib --all-features work_queue 2>&1 | grep -E "test result|FAILED|panicked" || true
cargo test -q -p rullst-auth -p rullst-mail -p rullst-ai -p rullst-security --all-features 2>&1 | grep -E "test result|FAILED|panicked|failed" | sort | uniq -c
python3 .github/assemble-changelog.py --check || true
for c in rullst-core rullst-auth rullst-mail rullst-ai; do python3 .github/public-api.py --check $c 2>&1 | tail -n 3; done || true
for i in 1 2 3 4 5 6 7 8; do ( while :; do :; done ) & done
f=0; for i in $(seq 30); do for c in "rullst-core work_queue" "rullst-auth password" "rullst-mail blocking" "rullst-ai off_worker"; do set -- $c; cargo test -q -p $1 --lib --all-features $2 > o 2>&1 || { f=$((f+1)); grep -E "panicked|FAILED" -A 3 o | head -12; }; done; done
echo "failures in 30 rounds of the four suites with 8 busy loops beside them: $f"; kill $(jobs -p) || true
