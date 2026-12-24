set -e
F="-q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_cancel"
git worktree add -q --detach /tmp/cand ac882187a; cp rullst-capital/examples/zz_cancel.rs /tmp/cand/rullst-capital/examples/
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | tail -40
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | tail -40)
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
sleep 45; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); export URL=mysql://root@127.0.0.1:1330$i/load
for us in 12000 3000; do export MAX_US=$us
echo "#### $image, callers stop after 0 to $us us: BRANCH"; WAYS=native-select,native-tx,any-select,any-tx,begin,store,spawned timeout -k 5 300 /tmp/t1/debug/examples/zz_cancel 2>&1 || echo "exit $?"
echo "#### $image, $us us: CANDIDATE"; WAYS=store,spawned timeout -k 5 120 /tmp/t2/debug/examples/zz_cancel 2>&1 || echo "exit $?"
done; done
