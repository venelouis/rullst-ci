set -e
git worktree add -q --detach /tmp/cand ac882187a
cp rullst-capital/examples/zz_load.rs /tmp/cand/rullst-capital/examples/
F="-q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_load"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | tail -40
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | tail -40)
B1=/tmp/t1/debug/examples/zz_load; B2=/tmp/t2/debug/examples/zz_load
rm -f /tmp/l.db*; URL="sqlite:/tmp/l.db?mode=rwc" KIND=sqlite POOLS=5 MODES=plain WORKERS=4 SECONDS=2 WHAT=webhook $B1
docker run -d --name m118 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 33118:3306 mariadb:11.8 --max-connections=300 >/dev/null
docker run -d --name m114 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 33114:3306 mariadb:11.4 --max-connections=300 >/dev/null
docker run -d --name my84 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 33084:3306 mysql:8.4 --max-connections=300 >/dev/null
docker run -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 54320:5432 postgres:17 >/dev/null
sleep 45
for c in m118 m114; do for i in $(seq 60); do docker exec $c mariadb -h127.0.0.1 -uroot -e 'select version(), @@innodb_lock_wait_timeout, @@transaction_isolation' load 2>/dev/null && break; sleep 2; done; done
for i in $(seq 60); do docker exec my84 mysql -h127.0.0.1 -uroot -e 'select version(), @@transaction_isolation' load 2>/dev/null && break; sleep 2; done
set +e
U118=mysql://root@127.0.0.1:33118/load U114=mysql://root@127.0.0.1:33114/load U84=mysql://root@127.0.0.1:33084/load
for v in 1 2; do B=$([ $v = 1 ] && echo $B1 || echo $B2); N=$([ $v = 1 ] && echo BRANCH || echo CANDIDATE)
for s in "MariaDB-11.8 $U118" "MariaDB-11.4 $U114" "MySQL-8.4 $U84"; do set -- $s
echo "######## $N $1"; URL=$2 KIND=mysql timeout 900 $B 2>&1
done; done
echo "######## BRANCH postgres"; URL=postgres://postgres@127.0.0.1:54320/load KIND=postgres POOLS=16,1 $B1 2>&1
echo "######## CANDIDATE postgres"; URL=postgres://postgres@127.0.0.1:54320/load KIND=postgres POOLS=16 $B2 2>&1
for v in 1 2; do B=$([ $v = 1 ] && echo $B1 || echo $B2); rm -f /tmp/l.db*; echo "######## sqlite $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; URL="sqlite:/tmp/l.db?mode=rwc" KIND=sqlite POOLS=5 MODES=plain,cancel WORKERS=16 $B 2>&1; done
