set -e
i=0; for image in mariadb:11.8 mariadb:11.4 mariadb:10.11 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-capital --features quota-sql --example zz_stopped 2>&1 | tail -40
sleep 10; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mariadb:10.11 mysql:8.4; do i=$((i+1)); echo "#### $image"; [ $i != 4 ] && export MARIA=1 || unset MARIA; URL=mysql://root@127.0.0.1:1330$i/load timeout -k 5 200 /tmp/t1/debug/examples/zz_stopped 2>&1 || echo "exit $?"; done
