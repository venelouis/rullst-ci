set -e
git worktree add -q --detach /tmp/cand ac882187; for f in rullst-ai/examples/zz_ai.rs rullst-connect/examples/zz_consume.rs rullst-orm/examples/zz_outbox.rs; do mkdir -p /tmp/cand/$(dirname $f); cp $f /tmp/cand/$f; done
b() { cargo build -q -p rullst-ai --features sql-memory --example zz_ai 2>&1 | tail -40; cargo build -q -p rullst-connect --features mysql --example zz_consume 2>&1 | tail -40; cargo build -q -p rullst-orm --features drivers-all --example zz_outbox 2>&1 | tail -40; }
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
export CARGO_TARGET_DIR=/tmp/t1; b; cd /tmp/cand; export CARGO_TARGET_DIR=/tmp/t2; b; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); c=$([ $i = 3 ] && echo mysql || echo mariadb)
sql() { docker exec db$i $c -h127.0.0.1 -uroot -e "$1" 2>&1 | grep -v Warn; }
sql "CREATE USER app@'%' IDENTIFIED BY 'app'; GRANT ALL ON *.* TO app@'%'"
export URL=mysql://app:app@127.0.0.1:1330$i/load SAFE_URL=mysql://root@127.0.0.1:1330$i/load
for r in 1 2; do echo "#### $image chat memory, candidate, run $r"; PART=kill timeout -k 5 90 /tmp/t2/debug/examples/zz_ai 2>&1 || echo "exit $?"
echo "#### $image challenge, candidate, run $r"; timeout -k 5 90 /tmp/t2/debug/examples/zz_consume 2>&1 || echo "exit $?"; done
echo "#### $image outbox, candidate"; timeout -k 5 240 /tmp/t2/debug/examples/zz_outbox 2>&1 || echo "exit $?"; sql 'DROP TABLE `load`.rullst_outbox' | grep -v syntax
for v in 1 2; do echo "#### $image cancelled chat memory calls, $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; PART=cancel timeout -k 5 120 /tmp/t$v/debug/examples/zz_ai 2>&1 || echo "exit $?"; done; done
