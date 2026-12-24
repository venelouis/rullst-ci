docker run -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -p 5432:5432 postgres:18 >/dev/null
docker run -d --name my -e MYSQL_ALLOW_EMPTY_PASSWORD=yes -p 3306:3306 mysql:8.4 >/dev/null
docker run -d --name ma114 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -p 3307:3306 mariadb:11.4 >/dev/null
docker run -d --name ma118 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -p 3308:3306 mariadb:11.8 >/dev/null
cargo fetch --locked
cargo build -p cargo-rullst --quiet
sleep 20
until docker exec pg pg_isready -h 127.0.0.1 -U postgres; do sleep 2; done
until docker exec my mysqladmin ping -h127.0.0.1 --protocol=tcp --silent; do sleep 2; done
for m in ma114 ma118; do until docker exec $m mariadb-admin ping -h127.0.0.1 --protocol=tcp --silent; do sleep 2; done; done
for d in chat1 chat2; do docker exec pg createdb -h 127.0.0.1 -U postgres $d; docker exec my mysql -e "CREATE DATABASE $d"; docker exec ma114 mariadb -e "CREATE DATABASE $d"; docker exec ma118 mariadb -e "CREATE DATABASE $d"; done
RULLST_CHAT_POSTGRES_URL=postgres://postgres@127.0.0.1:5432/chat1 RULLST_CHAT_MYSQL_URL=mysql://root@127.0.0.1:3306/chat1 RULLST_CHAT_MARIADB_URL=mysql://root@127.0.0.1:3307/chat1 cargo test -p cargo-rullst --test chat_scaffold_cli -- --include-ignored 2>&1 | tail -40
