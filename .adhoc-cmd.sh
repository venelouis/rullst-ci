set -e
cargo build -q -p rullst-connect --features postgres,mysql --example zz_bound 2>&1 | tail -30
docker run -q -d --name m118 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13318:3306 mariadb:11.8 >/dev/null
docker run -q -d --name my84 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 13384:3306 mysql:8.4 >/dev/null
docker run -q -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 15432:5432 postgres:17 >/dev/null
sleep 40
set +e
timeout 900 target/debug/examples/zz_bound postgres=postgres://postgres@127.0.0.1:15432/load mariadb-11.8=mysql://root@127.0.0.1:13318/load mysql-8.4=mysql://root@127.0.0.1:13384/load 2>&1
