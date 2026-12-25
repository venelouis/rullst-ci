set -e
docker run -q -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 15432:5432 postgres:17 >/dev/null
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 >/dev/null
docker run -q -d --name db2 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 13302:3306 mysql:8.4 >/dev/null
git worktree add -q --detach /tmp/old 34ca401c1; cp rullst-capital/examples/zz_pgclaim.rs /tmp/old/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql --example zz_pgclaim"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F; (cd /tmp/old; CARGO_TARGET_DIR=/tmp/t2 cargo build $F)
set +e
for u in postgres://postgres@127.0.0.1:15432/load mysql://root@127.0.0.1:13301/load mysql://root@127.0.0.1:13302/load sqlite:/tmp/q.db?mode=rwc; do for v in 2 1; do echo "#### $u $(echo a59e990bc 34ca401c1 | cut -d' ' -f$v)"; URL=$u /tmp/t$v/debug/examples/zz_pgclaim 2>&1; done; done
CARGO_TARGET_DIR=/tmp/t1 cargo test -p rullst-capital --features quota-sql,webhook-sql --lib --test quota_sql_sqlite 2>&1 | grep -E 'test result|FAILED|panicked|^error'
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
python3 zz-review/drive.py /tmp/t1/debug/examples/zz_restore /tmp/shim.so /tmp/work1 kill,fail_eio,fail_full,cancel,hook_die,hook_stay /tmp/res1.json 2>&1 | cut -c1-250 > /tmp/o; grep -v 'SAME-BYTES\|naive NEW' /tmp/o | head -60
python3 zz-review/window.py /tmp/res1.json
python3 zz-review/extra.py /tmp/t1/debug/examples/zz_restore /tmp/xwork1 2>&1 | cut -c1-300 | grep running
CARGO_TARGET_DIR=/tmp/t1 cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error'
