set +e; r=0
cargo test -p rullst-orm --features drivers-all --no-fail-fast || r=1
cargo test -p rullst-orm --all-features --lib --test ended_transactions_postgres --no-fail-fast || r=1
cargo test -p rullst-orm-macros --all-features || r=1
cargo test -p rullst-core --all-features --lib artisan || r=1
cargo test -p rullst-core --all-features --lib behavior || r=1
cargo test -p cargo-rullst --lib behavior || r=1
cargo clippy -p rullst-orm-macros -p rullst-orm -p rullst-core --all-features --all-targets -- -D warnings || r=1
cargo clippy -p rullst-orm --features drivers-all --all-targets -- -D warnings || r=1
python3 .github/public-api.py --check rullst-orm || r=1
exit $r
