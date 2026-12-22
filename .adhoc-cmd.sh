
set +e; rc=0
cargo clippy -p rullst-ai -p rullst-mail -p rullst-security -p rullst-messaging --all-features --all-targets -- -D warnings 2>&1 | tail -60; [ ${PIPESTATUS[0]} = 0 ] || rc=1
cargo test -p rullst-ai -p rullst-mail -p rullst-security -p rullst-messaging --all-features --no-fail-fast 2>&1 | grep -E "^error|-->|panicked|left:|right:|FAILED|test result: F|failed" ; [ ${PIPESTATUS[0]} = 0 ] || rc=1
python3 .github/check-messaging-redis.py 2>&1 | tail -25; [ ${PIPESTATUS[0]} = 0 ] || rc=1
N=$(grep -o "nightly-[0-9-]*" .github/public-api.py | head -1); rustup toolchain install $N --profile minimal >/dev/null 2>&1; python3 .github/public-api.py rullst-ai rullst-mail rullst-security 2>&1 | tail -5
echo PATCH-BEGIN; git diff -- .github/public-api; echo PATCH-END; exit $rc
