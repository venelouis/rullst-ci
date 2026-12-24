set -e
export CARGO_PROFILE_DEV_DEBUG=0
cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --examples 2>&1 | tail -60
E=$PWD/target/debug/examples
sudo sysctl -w net.ipv4.ip_local_port_range="10000 65000" net.ipv4.tcp_tw_reuse=1 >/dev/null
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); X=; [ $i = 3 ] && X=--mysqlx=0; docker run -q -d --network host --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $image --port=330$i --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null; done
sleep 50; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); export URL=mysql://root@127.0.0.1:330$i/load
echo "######## $image cancel (Capital's own connect pools)"
for r in 1 2 3; do WAYS=store timeout -k 5 200 $E/zz_cancel 2>&1 | cut -c1-260; done
echo "######## $image KILL QUERY, begin and release"
for r in 1 2; do KILL=query ROUNDS=40 timeout -k 5 420 $E/zz_orphan 2>&1 | cut -c1-260 | grep -vE '^      ' | tail -12; done
echo "######## $image load"
KIND=mysql SECS=8 POOLS=16,5 MODES=plain,cancel,kill WHAT=quota,webhook timeout -k 5 400 $E/zz_load 2>&1 | cut -c1-300
done
