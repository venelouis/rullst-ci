set +e; r=0
step() { echo "== $*"; "$@" > o 2>&1 || { r=1; echo "STEP FAILED"; tail -40 o; }; grep -E "test result|panicked|warning:|^error" o | sort | uniq -c | head -20; }
cargo fetch --locked >/dev/null 2>&1; cargo install --locked cargo-mutants 2>&1 | tail -1
step cargo test -p rullst-connect --all-features --lib challenge
step cargo test -p rullst-privacy --all-features
step cargo clippy -p rullst-connect -p rullst-privacy --all-features --all-targets -- -D warnings
step python3 .github/check-privacy-postgres.py
step python3 .github/check-connect-sql.py
cargo mutants --in-place --no-shuffle -p rullst-connect --features mysql -f rullst-connect/src/challenge/sql/mysql.rs -F repeat_conflicts --test-tool cargo -- --lib challenge 2>&1 | grep -E "MISSED|TIMEOUT|mutants tested|FAILED|ERROR"
cargo mutants --in-place -p rullst-privacy --all-features -f rullst-privacy/src/age_assurance/sqlite.rs -F claim_in_transaction 2>&1 | grep -E "MISSED|TIMEOUT|mutants tested|FAILED|ERROR"
python3 .github/check-privacy-postgres.py --mutants 'claim_in_transaction' 2>&1 | grep -E "MISSED|TIMEOUT|FAILED|mutants tested|^ERROR|error:"
exit $r
