set -e
git worktree add -q --detach /tmp/fix 3ac7363f6; cp rullst-capital/examples/zz_orphan.rs rullst-capital/examples/zz_load.rs /tmp/fix/rullst-capital/examples/; P=$PWD
cd /tmp/fix; git apply $P/zz-review/begin.patch; export CARGO_TARGET_DIR=/tmp/t3
cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --examples 2>&1 | tail -60
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 >/dev/null
sleep 35; set +e; export URL=mysql://root@127.0.0.1:13301/load
for i in 1 2 3; do echo "#### patched run $i"; KILL=query ROUNDS=40 timeout -k 5 420 /tmp/t3/debug/examples/zz_orphan 2>&1 | cut -c1-300 | grep -vE '^      ' ; done
KIND=mysql SECS=8 POOLS=16,5 MODES=plain,kill WHAT=quota,webhook timeout -k 5 200 /tmp/t3/debug/examples/zz_load 2>&1 | cut -c1-300
cargo test -p rullst-capital --all-features sql 2>&1 | grep -E 'test result|FAILED|panicked|^error' | grep -v ' 0 passed'
cargo clippy -q -p rullst-orm -p rullst-capital -p rullst-nexus -p rullst-studio --all-features 2>&1 | tail -20
