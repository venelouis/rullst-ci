set +e; r=0
step() { echo "== $*"; "$@" > o 2>&1 || { r=1; echo "STEP FAILED"; tail -60 o; }; grep -E "test result|panicked|warning:|^error" o | sort | uniq -c | head -20; }
step cargo test -p rullst-connect --all-features
step cargo test -p rullst-auth --all-features
step cargo test -p rullst-privacy --all-features
step cargo test -p rullst-core --all-features --lib artisan
step cargo test -p rullst-core --features orm --lib artisan
step python3 .github/check-connect-sql.py
step python3 .github/check-privacy-postgres.py
step cargo clippy -p rullst-connect -p rullst-auth -p rullst-privacy -p rullst-core --all-features --all-targets -- -D warnings
for f in sqlite postgres mysql; do step cargo clippy -p rullst-connect --no-default-features --features $f --all-targets -- -D warnings; done
step cargo clippy -p rullst-privacy --features age-assurance,consent --all-targets -- -D warnings
for c in rullst-connect rullst-privacy rullst-auth rullst-core; do step python3 .github/public-api.py --check $c; done
exit $r
