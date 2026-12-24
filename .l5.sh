set -e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
F="-p rullst-capital --features quota-sql,webhook-sql,axum"
git worktree add -q --detach /tmp/old HEAD~1; mkdir -p /tmp/old/rullst-capital/examples; cp rullst-capital/examples/zz_*.rs /tmp/old/rullst-capital/examples/; cp rullst-capital/tests/quota_sql_sqlite.rs /tmp/old/rullst-capital/tests/
CARGO_TARGET_DIR=/tmp/t1 cargo build -q $F --examples 2>&1 | tail -60
(cd /tmp/old && CARGO_TARGET_DIR=/tmp/t2 cargo build -q $F --examples 2>&1 | tail -40)
set +e
echo "== tests now"; CARGO_TARGET_DIR=/tmp/t1 cargo test $F 2>&1 | grep -E "^error|FAILED|panicked|test result" | grep -v " 0 passed"
echo "== tests on the previous commit"; (cd /tmp/old && CARGO_TARGET_DIR=/tmp/t2 cargo test $F --test quota_sql_sqlite 2>&1 | grep -E "^test |panicked|left|right|test result" -A1)
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); X=; [ $i = 3 ] && X=--mysqlx=0; docker run -q -d --network host --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $image --port=330$i --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null; done
sleep 50
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); export URL=mysql://root@127.0.0.1:330$i/load
for v in 1 2; do echo "######## $image KILL QUERY $([ $v = 1 ] && echo NOW || echo PREVIOUS)"
KILL=query ROUNDS=60 timeout -k 5 420 /tmp/t$v/debug/examples/zz_orphan 2>&1 | cut -c1-200 | grep -E 'WRONG|STUCK|rounds [0-9]' | sort | uniq -c | sort -rn | head -12; done
echo "######## $image kill load"; for r in 1 2 3; do KIND=mysql SECS=8 POOLS=16,5 MODES=kill WHAT=quota timeout -k 5 200 /tmp/t1/debug/examples/zz_load 2>&1 | cut -c1-260 | grep -E "totals|panicked|used"; done
done
