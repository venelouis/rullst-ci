set -e
export CARGO_PROFILE_DEV_DEBUG=0
cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_cancel 2>&1 | tail -40
set +e
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); docker run -q -d --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 1330$i:3306 $image --max-connections=1000 --max-connect-errors=100000000 >/dev/null; done
sleep 45
one() { image=$1; export URL=mysql://root@127.0.0.1:1330$2/load
for us in 12000 3000; do export MAX_US=$us; echo "#### $image, callers stop after 0 to $us us"
for r in 1 2; do for w in any-select any-tx begin store; do ORM=1 WAYS=$w RUST_LOG=off timeout -k 5 150 target/debug/examples/zz_cancel 2>&1 | cut -c1-260 || true; [ ${PIPESTATUS[0]} = 0 ] || echo "   $w exit"; done; done
WAYS=any-tx,store timeout -k 5 200 target/debug/examples/zz_cancel 2>&1 | cut -c1-260; done; }
one mariadb:11.8 1; one mariadb:11.4 2; one mysql:8.4 3
docker logs db3 2>&1 | tail -5
