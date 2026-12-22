set +e
F="-p rullst-orm --features drivers-all"
bin() { ls -t $1/$2/build/rullst-orm/*/out/zz_rvb-* $1/$2/deps/zz_rvb-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst 5a247108bc6e00a5ed77f0628f330a556309c723 && git worktree add -q /tmp/wmain FETCH_HEAD
cp rullst-orm/tests/zz_rvb.rs /tmp/wmain/rullst-orm/tests/
for d in "$PWD new" "/tmp/wmain main"; do set -- $d
  (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test --release $F --test zz_rvb --no-run 2>&1 | tail -20); cp $(bin /tmp/t-$2 release) /tmp/$2 || exit 1; done
for img in postgres:18 postgres:14; do
docker rm -fv rvod-pg >/dev/null 2>&1; docker run -d --name rvod-pg -e POSTGRES_PASSWORD=root -p 33074:5432 $img >/dev/null; sleep 12
export URL=postgres://postgres:root@127.0.0.1:33074/postgres
echo "#### $img"; for b in main new; do LABEL=$b /tmp/$b --nocapture 2>&1 | grep -v '^running\|^$\|^test '; done; done
for i in 1 2 3; do for b in main new; do PERF=1 LABEL=$b /tmp/$b --nocapture 2>&1 | grep BPERF; done; done
RULLST_REQUIRE_TESTCONTAINERS=1 cargo test $F --test matrix_postgres 2>&1 | tail -8
