set +e; r=0
export RULLST_REQUIRE_TESTCONTAINERS=1
P="-p rullst-orm --all-features --test ended_transactions_postgres"
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings || r=1
cargo test $P || r=1
cargo test -p rullst-orm --features drivers-all --test driver_contract_sqlite --test matrix_mysql || r=1
mut() { cp $1 /tmp/keep.rs; python3 - "$@" <<'PY'
import sys
p,a,b=sys.argv[1:]; s=open(p).read(); assert s.count(a)>=1,a; open(p,'w').write(s.replace(a,b,1))
PY
  if cargo test $P >/tmp/m.log 2>&1; then echo "MUTANT SURVIVED $2"; r=1; else grep "panicked\|^error" -A1 /tmp/m.log | head -3; echo "mutant caught"; fi; cp /tmp/keep.rs $1; }
mut rullst-orm/src/transaction_health.rs '    if is_strict()
        && may_end' '    if is_strict()
        || may_end'
mut rullst-orm/src/audit/storage.rs 'async fn insert_prepared(entry: &PreparedAudit) -> Result<(), crate::Error> {
' 'async fn insert_prepared(entry: &PreparedAudit) -> Result<(), crate::Error> {
    if true { return Ok(()); }
'
exit $r
