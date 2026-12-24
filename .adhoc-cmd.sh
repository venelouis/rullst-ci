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
for p in "1 3307" "2 3308"; do set -- $p
RULLST_CHAT_POSTGRES_URL=postgres://postgres@127.0.0.1:5432/chat$1 RULLST_CHAT_MYSQL_URL=mysql://root@127.0.0.1:3306/chat$1 RULLST_CHAT_MARIADB_URL=mysql://root@127.0.0.1:$2/chat$1 cargo test -p cargo-rullst --test chat_scaffold_cli -- --ignored 2>&1 | tail -60
done
cat > my.sql <<'S'
SET SESSION cte_max_recursion_depth=1000000;
S
cat > fill.sql <<'S'
INSERT INTO chat_messages (session_id, role, content, created_at) SELECT 2003, 'system', 'rule', 1 FROM (SELECT 1 a UNION ALL SELECT 2 UNION ALL SELECT 3 UNION ALL SELECT 4 UNION ALL SELECT 5) x, (SELECT 1 b UNION ALL SELECT 2) y;
INSERT INTO chat_messages (session_id, role, content, created_at) VALUES (2002, 'system', 'rule', 1);
S
gen() { echo "INSERT INTO chat_messages (session_id, role, content, created_at) WITH RECURSIVE s(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM s WHERE n < $1) SELECT $2, 'user', 'some words of a message', 1 FROM s;"; }
{ gen 400000 "3000 + n % 1000"; for s in 2001 2002 2003; do gen 150 $s; done; gen 100000 "4000 + n % 1000"; } > many.sql
queries() { for s in 2001 2002 2003; do for f in "" " AND role = 'system'"; do l=10; [ -n "$f" ] || l=100; echo "$1 SELECT * FROM chat_messages WHERE session_id = $s$f ORDER BY id DESC LIMIT $l;"; done; done; }
echo "=== PG"; P="docker exec -i pg psql -h 127.0.0.1 -U postgres chat1 -q"; cat fill.sql many.sql | $P; echo "ANALYZE;" | $P; queries "EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF)" | $P | grep -E "Scan|Execution"
echo "=== MYSQL"; M="docker exec -i my mysql chat1 -t"; cat my.sql fill.sql many.sql | $M; echo "ANALYZE TABLE chat_messages;" | $M >/dev/null; queries "EXPLAIN" | $M | grep chat_messages; queries "EXPLAIN ANALYZE" | $M | grep -E "scan|lookup"
for m in ma114 ma118; do d=chat1; [ $m = ma118 ] && d=chat2; echo "=== $m"; A="docker exec -i $m mariadb $d -t"; { echo "SET SESSION max_recursive_iterations=1000000;"; cat fill.sql many.sql; } | $A; echo "ANALYZE TABLE chat_messages;" | $A > /dev/null; queries "ANALYZE" | $A | grep chat_messages; done
echo "=== SQLITE"; python3 - <<'S'
import sqlite3,time
c=sqlite3.connect(':memory:'); c.execute("CREATE TABLE chat_messages (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id INTEGER NOT NULL, role TEXT NOT NULL CHECK(role IN ('system','user','assistant')), content TEXT NOT NULL, created_at BIGINT NOT NULL)")
c.execute("CREATE INDEX chat_messages_session_id_id_index ON chat_messages (session_id, id)")
c.executescript(open('fill.sql').read()+open('many.sql').read())
for analyzed in (0,1):
    if analyzed: c.execute('ANALYZE')
    for s in (2001,2002,2003):
        for f,l in (('',100),(" AND role = 'system'",10)):
            q=f"SELECT * FROM chat_messages WHERE session_id = {s}{f} ORDER BY id DESC LIMIT {l}"
            p=c.execute('EXPLAIN QUERY PLAN '+q).fetchall(); t=time.time(); n=len(c.execute(q).fetchall()); print(sqlite3.sqlite_version,analyzed,s,f,n,p[0][3],round((time.time()-t)*1000,2),'ms')
S
