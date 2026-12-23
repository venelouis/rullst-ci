set +e
cd final-probe
docker run -d --name pg -e POSTGRES_PASSWORD=p -p 5433:5432 postgres:18 >/dev/null 2>&1
docker run -d --name my -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=t -p 3307:3306 mysql:8.4 >/dev/null 2>&1
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t -p 3308:3306 mariadb:11.8 >/dev/null 2>&1
export REDIS_PW=0123456789abcdef0123456789abcdef
docker run -d --name rd -p 6390:6379 redis:7.4-alpine redis-server --requirepass $REDIS_PW --appendonly yes --appendfsync always --maxmemory 256mb --maxmemory-policy noeviction >/dev/null 2>&1
export PG=postgres://postgres:p@127.0.0.1:5433/postgres PGP=postgres://postgres:p@127.0.0.1:5433/prv MY=mysql://root:p@127.0.0.1:3307/t MARIA=mysql://root:p@127.0.0.1:3308/t REDIS=redis://127.0.0.1:6390
for v in 13.0.0 13.1.0-rc.1; do
  sed "s/OLDV/$v/" Cargo.toml.in > Cargo.toml; rm -f Cargo.lock
  for t in servers drain drop; do cargo test --no-run --test $t > /tmp/b 2>&1 || { echo "BUILD $t"; grep -aE "^error" -A9 /tmp/b | head -70; bad=1; }; done; [ -z "$bad" ] || exit 0
  docker exec pg psql -U postgres -qc 'create database prv' >/dev/null 2>&1
  echo "######## old side = $v"
  run() { timeout 900 cargo test --test "$@" -- --nocapture > /tmp/p 2>&1; echo "== $* exit $?"; grep -aE '^MIX|panicked|^test ' -A1 /tmp/p | grep -av '^--\|^$\|note: run\|^running' | cut -c1-900 | uniq; }
  run servers capital; run servers privacy; run servers redis; run drain
  for u in "$PG" "$MY" "$MARIA"; do export ORM_URL=$u; echo "---- ${u%%:*} ${u##*:}"; run servers outbox; done
  docker exec pg psql -U postgres -qc 'drop schema public cascade; create schema public' >/dev/null
  for d in my ma; do docker exec $d sh -c '(command -v mysql >/dev/null && mysql -uroot -pp -e "drop database t; create database t") || mariadb -uroot -pp -e "drop database t; create database t"' 2>/dev/null; done
done
for u in "$PG" "$MY" "$MARIA"; do for POOL in 1 3; do export POOL ORM_URL=$u; echo "---- ${u%%:*} ${u##*:}"; run drop; done; done
true
