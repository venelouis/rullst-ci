set -e
cargo build -q -p rullst-connect --features postgres,mysql --example zz_bound 2>&1 | tail -30
docker run -d --name m118 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 33118:3306 mariadb:11.8 >/dev/null
docker run -d --name my84 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load -p 33084:3306 mysql:8.4 >/dev/null
docker run -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 54320:5432 postgres:17 >/dev/null
sleep 40
set +e
timeout 900 target/debug/examples/zz_bound postgres=postgres://postgres@127.0.0.1:54320/load mariadb-11.8=mysql://root@127.0.0.1:33118/load mysql-8.4=mysql://root@127.0.0.1:33084/load 2>&1
