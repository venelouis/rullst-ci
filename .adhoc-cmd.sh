set +e; r=0
F="-p rullst-orm --features drivers-all"
export RULLST_REQUIRE_TESTCONTAINERS=1
cargo fmt --all --check || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings || r=1
cargo test $F --lib --test outbox_claim_order_test --test outbox_transaction_test --test outbox_bounds_test --test matrix_mysql --test matrix_mariadb --test matrix_postgres --no-fail-fast || r=1
cargo test -p rullst-orm --all-features --test outbox_claim_postgres_test || r=1
python3 .github/public-api.py --check rullst-orm || r=1
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_drain-* $1/debug/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1; }
cargo test $F --test zz_drain --no-run; cp $(bin target) /tmp/w32
sed -i 's/= \[32, 128, 512/= [64, 256, 512/' rullst-orm/src/outbox/claim_mysql.rs; grep -n "const WINDOWS" rullst-orm/src/outbox/claim_mysql.rs
cargo test $F --test zz_drain --no-run; cp $(bin target) /tmp/w64
git checkout -q 5a247108b -- rullst-orm/src 2>/dev/null || { git fetch -q --depth 1 https://github.com/Rullst/Rullst 5a247108b45; git checkout -q FETCH_HEAD -- rullst-orm/src; }
rm -f rullst-orm/src/outbox/claim_mysql.rs; cargo test $F --test zz_drain --no-run && cp $(bin target) /tmp/w0
docker run -d --name my -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33061:3306 mysql:8.0 >/dev/null
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33062:3306 mariadb:11.8 >/dev/null
sleep 40
one() { if [ $4 = 1 ]; then export DRAIN_MARIA=1; else unset DRAIN_MARIA; fi
  DRAIN_LABEL=$2 DRAIN_URL=mysql://root:root@127.0.0.1:$3/t $1 --nocapture 2>&1 | grep 'RUN\|IDLE\|panicked'; }
pair() { for i in $(seq $1); do for b in w32 w64 w0; do one /tmp/$b $b-mysql-$DRAIN_WORKERS 33061 0; one /tmp/$b $b-maria-$DRAIN_WORKERS 33062 1; done; done; }
export DRAIN_RUNS=1
export DRAIN_WORKERS=16; pair 10
export DRAIN_WORKERS=1; pair 3
export DRAIN_WORKERS=64; pair 8
exit $r
