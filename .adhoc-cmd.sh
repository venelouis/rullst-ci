set +e; r=0; export RULLST_REQUIRE_TESTCONTAINERS=1
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings || r=1
cargo test -p rullst-orm --all-features --test ended_transactions_postgres || r=1
echo "== mutant"; sed -i "/pub async fn drop_native_enum/a return Ok(()); #[allow(unreachable_code)]" rullst-orm/src/schema/schema_builder.rs; git diff | head -12
cargo test -p rullst-orm --all-features --test ended_transactions_postgres 2>&1 | grep -A3 "panicked\|test result\|^error"
exit $r
