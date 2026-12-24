rc=0; t() { echo "=== $*"; "$@" > o 2>&1 && grep -E "^test result|warning:" o || { rc=1; grep -E "^(error|test .*FAILED)|panicked|failures:|^test result: FAILED" -A8 o | head -120; }; }
t cargo clippy -p cargo-rullst -p rullst-studio -p rullst-security -p rullst-orm-macros --all-features --all-targets -- -D warnings
t cargo test -p cargo-rullst --lib
t cargo test -p rullst-studio --all-features
t cargo test -p rullst-security --doc --all-features sri
t cargo test -p rullst --all-features --test chat_scaffold_cli
t cargo test -p cargo-rullst --test chat_scaffold_cli --test generated_format_cli
exit $rc
