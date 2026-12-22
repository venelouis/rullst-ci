set +e; r=0
cargo test -p rullst-orm --features drivers-all --lib outbox || exit 1
cargo test -p rullst-orm --features drivers-all --test zz_drain --no-run || exit 1
git worktree add -q /tmp/base 5a247108b || { git fetch -q --depth 1 https://github.com/Rullst/Rullst 5a247108b45 ; git worktree add -q /tmp/base FETCH_HEAD; }
git -C /tmp/base log -1 --oneline
cp rullst-orm/tests/zz_drain.rs /tmp/base/rullst-orm/tests/
(cd /tmp/base && CARGO_TARGET_DIR=/tmp/tb cargo test -p rullst-orm --features drivers-all --test zz_drain --no-run) || exit 1
A=$(ls -t target/debug/build/rullst-orm/*/out/zz_drain-* target/debug/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1)
B=$(ls -t /tmp/tb/debug/build/rullst-orm/*/out/zz_drain-* /tmp/tb/debug/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1)
docker run -d --name my -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33061:3306 mysql:8.0 >/dev/null
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33062:3306 mariadb:11.8 >/dev/null
sleep 40
one() { # bin label port maria
  if [ $4 = 1 ]; then export DRAIN_MARIA=1; else unset DRAIN_MARIA; fi
  DRAIN_LABEL=$2 DRAIN_URL=mysql://root:root@127.0.0.1:$3/t $1 --nocapture 2>&1 | grep 'RUN\|IDLE\|CLAIMERR\|panicked'; }
pair() { for i in $(seq $1); do for d in "33061 0 mysql" "33062 1 maria"; do set -- $d; one $A "after-$3$S" $1 $2; one $B "before-$3$S" $1 $2; done; done; }
export DRAIN_WORKERS=16 DRAIN_RUNS=1; S=; pair 12
export DRAIN_WORKERS=1; S=-1w; pair 2
export DRAIN_WORKERS=64; S=-64w; pair 3
export DRAIN_WORKERS=16; S=-load; for i in 1 2 3 4 5 6 7 8; do yes >/dev/null & done; pair 12; pkill yes
exit $r
