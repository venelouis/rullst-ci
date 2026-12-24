set -e
git worktree add -q --detach /tmp/cand ac882187a; cp rullst-capital/examples/zz_orphan.rs /tmp/cand/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql --example zz_orphan"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | tail -40
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | tail -40)
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 13301:3306 mariadb:11.8 --log-bin --binlog-format=STATEMENT --server-id=1 >/dev/null
sleep 40; set +e; export URL=mysql://root@127.0.0.1:13301/load
for k in mix query conn; do for v in 1 2; do echo "#### stmt  $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; KILL=$k ROUNDS=30 timeout -k 5 400 /tmp/t$v/debug/examples/zz_orphan 2>&1 | cut -c1-220 | tail -80; done; done
