export CARGO_PROFILE_DEV_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
for t in mysql:8.0 mysql:8.4 mariadb:11.4 mariadb:11.8; do docker pull -q $t >/dev/null; done
[ "$1" = apart ] && sudo sysctl -w net.ipv4.ip_local_port_range="40000 60999"
cat > /tmp/step.sh <<'STEP'
set -e
cargo test -p rullst-orm --features drivers-all --test matrix_postgres --test matrix_mysql --test matrix_mariadb --test matrix_mariadb_snapshot -- --test-threads=1
cargo test -p rullst-orm --no-default-features --features surrealdb --test matrix_surrealdb --test matrix_document_recovery
cargo test -p rullst-orm --no-default-features --features turso --test matrix_turso
cargo test -p rullst-orm --no-default-features --features scout-http --test matrix_meilisearch
cargo test -p rullst-orm --no-default-features --features pgvector,strict-postgres --test matrix_pgvector
cargo test -p rullst-orm --no-default-features --features redis --test matrix_redis_data
cargo test -p rullst-studio --no-default-features --features local --test data_browser_mutation_sqlite -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features local --test studio_integration_tests -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features strict-postgres --test data_browser_mutation_postgres -- --test-threads=1
cargo test -p rullst-studio --test data_browser_mutation_postgres -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features strict-mysql --test data_browser_mutation_mysql -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features strict-mysql --test data_browser_mutation_mariadb -- --test-threads=1
cargo test -p rullst-studio --test nl_sql_flow --test nl_sql_flow_memory --test nl_sql_flow_memory_shared --test nl_sql_flow_postgres --test nl_sql_flow_mysql --test nl_sql_flow_mariadb -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features strict-sqlite --test nl_sql_flow --test nl_sql_flow_memory --test nl_sql_flow_memory_shared -- --test-threads=1
cargo test -p rullst-studio --no-default-features --features strict-mysql --test nl_sql_flow_mysql --test nl_sql_flow_mariadb -- --test-threads=1
cargo test -p rullst-nexus --no-default-features --test tenant_audit -- --test-threads=1
cargo test -p rullst-nexus --test sql_matrix_postgres --test sql_matrix_mysql --test sql_matrix_mariadb -- --test-threads=1
cargo test -p rullst-nexus --no-default-features --features strict-mysql --test sql_matrix_mysql --test sql_matrix_mariadb -- --test-threads=1
cargo test -p rullst-ai --features sql-memory --test sql_chat_memory_postgres --test sql_chat_memory_mysql --test sql_chat_memory_mariadb -- --test-threads=1
cargo test -p rullst-capital --features quota-sql,webhook-sql --test quota_sql_postgres --test quota_sql_mysql --test quota_sql_mariadb -- --test-threads=1
STEP
# compile first, so that the containers follow each other as in CI
sed 's/ -- --test-threads=1//; s/$/ --no-run/' /tmp/step.sh | sed '1d' > /tmp/build.sh; bash /tmp/build.sh > /tmp/b.txt 2>&1
( while :; do echo "@ $(date +%H:%M:%S.%N)"; ss -Htan; sleep 0.2; done > /tmp/socks.txt 2>/dev/null ) & sampler=$!
for i in 1 2; do
  : > /tmp/socks.txt; since=$(date '+%Y-%m-%d %H:%M:%S'); bash /tmp/step.sh > o.txt 2>&1; s=$?
  echo "## $1 pass $i: exit $s; $(grep -c '^test .* ok$' o.txt) tests ok; max TIME_WAIT $(awk '$1=="@"{if(n>m)m=n;n=0} $1=="TIME-WAIT"{n++} END{print m+0}' /tmp/socks.txt)"
  sudo journalctl -u docker --since "$since" --no-pager | grep -o "Failed to allocate port.*attempt=[0-9]* error=.*tcp" | sed 's/error=.*0.0.0.0:/ port /' > w.txt
  echo "Docker port retries: $(wc -l < w.txt)"; sort w.txt | sed 's/ *port.*//' | uniq -c | head -12
  if [ $s != 0 ]; then grep -E "FAILED|panicked|failed to bind" o.txt | cut -c1-420 | head -6; tail -12 w.txt
    p=$(grep -o "failed to bind host port [^ ]*" o.txt | head -1 | sed 's/.*:\([0-9]*\).*/\1/'); [ -n "$p" ] && { echo "last holders of ports $((p-14))..$((p+2)): port state peer samples"; awk -v p=$p '$1!="@"{n=split($4,a,":"); q=a[n]; if(q>=p-14&&q<=p+2) print q,$1,$4,$5}' /tmp/socks.txt | sort | uniq -c | sort -k2n | head -40; }
  fi
done; kill $sampler; exit 0
