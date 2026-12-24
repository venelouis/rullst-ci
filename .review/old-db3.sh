set -u
docker run -d --name pg -e POSTGRES_PASSWORD=p pgvector/pgvector:pg18 >/dev/null 2>&1
docker run -d --name my -e MYSQL_ROOT_PASSWORD=p -e MYSQL_DATABASE=t mysql:8.4 >/dev/null 2>&1
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t mariadb:11.4 >/dev/null 2>&1
sleep 45
P="docker exec -i pg psql -U postgres -X -q"
Q="SELECT * FROM chat_messages WHERE session_id=9 AND role='system' ORDER BY id DESC LIMIT 10"
H="SELECT * FROM chat_messages WHERE session_id=9 ORDER BY id DESC LIMIT 100"
echo "== PG generated DDL"
$P <<S
CREATE TABLE chat_messages (id SERIAL PRIMARY KEY, session_id INTEGER NOT NULL, role TEXT CHECK(role IN ('system','user','assistant')) NOT NULL, content TEXT NOT NULL, created_at BIGINT NOT NULL);
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(n%400), CASE WHEN n%2=0 THEN 'user' ELSE 'assistant' END, repeat('lorem ipsum ',20), n FROM generate_series(1,400000) n;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9, 'user', repeat('lorem ',20), n FROM generate_series(1,150) n;
ANALYZE chat_messages;
EXPLAIN (ANALYZE,COSTS OFF,BUFFERS) $Q;
CREATE INDEX i ON chat_messages(session_id,id);
EXPLAIN (ANALYZE,COSTS OFF,BUFFERS) $Q;
EXPLAIN (ANALYZE,COSTS OFF,BUFFERS) $H;
S
for c in my:mysql ma:mariadb; do n=${c%%:*}; b=${c##*:}; echo "== $b generated DDL"
docker exec -i $n $b -uroot -pp -f t 2>&1 <<S
CREATE TABLE chat_messages (id INTEGER PRIMARY KEY AUTO_INCREMENT, session_id INTEGER NOT NULL, role TEXT CHECK(role IN ('system','user','assistant')) NOT NULL, content TEXT NOT NULL, created_at BIGINT NOT NULL);
CREATE TABLE IF NOT EXISTS chat_messages (id INTEGER PRIMARY KEY AUTO_INCREMENT, session_id INTEGER NOT NULL, role TEXT NOT NULL CHECK(role IN ('system','user','assistant')), content TEXT NOT NULL, created_at BIGINT NOT NULL);
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 100+(a.i*1000+b.i*10)%400,'user',repeat('lorem ipsum ',20),1 FROM (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<399) SELECT i FROM s) a, (WITH RECURSIVE s AS (SELECT 0 i UNION ALL SELECT i+1 FROM s WHERE i<999) SELECT i FROM s) b;
INSERT INTO chat_messages(session_id,role,content,created_at) SELECT 9,'user','x',1 FROM (WITH RECURSIVE s AS (SELECT 1 i UNION ALL SELECT i+1 FROM s WHERE i<150) SELECT i FROM s) a;
ANALYZE TABLE chat_messages;
EXPLAIN $Q;
SET @a=NOW(6); SELECT count(*) FROM ($Q) q; SELECT 'system-10 us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
CREATE INDEX i ON chat_messages(session_id,id);
EXPLAIN $Q;
SET @a=NOW(6); SELECT count(*) FROM ($Q) q; SELECT 'system-10 with (session_id,id) us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
SET @a=NOW(6); SELECT count(*) FROM ($H) q; SELECT 'newest-100 with (session_id,id) us', TIMESTAMPDIFF(MICROSECOND,@a,SYSDATE(6));
S
done
echo ======= pgvector
$P <<'S' | sed -E "s/'\[[0-9.,e-]+\]'/'[..]'/g; s/ {20,}/ /g; s/-{20,}/--/g"
CREATE EXTENSION vector; SELECT extversion FROM pg_extension WHERE extname='vector';
CREATE TABLE k (id SERIAL PRIMARY KEY, tenant_id TEXT NOT NULL, content TEXT NOT NULL, embedding vector(32) NOT NULL);
INSERT INTO k(tenant_id,content,embedding) SELECT 't'||(n%20),'c', ARRAY(SELECT random() FROM generate_series(1,32) WHERE n>0)::vector FROM generate_series(1,50000) n;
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
