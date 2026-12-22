
set +e; python3 .github/check-messaging-redis.py > o 2>&1; rc=$?; grep -E "^test [a-z]|^error" o; grep -A8 panicked o
cargo clippy -p rullst-messaging --all-features --all-targets -- -D warnings > c 2>&1 || { rc=1; tail -30 c; }; exit $rc
