set -e
git worktree add -q --detach /tmp/cand ac882187a
cp rullst-capital/examples/zz_load.rs /tmp/cand/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_load"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | tail -40
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | tail -40)
docker run -q -d --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 15432:5432 postgres:17 >/dev/null
sleep 40
set +e
export URL=postgres://postgres@127.0.0.1:15432/load KIND=postgres SECONDS=6
sql() { docker exec db $(docker exec db sh -c 'command -v mariadb || command -v mysql') -h127.0.0.1 -uroot -e "$1"; }
for p in 16 5 1; do for m in plain cancel kill; do for w in quota webhook; do for v in 1 2; do
[ $v = 1 ] && echo "#### BRANCH" || echo "#### CANDIDATE"
POOLS=$p MODES=$m WHAT=$w timeout -s KILL 60 /tmp/t$v/debug/examples/zz_load 2>&1 || echo "  exit $? ($m $w pool $p)"
done; done; done; done
if [ pg != pg ]; then
echo "######## innodb_lock_wait_timeout=1 with a blocker"; sql "SET GLOBAL innodb_lock_wait_timeout=1"
for v in 1 2; do POOLS=16 MODES=lockwait WHAT=quota timeout -s KILL 90 /tmp/t$v/debug/examples/zz_load 2>&1 || echo "  exit $?"; done
sql "SET GLOBAL innodb_lock_wait_timeout=50"
echo "######## SERIALIZABLE"; sql "SET GLOBAL transaction_isolation='SERIALIZABLE'" || sql "SET GLOBAL tx_isolation='SERIALIZABLE'"
for v in 1 2; do POOLS=16 MODES=plain,cancel WHAT=quota,webhook timeout -s KILL 120 /tmp/t$v/debug/examples/zz_load 2>&1 || echo "  exit $?"; done
echo "######## 64 callers, 64 connections"; sql "SET GLOBAL transaction_isolation='REPEATABLE-READ'" || sql "SET GLOBAL tx_isolation='REPEATABLE-READ'"
for v in 1 2; do WORKERS=64 POOLS=64 MODES=plain WHAT=quota,webhook timeout -s KILL 120 /tmp/t$v/debug/examples/zz_load 2>&1 || echo "  exit $?"; done
fi
