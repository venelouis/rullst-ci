docker run -d --name my -p 3306:3306 -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=t mysql:8.4 >/dev/null 2>&1
docker run -d --name ma -p 3307:3306 -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t mariadb:11.4 >/dev/null 2>&1
cargo fetch --locked >/dev/null 2>&1
cargo test -p rullst-orm --features strict-mysql --test rv_enum --no-run 2>&1 | tail -2; sleep 20
RV_INDEX=1 RV_URL=mysql://root:p@127.0.0.1:3306/t cargo test -q -p rullst-orm --features strict-mysql --test rv_enum -- --nocapture 2>&1 | grep -E "RESULT|panicked|result"
RV_URL=mysql://root:p@127.0.0.1:3307/t cargo test -q -p rullst-orm --features strict-mysql --test rv_enum -- --nocapture 2>&1 | grep -E "RESULT|panicked|result"
docker exec my mysql -uroot -pp t -e "show create table chat_messages\G" 2>/dev/null
cargo test -p cargo-rullst --test chat_scaffold_cli 2>&1 | tail -12 | cut -c1-600
