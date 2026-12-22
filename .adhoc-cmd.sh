set +e; r=0
export RULLST_REQUIRE_TESTCONTAINERS=1
P="-p rullst-orm --all-features --test ended_transactions_postgres"
cargo test $P || r=1
cargo test -p rullst-orm --features drivers-all --test matrix_postgres --test driver_contract_sqlite || r=1
f=rullst-orm/src/transaction_health.rs
for m in "note_error(error: &" "note_managed_result<T>("; do
  cp $f /tmp/keep.rs
  python3 - "$m" <<'PY'
import sys
p='rullst-orm/src/transaction_health.rs'; s=open(p).read(); i=s.index('fn '+sys.argv[1]); j=s.index('{\n',i)
s=s[:j+2]+'    if true { return; }\n'+s[j+2:]; open(p,'w').write(s)
PY
  if cargo test $P > /tmp/m.log 2>&1; then echo "MUTANT SURVIVED $m"; r=1; else grep "panicked\|^error" -A2 /tmp/m.log | head -4; echo "mutant caught $m"; fi
  cp /tmp/keep.rs $f
done
exit $r
