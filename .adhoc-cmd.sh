set -e
i=0; for image in mariadb:11.8 mysql:8.4 mariadb:11.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
git worktree add -q --detach /tmp/cand ac882187; cp rullst-capital/examples/zz_load.rs /tmp/cand/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql,webhook-sql,axum"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F --example zz_stage --example zz_load 2>&1 | tail -60; (cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F --example zz_load 2>&1 | tail -60)
set +e
for i in 1 3 2; do echo "#### stage, db$i"; URL=mysql://root@127.0.0.1:1330$i/load timeout -k 5 90 /tmp/t1/debug/examples/zz_stage 2>&1 || echo "exit $?"; done
for i in 1 2; do export URL=mysql://root@127.0.0.1:1330$i/load KIND=mysql SECS=10 HOOK=1 POOLS=5 MODES=kill WHAT=webhook
for q in "" 1; do for r in 1 2 3 4 5 6; do for v in 1 2; do echo "db$i $([ -n "$q" ] && echo KILLQ || echo MIX) $([ $v = 1 ] && echo BRANCH || echo CANDIDATE) $(if [ -n "$q" ]; then export KILLQ=1; fi; timeout -s KILL 60 /tmp/t$v/debug/examples/zz_load 2>&1 | grep -E 'LOST|events' | tr '\n' ' ' | sed -E 's/webhook kill pool 5 workers 32: //; s/claims not.*//' | cut -c1-330)"; done; done; done; done
