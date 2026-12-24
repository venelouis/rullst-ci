set -e
git worktree add -q --detach /tmp/cand ac882187a; cp rullst-capital/examples/zz_orphan.rs /tmp/cand/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql --example zz_orphan"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | tail -40
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | tail -40)
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 >/dev/null
sleep 35; set +e; export URL=mysql://root@127.0.0.1:13301/load
for i in 1 2 3 4; do echo "#### c run $i $(date -u +%T)"; KILL=query ROUNDS=40 timeout -k 5 420 /tmp/t2/debug/examples/zz_orphan 2>&1 | cut -c1-300 | grep -vE '^      ' ; done
