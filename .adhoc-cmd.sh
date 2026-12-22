set +e
F="-p rullst-orm --features drivers-all"
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_drain-* $1/debug/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1; }
cargo test --release $F --test zz_drain --no-run || exit 1; cp $(ls -t target/release/build/rullst-orm/*/out/zz_drain-* target/release/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1) /tmp/new
git checkout -q 5a247108b -- rullst-orm/src 2>/dev/null || { git fetch -q --depth 1 https://github.com/Rullst/Rullst 5a247108b45; git checkout -q FETCH_HEAD -- rullst-orm/src; }
rm -f rullst-orm/src/outbox/claim_mysql*.rs; touch rullst-orm/src/lib.rs
cargo test --release $F --test zz_drain --no-run || exit 1; cp $(ls -t target/release/build/rullst-orm/*/out/zz_drain-* target/release/deps/zz_drain-* 2>/dev/null | grep -v '\.d$' | head -1) /tmp/old
cmp /tmp/new /tmp/old && exit 1
docker run -d --name my -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33061:3306 mysql:8.0 >/dev/null
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33062:3306 mariadb:11.8 >/dev/null
sleep 45
one() { if [ $4 = 1 ]; then export DRAIN_MARIA=1; else unset DRAIN_MARIA; fi
  DRAIN_LABEL=$2-$DRAIN_WORKERS DRAIN_URL=mysql://root:root@127.0.0.1:$3/t $1 --nocapture 2>&1 | grep 'RUN\|IDLE\|panicked'; }
export DRAIN_RUNS=1
for DRAIN_WORKERS in 1 2 4; do export DRAIN_WORKERS; for i in $(seq 12); do
 for b in $([ $((i%2)) = 0 ] && echo new old || echo old new); do one /tmp/$b $b-mysql 33061 0; one /tmp/$b $b-maria 33062 1; done; done; done
