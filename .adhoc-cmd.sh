set -e
docker run -q -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 15432:5432 postgres:17 >/dev/null
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 >/dev/null
cargo build -q -p rullst-capital --features quota-sql --example zz_pgclaim; set +e
for u in postgres://postgres@127.0.0.1:15432/load mysql://root@127.0.0.1:13301/load sqlite:/tmp/q.db?mode=rwc; do echo "#### ${u%%:*} patched"; URL=$u target/debug/examples/zz_pgclaim 2>&1; done
cargo test -p rullst-capital --features quota-sql,webhook-sql --lib --test quota_sql_sqlite 2>&1 | grep -E 'test result|FAILED|panicked|^error'
