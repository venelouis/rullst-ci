set +e; r=0
F="-p rullst-orm --features drivers-all"
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm -p rullst-orm-macros --all-features --all-targets -- -D warnings || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
export RULLST_REQUIRE_TESTCONTAINERS=1
cargo test $F --lib --no-fail-fast || r=1
cargo test $F --no-fail-fast --test driver_contract_sqlite --test matrix_postgres --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot --test sandbox_test || r=1
cargo test -p rullst-orm --all-features --no-fail-fast --test ended_transactions_postgres || r=1
python3 .github/public-api.py --check rullst-orm || r=1
f=rullst-orm/src/transaction_health.rs
for m in "note_error(error: &" "note_managed_result<T>("; do
  cp $f /tmp/keep.rs
  python3 - "$m" <<'PY'
import sys
p='rullst-orm/src/transaction_health.rs'; s=open(p).read(); i=s.index('fn '+sys.argv[1]); j=s.index('{\n',i)
s=s[:j+2]+'    if true { return; }\n'+s[j+2:]; open(p,'w').write(s)
PY
  for t in "$F --test driver_contract_sqlite" "-p rullst-orm --all-features --test ended_transactions_postgres"; do
    if cargo test $t > /tmp/m.log 2>&1; then echo "MUTANT SURVIVED $m $t"; r=1; else grep "panicked\|^error" -A2 /tmp/m.log | head -4; echo "mutant caught $m"; fi
  done
  cp /tmp/keep.rs $f
done
exit $r
