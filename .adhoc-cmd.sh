set -e
i=0; for image in mariadb:11.8 mysql:8.4 mariadb:11.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_level --example zz_leak 2>&1 | tail -60
set +e
for i in 1 2 3; do for sql in "CREATE USER 'app'@'%' IDENTIFIED BY ''" "GRANT ALL ON *.* TO 'app'@'%'"; do docker exec db$i sh -c "\$(command -v mariadb || command -v mysql) -uroot -e \"$sql\""; done
echo "#### db$i SQLx alone"; URL=mysql://root@127.0.0.1:1330$i/load timeout -k 5 90 /tmp/t1/debug/examples/zz_level 2>&1 || echo "exit $?"
echo "#### db$i branch pool"; SAFE_URL=mysql://root@127.0.0.1:1330$i/load URL=mysql://app@127.0.0.1:1330$i/load timeout -k 5 90 /tmp/t1/debug/examples/zz_leak 2>&1 || echo "exit $?"; done
