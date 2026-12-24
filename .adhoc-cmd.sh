set -e
i=0; for image in mariadb:11.8 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
git worktree add -q --detach /tmp/cand ac882187a; cp rullst-capital/examples/zz_load.rs rullst-capital/examples/zz_orphan.rs /tmp/cand/rullst-capital/examples/
export F="-q -p rullst-capital --features quota-sql,webhook-sql,axum"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F --example zz_leak --example zz_load --example zz_orphan 2>&1 | tail -60
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F --example zz_load --example zz_orphan 2>&1 | tail -60)
set +e
i=0; for image in mariadb:11.8 mysql:8.4; do i=$((i+1)); c=$([ $i = 2 ] && echo mysql || echo mariadb)
docker exec db$i $c -h127.0.0.1 -uroot -e "CREATE USER app@'%' IDENTIFIED BY 'app'; GRANT ALL ON *.* TO app@'%'; SET GLOBAL max_connections=600" 2>&1 | grep -v Warn
export URL=mysql://app:app@127.0.0.1:1330$i/load SAFE_URL=mysql://root@127.0.0.1:1330$i/load KIND=mysql SECS=10 HOOK=1 POOLS=5
echo "#### $image isolation level after a refused begin: BRANCH"; timeout -k 5 100 /tmp/t1/debug/examples/zz_leak 2>&1 || echo "exit $?"
for m in cancel kill; do for w in quota webhook; do for r in 1 2; do for v in 1 2; do echo "#### $image $m $w run $r, $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"
MODES=$m WHAT=$w timeout -s KILL 100 /tmp/t$v/debug/examples/zz_load 2>&1 | cut -c1-600 || echo "exit $?"; [ ${PIPESTATUS[0]} = 0 ] || echo "  HUNG or failed"; done; done; done; done
for r in 1 2; do for v in 1 2; do echo "#### $image KILL QUERY only, webhook run $r, $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; KILLQ=1 MODES=kill WHAT=webhook SECS=20 timeout -s KILL 100 /tmp/t$v/debug/examples/zz_load 2>&1 | cut -c1-600; done; done
for v in 1 2; do for k in query mix; do echo "#### $image quota history, KILL $k, $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; KILL=$k ROUNDS=25 timeout -k 5 300 /tmp/t$v/debug/examples/zz_orphan 2>&1 | cut -c1-200 | tail -40; done; done; done
