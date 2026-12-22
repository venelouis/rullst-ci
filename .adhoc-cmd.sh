set +e
cargo clippy -q -p rullst-macros -p rullst-core -p rullst-orm --all-features --all-targets -- -D warnings; echo "clippy $?"
cargo clippy -q -p rullst-orm --no-default-features --features strict-sqlite --all-targets -- -D warnings; echo "clippy orm $?"
cargo test -q -p rullst-macros 2>&1 | grep -E "result|FAILED|panicked"
cargo test -q -p rullst-core --all-features --lib cache:: 2>&1 | grep -E "result|FAILED|panicked"
cargo test -q -p rullst-core --all-features --test memoize_left_out_parts --test memoize_functions 2>&1 | grep -E "result|FAILED"
cargo test -p rullst-orm --no-default-features --features strict-sqlite --test missing_feature_test --locked 2>&1 | grep -E "^test |mismatch|result" 
python3 .github/public-api.py --check rullst-core >/tmp/a 2>&1; echo "api $?"; true
