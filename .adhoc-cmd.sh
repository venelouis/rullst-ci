set +e
export RULLST_REQUIRE_TESTCONTAINERS=true TESTCONTAINERS_RYUK_DISABLED=true
M="cargo test -p rullst-orm --features drivers-all --no-fail-fast --test matrix_mysql --test matrix_mariadb -- --test-threads=1"
f=rullst-orm/src/outbox; cp -r $f /tmp/keep
run() { echo "== $1"; $M 2>&1 | grep -E '^error|panicked|^test |^[a-z].*(expected|left:|lease ended)' -A1 | head -14; rm -r $f; cp -r /tmp/keep $f; find $f -name '*.rs' -exec touch {} +; }
sub() { python3 - "$1" "$2" "$3" <<'P'
import sys; p='rullst-orm/src/outbox/'+sys.argv[1]; t=open(p).read(); assert t.count(sys.argv[2])==1,t.count(sys.argv[2]); open(p,'w').write(t.replace(sys.argv[2],sys.argv[3]))
P
}
B='        let outcome = self.take(&mut transaction, id, now).await?;
        Self::finish(transaction, outcome).await'
run unchanged
sub claim_mysql.rs "$B" '        let _ = (&mut transaction, id, now); Ok(None)'; run "claim_locked Ok(None)"
sub claim_mysql.rs "$B" '        let _ = (&mut transaction, id, now); Ok(Some(Default::default()))'; run "claim_locked Ok(Some(default))"
sub claim_mysql.rs 'let mut transaction = Orm::begin_transaction().await?;
            let now = self.clock.now();' 'let mut transaction = Orm::begin_transaction().await?;
            let now = self.clock.started;'; run "mysql lease from the start of the claim"
sub claim_mysql.rs ' AND stream = ? AND attempts >= ? AND (status' ' AND stream = ? AND attempts >= -1 * ? AND (status'; run "dead letter ignores attempts"
sub claim_mysql.rs "(status = 'pending' OR (status = 'processing' AND claim_expires_at_epoch <= ?)))\"" "(status = 'pending' OR (status = 'processing' AND claim_expires_at_epoch <= ? + 99999999999)))\"" ; run "dead letter ignores a live lease"
echo "== lib and PostgreSQL/SQLite tests with the lease from the start of the claim"
sub claim.rs '        let now = self.clock.now();
        let Some(id)' '        let now = self.clock.started;
        let Some(id)'
cargo test -p rullst-orm --features drivers-all --no-fail-fast --lib --test matrix_postgres --test outbox_claim_order_test --test outbox_transaction_test --test outbox_bounds_test 2>&1 | grep -E 'test result|FAILED|panicked|^error'
cargo test -p rullst-orm --all-features --test outbox_claim_postgres_test 2>&1 | grep -E 'test result|FAILED|panicked|^error'
rm -r $f; cp -r /tmp/keep $f
cargo install cargo-mutants --locked >/dev/null 2>&1
echo "== list"; cargo mutants --list -p rullst-orm -f rullst-orm/src/outbox/claim.rs -f rullst-orm/src/outbox/claim_mysql.rs
echo "== list without the skip"; sed -i '/mutants::skip/d' $f/claim_mysql.rs; cargo mutants --list -p rullst-orm -f rullst-orm/src/outbox/claim_mysql.rs
