set +e; r=0; export RULLST_REQUIRE_TESTCONTAINERS=1
curl -fsSL https://github.com/crate-ci/typos/releases/download/v1.53.0/typos-v1.53.0-x86_64-unknown-linux-musl.tar.gz | tar -xz -C /tmp ./typos && /tmp/typos || { echo TYPOS-FAILED; r=1; }
F="-p rullst-orm --features drivers-all"; A="-p rullst-orm --all-features"
cargo fmt --all --check || r=1
cargo clippy $A --all-targets -- -D warnings || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
RUSTDOCFLAGS="-D warnings" cargo doc $A --no-deps || r=1
cargo test $F --no-fail-fast --lib --test outbox_claim_order_test --test outbox_transaction_test --test outbox_bounds_test --test matrix_mysql --test matrix_mariadb || r=1
cargo test $A --test outbox_claim_postgres_test || r=1
git add -A; git -c user.name=a -c user.email=a@b commit -qm x
m() { echo "== mutant $1: $(git diff --shortstat)"; shift; "$@" 2>&1 | grep -A3 "panicked\|test result\|^error" | cut -c1-250; git checkout -q -- .; }
sed -i '/fn attempt_mysql/,/fn claim_locked/s/self.clock.now()/self.clock.started/' rullst-orm/src/outbox/claim_mysql/run.rs; m "old lease clock, MySQL" cargo test $F --no-fail-fast --test matrix_mysql --test matrix_mariadb
O='/async fn run(/,/^    }/s/self.clock.now()/self.clock.started/'
sed -i "$O" rullst-orm/src/outbox/claim.rs; m "old lease clock, SQLite" cargo test $F --test outbox_claim_order_test
sed -i "$O" rullst-orm/src/outbox/claim.rs; m "old lease clock, PostgreSQL" cargo test $A --test outbox_claim_postgres_test
sed -i "/^fn dead_letter_sql/,/^}/s/attempts >= ?/? >= 0/" rullst-orm/src/outbox/claim_mysql.rs; m "no attempts check" cargo test $F --no-fail-fast --test matrix_mysql --test matrix_mariadb
sed -i "/^fn dead_letter_sql/,/^}/s/claim_expires_at_epoch <= ?/? >= 0/" rullst-orm/src/outbox/claim_mysql.rs; m "no lease check" cargo test $F --no-fail-fast --test matrix_mysql --test matrix_mariadb
exit $r
