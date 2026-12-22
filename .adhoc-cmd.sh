set +e; r=0; export RULLST_REQUIRE_TESTCONTAINERS=1
curl -fsSL https://github.com/crate-ci/typos/releases/download/v1.53.0/typos-v1.53.0-x86_64-unknown-linux-musl.tar.gz | tar -xz -C /tmp ./typos && /tmp/typos || { echo TYPOS-FAILED; r=1; }
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm -p rullst-orm-macros --all-features --all-targets -- -D warnings || r=1
cargo clippy -p rullst-orm --features drivers-all --all-targets -- -D warnings || r=1
cargo test -p rullst-orm-macros --all-features || r=1
F="-p rullst-orm --features drivers-all"
cargo test $F --no-fail-fast --lib --test strict_transaction_statements_test --test driver_contract_sqlite --test matrix_postgres --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot || r=1
cargo test -p rullst-orm --all-features --test ended_transactions_postgres || r=1
echo "== each check removed, on SQLite"
D=rullst-orm-macros/src/models
for f in save_entrypoints update_builder revision_restore delete_ops trash_ops; do
sed -i "/__transaction_access::ensure_open(tx)/d" $D/$f.rs; git diff --stat -- $D | head -1
cargo test $F --test driver_contract_sqlite 2>&1 | grep -A2 "panicked\|^error" | cut -c1-250; git checkout -q -- $D/$f.rs; done
exit $r
