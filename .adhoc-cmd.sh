set +e; cargo fetch --locked >/dev/null 2>&1; rc=0; t() { echo "=== $*"; if "$@" > o 2>&1; then grep "^test result" o; echo PASS; else rc=1; echo FAIL; grep -E "^(error|test .*FAILED)|panicked" -A12 o | head -150; fi; }
t cargo clippy -p cargo-rullst -p rullst-studio -p rullst-security --all-features --all-targets -- -D warnings
t cargo test -p rullst-studio --all-features
t cargo test -p rullst-studio --no-default-features --features strict-sqlite --lib listen
t cargo test -p rullst-security --doc --all-features sri
t cargo test -p cargo-rullst --lib
t cargo test -p cargo-rullst --test chat_scaffold_cli --test generated_format_cli --test oauth_scaffold_cli --test realtime_chat_scaffold_cli
exit $rc
