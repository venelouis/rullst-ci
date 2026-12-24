set +e
cargo fetch --locked >/dev/null 2>&1
cargo test -p cargo-rullst --lib -- migration format_written rustfmt 2>&1 | tail -80
cargo clippy -p cargo-rullst --all-targets --all-features -- -D warnings 2>&1 | tail -60
cargo test -p cargo-rullst --test generator_overwrite_cli --test generated_format_cli --test cli_scaffold_behaviors 2>&1 | grep -vE "Compiling|Download" | tail -80
true
