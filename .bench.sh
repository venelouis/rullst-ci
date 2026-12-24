set -e
docker run -q -d --rm --name b-pg -e POSTGRES_HOST_AUTH_METHOD=trust -p 127.0.0.1:15432:5432 postgres:17-alpine
docker run -q -d --rm --name b-my -e MYSQL_ALLOW_EMPTY_PASSWORD=yes -e MYSQL_DATABASE=t -p 127.0.0.1:13306:3306 mysql:8.4
docker run -q -d --rm --name b-ma -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=yes -e MARIADB_DATABASE=t -p 127.0.0.1:13307:3306 mariadb:11.8
docker run -q -d --rm --name b-mb -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=yes -e MARIADB_DATABASE=t -p 127.0.0.1:13308:3306 mariadb:11.4
docker run -q -d --rm --name b-mys -e MYSQL_ALLOW_EMPTY_PASSWORD=yes -e MYSQL_DATABASE=t -p 127.0.0.1:13309:3306 mysql:8.4 --binlog-format=STATEMENT
docker run -q -d --rm --name b-mas -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=yes -e MARIADB_DATABASE=t -p 127.0.0.1:13310:3306 mariadb:11.8 --log-bin --binlog-format=STATEMENT --server-id=1
export PG=postgres://postgres@127.0.0.1:15432/postgres MY84=mysql://root@127.0.0.1:13306/t MA118=mysql://root@127.0.0.1:13307/t MA114=mysql://root@127.0.0.1:13308/t MYS=mysql://root@127.0.0.1:13309/t MAS=mysql://root@127.0.0.1:13310/t
cargo test -p rullst-connect --no-default-features --features postgres,mysql --test challenge_bench_tmp --no-run 2>&1 | tail -3
sleep 20
echo "== after"; cargo test -p rullst-connect --no-default-features --features postgres,mysql --test challenge_bench_tmp -- --ignored --nocapture 2>&1 | grep -E "BENCH|panick|result"
echo "== contract after"; python3 .github/check-connect-sql.py 2>&1 | grep -vE "Compiling|Download|Pull|Waiting|Verif" | tail -n 30
cargo test -p rullst-connect --all-features --lib challenge 2>&1 | tail -n 40
for f in mysql postgres sqlite mod; do git show HEAD~1:rullst-connect/src/challenge/sql/$f.rs > rullst-connect/src/challenge/sql/$f.rs; done
echo "== contract before"; python3 .github/check-connect-sql.py 2>&1 | grep -vE "Compiling|Download|Pull|Waiting|Verif" | tail -n 40
