set +e; cargo test --locked --no-fail-fast -p rullst-messaging --all-features --lib --tests > o 2>&1; r=$?; grep -E 'FAILED|panicked at|^error' -A4 o | head -45; grep -c 'test result: ok' o; exit $r
