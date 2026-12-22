set +e
cargo clippy -q -p rullst-macros -p rullst-core -p cargo-rullst --all-features --all-targets -- -D warnings; echo "clippy $?"
cargo test -q -p rullst-core --all-features --test memoize_left_out_parts --test memoize_functions 2>&1 | grep result
cargo test -q -p rullst-core --lib cache:: 2>&1 | grep result
cargo test -q -p rullst-orm --no-default-features --features strict-sqlite --test missing_feature_test --locked 2>&1 | tail -4
rustup toolchain install nightly --profile minimal >/dev/null 2>&1; pip install -q cargo-public-api 2>/dev/null; cargo install -q cargo-public-api --locked 2>&1 | tail -2
for c in rullst-core rullst-macros; do python3 .github/public-api.py --check $c 2>&1 | tail -15; done
grep -n "macos\|bash" /dev/null; true
