set -e
export CARGO_PROFILE_DEV_DEBUG=0
cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --examples 2>&1 | tail -60
E=$PWD/target/debug/examples
sudo sysctl -w net.ipv4.ip_local_port_range="10000 65000" net.ipv4.tcp_tw_reuse=1 >/dev/null
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); X=; [ $i = 3 ] && X=--mysqlx=0; docker run -q -d --network host --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $image --port=330$i --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null; done
sleep 50; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); export URL=mysql://root@127.0.0.1:330$i/load
for us in 12000 3000; do echo "######## $image cancel, connect pool, 0 to $us us"
for r in 1 2 3; do OPEN=1 MAX_US=$us WAYS=store,any-tx timeout -k 5 200 $E/zz_cancel 2>&1 | cut -c1-260; done; done
echo "######## $image load"
KIND=mysql SECS=8 POOLS=16,5 MODES=plain,cancel,kill WHAT=quota,webhook timeout -k 5 420 $E/zz_load 2>&1 | cut -c1-300; echo "exit $?"
done
echo "######## sqlite"; rm -f /tmp/l.db*; URL="sqlite:/tmp/l.db?mode=rwc" KIND=sqlite POOLS=5 MODES=plain,cancel WORKERS=16 timeout -k 5 300 $E/zz_load 2>&1 | cut -c1-300
