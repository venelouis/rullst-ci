set +e
cargo test -p rullst-macros --lib 2>&1 | grep -E "FAILED|result|panicked|left|right|^error" -A4 | head -60
cargo clippy -q -p rullst-macros -p rullst-core --all-features --all-targets -- -D warnings; echo "clippy $?"
cargo test -p rullst-core --all-features --test memoize_left_out_parts --test memoize_functions 2>&1 | grep -E "^test |result|panicked|^error" -A9 | head -80
cargo test -p cargo-rullst --lib upgrade::rules::tests::docs 2>&1 | grep -E "result|FAILED"
true
