set -u
docker run -d --name pg -e POSTGRES_PASSWORD=p pgvector/pgvector:pg18 >/dev/null
docker run -d --name my -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=t mysql:8.4 >/dev/null
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t mariadb:11.4 >/dev/null
sleep 45
# 400k rows in 401 sessions; session 7 is long and has no system row, session 8 has one old system row.
# session 9 is the small active one: 150 recent rows at the end.
P="docker exec -i pg psql -U postgres -X"
$P <<'S'
CREATE TABLE chat_messages (id SERIAL PRIMARY KEY, session_id INTEGER NOT NULL, role VARCHAR(255) NOT NULL CHECK (role IN ('system','user','assistant')), content TEXT NOT NULL, created_at BIGINT NOT NULL);
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(n%400), CASE WHEN n%2=0 THEN 'user' ELSE 'assistant' END, repeat('lorem ipsum ',20), n FROM generate_series(1,400000) n;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9, 'user', repeat('lorem ',20), n FROM generate_series(1,150) n;
ANALYZE chat_messages;
\echo PG newest-100
EXPLAIN (ANALYZE,BUFFERS,COSTS OFF) SELECT * FROM chat_messages WHERE session_id=9 ORDER BY id DESC LIMIT 100;
\echo PG system-10 no index
EXPLAIN (ANALYZE,BUFFERS,COSTS OFF) SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10;
CREATE INDEX i ON chat_messages(session_id,role,id);
ANALYZE chat_messages;
\echo PG system-10 with (session_id,role,id)
EXPLAIN (ANALYZE,BUFFERS,COSTS OFF) SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10;
S
for c in my:mysql ma:mariadb; do n=${c%%:*}; b=${c##*:}
docker exec -i $n $b -uroot -pp t --table 2>&1 <<'S'
CREATE TABLE chat_messages (id INT AUTO_INCREMENT PRIMARY KEY, session_id INTEGER NOT NULL, role ENUM('system','user','assistant') NOT NULL, content TEXT NOT NULL, created_at BIGINT NOT NULL);
INSERT INTO chat_messages(session_id,role,content,created_at) VALUES (100,'user',repeat('lorem ipsum ',20),1);
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(a.i*1000+b.i*10)%400,'user',repeat('lorem ipsum ',20),1 FROM (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<399) SELECT i FROM s) a, (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<999) SELECT i FROM s) b;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9,'user','x',1 FROM (WITH RECURSIVE s AS (SELECT 1 i UNION ALL SELECT i+1 FROM s WHERE i<150) SELECT i FROM s) a;
ANALYZE TABLE chat_messages;
SELECT version(), count(*) FROM chat_messages;
EXPLAIN SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10;
SET @a=NOW(6); SELECT count(*) FROM (SELECT * FROM chat_messages WHERE session_id=9 ORDER BY id DESC LIMIT 100) q; SELECT 'newest-100 us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
SET @a=NOW(6); SELECT count(*) FROM (SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10) q; SELECT 'system-10 us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
CREATE INDEX i ON chat_messages(session_id,role,id);
SET @a=NOW(6); SELECT count(*) FROM (SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10) q; SELECT 'system-10 indexed us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
EXPLAIN SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10;
S
done
python3 - <<'S'
import sqlite3,time
c=sqlite3.connect("/tmp/t.db"); print("sqlite",sqlite3.sqlite_version)
c.execute("CREATE TABLE chat_messages (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id INTEGER NOT NULL, role TEXT NOT NULL CHECK(role IN ('system','user','assistant')), content TEXT NOT NULL, created_at INTEGER NOT NULL)")
c.executemany("INSERT INTO chat_messages(session_id,role,content,created_at) VALUES(?,?,?,1)",((100+n%400,'user','lorem ipsum '*20) for n in range(400000)))
c.executemany("INSERT INTO chat_messages(session_id,role,content,created_at) VALUES(9,'user','x',1)",[()]*150); c.commit()
def t(q):
    b=time.perf_counter(); n=len(c.execute(q).fetchall()); print(q[28:],n,"rows",round((time.perf_counter()-b)*1000,2),"ms",c.execute("explain query plan "+q).fetchall())
a="SELECT * FROM chat_messages WHERE session_id=9 ORDER BY id DESC LIMIT 100"; s="SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10"
t(a);t(s);c.execute("create index i on chat_messages(session_id,role)");t(s);t(a)
S
echo ======= pgvector
$P <<'S'
CREATE EXTENSION vector; SELECT extversion FROM pg_extension WHERE extname='vector';
CREATE TABLE k (id SERIAL PRIMARY KEY, tenant_id TEXT NOT NULL, content TEXT NOT NULL, embedding vector(32) NOT NULL);
INSERT INTO k(tenant_id,content,embedding) SELECT 't'||(n%20),'c', (SELECT array_agg(random()+n*0)::vector FROM generate_series(1,32)) FROM generate_series(1,50000) n;
CREATE INDEX k_l2 ON k USING hnsw (embedding vector_l2_ops);
ANALYZE k;
SELECT '['||string_agg((random())::text,',')||']' AS v FROM generate_series(1,32) \gset
\echo A where_similar only + limit
PREPARE a(text,float8) AS SELECT * FROM k WHERE embedding <-> CAST($1 AS vector) < $2 LIMIT 5;
EXPLAIN (ANALYZE,COSTS OFF,SUMMARY ON) EXECUTE a(:'v',2.5);
\echo B documented shape: L2 bound, L2 order, limit
PREPARE b(text,float8,text) AS SELECT * FROM k WHERE embedding <-> CAST($1 AS vector) < $2 ORDER BY embedding <-> CAST($3 AS vector) LIMIT 5;
EXPLAIN (ANALYZE,COSTS OFF) EXECUTE b(:'v',2.5,:'v');
\echo B generic plan
SET plan_cache_mode=force_generic_plan; EXPLAIN (ANALYZE,COSTS OFF) EXECUTE b(:'v',2.5,:'v'); RESET plan_cache_mode;
\echo C cosine order with only an L2 index
PREPARE c(text,float8,text) AS SELECT * FROM k WHERE embedding <-> CAST($1 AS vector) < $2 ORDER BY embedding <=> CAST($3 AS vector) LIMIT 5;
EXPLAIN (ANALYZE,COSTS OFF) EXECUTE c(:'v',2.5,:'v');
CREATE INDEX k_cos ON k USING hnsw (embedding vector_cosine_ops);
\echo C2 with cosine index
EXPLAIN (ANALYZE,COSTS OFF) EXECUTE c(:'v',2.5,:'v');
\echo D order without limit
PREPARE d(text) AS SELECT * FROM k ORDER BY embedding <-> CAST($1 AS vector);
EXPLAIN (COSTS OFF) EXECUTE d(:'v');
\echo E tenant filter: fewer rows than the limit, then iterative scan
PREPARE e(text) AS SELECT * FROM k WHERE tenant_id='t3' AND id>49000 ORDER BY embedding <-> CAST($1 AS vector) LIMIT 5;
EXPLAIN (ANALYZE,COSTS OFF) EXECUTE e(:'v');
SET hnsw.iterative_scan=relaxed_order; EXPLAIN (ANALYZE,COSTS OFF) EXECUTE e(:'v');
S
