set +e; r=0
F="-p rullst-orm --features drivers-all"
export RULLST_REQUIRE_TESTCONTAINERS=1
bin() { ls -t $1/release/build/rullst-orm/*/out/zz_rvb-* $1/release/deps/zz_rvb-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst 5a247108bc6e00a5ed77f0628f330a556309c723 && git worktree add -q /tmp/wmain FETCH_HEAD
git fetch -q --depth 1 https://github.com/Rullst/Rullst 3d0effe2e039652c5b4cc32f891047942dc6303d && git worktree add -q /tmp/wold FETCH_HEAD
cp rullst-orm/tests/zz_rvb.rs /tmp/wmain/rullst-orm/tests/
cp rullst-orm/tests/zz_rvb.rs /tmp/wold/rullst-orm/tests/
for d in "$PWD new" "/tmp/wmain main" "/tmp/wold prev"; do set -- $d
  (cd $1 && touch rullst-orm/src/lib.rs && CARGO_TARGET_DIR=/tmp/t-$2 cargo test --release $F --test zz_rvb --no-run 2>&1 | grep -A12 "^error"); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; done
for img in postgres:18 postgres:14; do
docker rm -fv osav-pg >/dev/null 2>&1; docker run -d --name osav-pg -e POSTGRES_PASSWORD=root -p 33074:5432 $img >/dev/null; sleep 12
export URL=postgres://postgres:root@127.0.0.1:33074/postgres
echo "#### $img"; for b in main new prev; do LABEL=$b /tmp/$b --nocapture 2>&1 | grep -v '^running\|^$\|^test '; done
for i in 1 2 3; do for b in main new; do PERF=1 LABEL=$b /tmp/$b --nocapture 2>&1 | grep BPERF; done; done; done
docker rm -fv osav-pg >/dev/null; rm rullst-orm/tests/zz_rvb.rs
echo "== tests, new"
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
P="-p rullst-orm --all-features --test outbox_claim_postgres_test"
cargo test $P || r=1
cargo test $F --no-fail-fast --lib --test matrix_postgres --test outbox_transaction_test --test outbox_bounds_test || r=1
echo "== mutant"; sed -i 's/if driver == "postgres" {/if driver != "postgres" {/' rullst-orm/src/outbox.rs; git diff --stat; cargo test $P 2>&1 | grep "panicked\|test result" -A1
echo "== new tests on 3d0effe2e"; cp rullst-orm/tests/outbox_claim_postgres_test.rs /tmp/wold/rullst-orm/tests/
(cd /tmp/wold && CARGO_TARGET_DIR=$OLDPWD/target cargo test $P 2>&1 | grep "panicked\|test result\|^error" -A1)
exit $r
