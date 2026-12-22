set +e
cargo clippy -q -p rullst-macros -p rullst-core -p cargo-rullst --all-features --all-targets -- -D warnings; echo "clippy $?"
cargo test -q -p rullst-macros 2>&1 | grep -vE "^\.+|^$" | tail -30
cargo test -q -p rullst-core --all-features --lib cache:: 2>&1 | tail -40
cargo test -q -p rullst-core --all-features --test memoize_functions --test memoize_left_out_parts --test memo_cache_limits 2>&1 | tail -60
cargo test -q -p cargo-rullst --bin cargo-rullst rustfmt 2>&1 | tail -30
for i in 1 2 3; do cargo test -q -p cargo-rullst --bin cargo-rullst an_interrupted 2>&1 | grep result; done
TRYBUILD=overwrite cargo test -q -p rullst --all-features --test trybuild 2>&1 | tail -30; git diff -- rullst/tests/ui rullst-macros/tests/ui | head -80
