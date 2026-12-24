docker run -d --name pg -p 5432:5432 -e POSTGRES_PASSWORD=p postgres:18 >/dev/null 2>&1
docker run -d --name my -p 3306:3306 -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=t mysql:8.4 >/dev/null 2>&1
docker run -d --name ma -p 3307:3306 -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t mariadb:11.4 >/dev/null 2>&1
cargo fetch --locked >/dev/null 2>&1; sleep 30
docker exec pg psql -qU postgres -c 'create database chat' -c 'create database guide'
for d in chat guide; do docker exec my mysql -uroot -pp -e "create database $d" 2>/dev/null; docker exec ma mariadb -uroot -pp -e "create database $d"; done
export RULLST_CHAT_POSTGRES_URL=postgres://postgres:p@127.0.0.1:5432/chat RULLST_CHAT_MYSQL_URL=mysql://root:p@127.0.0.1:3306/chat RULLST_CHAT_MARIADB_URL=mysql://root:p@127.0.0.1:3307/chat
cargo test -p cargo-rullst --test chat_scaffold_cli -- --include-ignored 2>&1 | grep -E "^test |test result|panicked|error" | cut -c1-500
RV_URL=postgres://postgres:p@127.0.0.1:5432/guide cargo test -q -p rullst-orm --features strict-postgres --test rv_guide -- --nocapture 2>&1 | grep -E "GUIDE|panicked|error"
for p in 3306 3307; do RV_URL=mysql://root:p@127.0.0.1:$p/guide cargo test -q -p rullst-orm --features strict-mysql --test rv_guide -- --nocapture 2>&1 | grep -E "GUIDE|panicked|error"; done
RV_URL="sqlite:///tmp/g.db?mode=rwc" cargo test -q -p rullst-orm --features strict-sqlite --test rv_guide -- --nocapture 2>&1 | grep -E "GUIDE|panicked|error"
H="SELECT * FROM chat_messages WHERE session_id=9 ORDER BY id DESC LIMIT 100"; Q="SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10"
echo "== PG"; docker exec -i pg psql -XqU postgres chat <<S
\d chat_messages
TRUNCATE chat_messages;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(n%400),'user',repeat('lorem ipsum ',20),n FROM generate_series(1,400000) n;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9,'user','x',n FROM generate_series(1,150) n; ANALYZE chat_messages;
EXPLAIN (ANALYZE,COSTS OFF) $Q;
EXPLAIN (ANALYZE,COSTS OFF) $H;
S
for c in my:mysql ma:mariadb; do n=${c%%:*}; b=${c##*:}; for d in chat guide; do echo "== $b $d"
docker exec -i $n $b -uroot -pp $d 2>/dev/null <<S
SHOW INDEX FROM chat_messages; DELETE FROM chat_messages;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(a.i*1000+b.i*10)%400,'user',repeat('lorem ipsum ',20),1 FROM (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<399) SELECT i FROM s) a, (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<999) SELECT i FROM s) b;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9,'user','x',1 FROM (WITH RECURSIVE s AS (SELECT 1 i UNION ALL SELECT i+1 FROM s WHERE i<150) SELECT i FROM s) a; ANALYZE TABLE chat_messages;
EXPLAIN $Q;
EXPLAIN $H;
SET @a=NOW(6); SELECT count(*) FROM ($Q) q; SELECT 'system-10 us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
SET @a=NOW(6); SELECT count(*) FROM ($H) q; SELECT 'newest-100 us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
S
done; done
