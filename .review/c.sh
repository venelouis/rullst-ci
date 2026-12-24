docker run -d --name pg -p 5432:5432 -e POSTGRES_PASSWORD=p -e POSTGRES_DB=chat postgres:18 >/dev/null 2>&1
docker run -d --name my -p 3306:3306 -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=chat mysql:8.4 >/dev/null 2>&1
docker run -d --name ma -p 3307:3306 -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=chat mariadb:11.4 >/dev/null 2>&1
cargo fetch --locked >/dev/null 2>&1; sleep 30
export RULLST_CHAT_POSTGRES_URL=postgres://postgres:p@127.0.0.1:5432/chat RULLST_CHAT_MYSQL_URL=mysql://root:p@127.0.0.1:3306/chat RULLST_CHAT_MARIADB_URL=mysql://root:p@127.0.0.1:3307/chat
cargo test -p cargo-rullst --test chat_scaffold_cli -- --ignored 2>&1 | grep -E "^test |test result|panicked|^error" | cut -c1-500
docker exec my mysql -uroot -pp chat -Ne "show index from chat_messages; select count(*) from chat_messages" 2>/dev/null; docker exec ma mariadb -uroot -pp chat -Ne "show index from chat_messages; select count(*) from chat_messages"
RULLST_REQUIRE_TESTCONTAINERS=true cargo test -p rullst-orm --features drivers-all --test matrix_postgres --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot -- --test-threads=1 2>&1 | grep -E "^test |test result|panicked|^error"
