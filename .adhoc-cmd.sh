set -e
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_load 2>&1 | tail -40
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 --log-bin --binlog-format=STATEMENT --server-id=1 >/dev/null
docker run -q -d --name db2 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 13302:3306 mysql:8.4 --binlog-format=STATEMENT >/dev/null
docker run -q -d --name db3 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13303:3306 mariadb:11.8 --transaction-isolation=READ-COMMITTED >/dev/null
sleep 45; set +e
for i in 1 2 3; do echo "#### server $i"; docker exec db$i $([ $i = 2 ] && echo mysql || echo mariadb) -h127.0.0.1 -uroot -e "SELECT VERSION(), @@global.binlog_format, @@global.log_bin, @@global.transaction_isolation" 2>&1 | tail -1
URL=mysql://root@127.0.0.1:1330$i/load KIND=mysql SECS=8 POOLS=16,5 MODES=plain,kill WHAT=quota,webhook timeout -k 5 200 /tmp/t1/debug/examples/zz_load 2>&1 || echo "exit $?"; done
