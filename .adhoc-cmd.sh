set -e
cargo build -q -p rullst-ai --features sql-memory --example zz_ai 2>&1 | tail -40; cargo build -q -p rullst-connect --features mysql --example zz_consume 2>&1 | tail -40
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image >/dev/null; done; sleep 25; set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); c=$([ $i = 3 ] && echo mysql || echo mariadb)
docker exec db$i $c -h127.0.0.1 -uroot -e "CREATE USER app@'%' IDENTIFIED BY 'app'; GRANT ALL ON *.* TO app@'%'" 2>&1 | grep -v Warn
export URL=mysql://app:app@127.0.0.1:1330$i/load SAFE_URL=mysql://root@127.0.0.1:1330$i/load
for r in 1 2 3; do echo "#### $image chat memory, run $r"; PART=kill timeout -k 5 90 target/debug/examples/zz_ai 2>&1 || echo "exit $?"
echo "#### $image challenge, run $r"; timeout -k 5 90 target/debug/examples/zz_consume 2>&1 || echo "exit $?"; done; done
