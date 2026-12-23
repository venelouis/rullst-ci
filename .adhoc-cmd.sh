set +e
cargo test -p rullst-security form_guard 2>&1 | grep -E "^test |result: F|passed;.*[1-9][0-9]* passed|panicked|error|left|right" ; echo "RC test ${PIPESTATUS[0]}"
cargo clippy -p rullst-security --all-features --all-targets -- -D warnings 2>&1 | tail -20; echo "RC clippy ${PIPESTATUS[0]}"
