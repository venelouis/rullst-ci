set -e
git worktree add -q --detach /tmp/cand ac882187; mkdir -p /tmp/cand/rullst-ai/examples; cp rullst-ai/examples/zz_pools.rs /tmp/cand/rullst-ai/examples/
i=0; for image in mariadb:11.8 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-ai --features sql-memory --example zz_pools 2>&1 | tail -40; (cd /tmp/cand; CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-ai --features sql-memory --example zz_pools 2>&1 | tail -40)
sleep 10; set +e
i=0; for image in mariadb:11.8 mysql:8.4; do i=$((i+1)); for m in 15000 60000; do for v in 1 2; do echo "#### $image $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; URL=mysql://root@127.0.0.1:1330$i/load MAX_US=$m timeout -k 5 600 /tmp/t$v/debug/examples/zz_pools 2>&1 || echo "exit $?"; done; done; done
