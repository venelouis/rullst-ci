set +e; r=0
T="cargo test -p rullst-orm --no-default-features --features drivers-all"
grep -n 'drivers-all\|^default' rullst-orm/Cargo.toml
$T --test matrix_postgres -- --nocapture ended || r=1
$T --test matrix_postgres -- --nocapture || r=1
echo "=== WITHOUT THE PROBE (expected to fail)"
sed -i 's/if self.state() == SUSPECT {/if self.state() == SUSPECT \&\& (before_commit || driver != "postgres") {/' rullst-orm/src/transaction_health.rs
sed -i 's/^        swallowed_error(driver, strict).await;//' rullst-orm/tests/driver_contract/ended_transactions.rs
$T --test matrix_postgres -- --nocapture 2>&1 | tail -40
exit $r
