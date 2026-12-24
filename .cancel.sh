set -e
export CARGO_PROFILE_DEV_DEBUG=0
cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_cancel 2>&1 | tail -40
set +e
sudo sysctl -w net.ipv4.ip_local_port_range="10000 65000" net.ipv4.tcp_tw_reuse=1 net.ipv4.tcp_max_tw_buckets=20000 >/dev/null
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); X=; [ $i = 3 ] && X=--mysqlx=0; docker run -q -d --network host --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $image --port=330$i --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null; done
sleep 50
one() { image=$1; export URL=mysql://root@127.0.0.1:330$2/load
for us in 3000 12000; do export MAX_US=$us; echo "#### $image, callers stop after 0 to $us us"
for r in 1 2; do for w in any-select any-tx begin store; do ORM=1 WAYS=$w timeout -k 5 150 target/debug/examples/zz_cancel 2>&1 | cut -c1-260; done; done
[ $us = 3000 ] && { WAYS=any-tx,store timeout -k 5 200 target/debug/examples/zz_cancel 2>&1 | cut -c1-260; ss -s | head -2; }; done; }
one mariadb:11.8 1; one mariadb:11.4 2; one mysql:8.4 3
