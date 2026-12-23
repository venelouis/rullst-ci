export TESTCONTAINERS_RYUK_DISABLED=true RULLST_REQUIRE_TESTCONTAINERS=true
python3 - <<'P'
for p in ['rullst-capital/src/quota/sql.rs','rullst-capital/src/webhook/sql.rs']:
    s=open(p).read()
    e='QuotaError::StorageUnavailable' if 'quota' in p else 'CapitalError::WebhookReplayStoreUnavailable'
    assert s.count('rullst_orm::__begin_on(&self.pool)')==1
    s=s.replace('rullst_orm::__begin_on(&self.pool)','self.pool.begin()')
    assert s.count('self.begin().await?')==2
    s=s.replace('self.begin().await?',f'rullst_orm::__begin_on(&self.pool).await.map_err(|_| {e})?')
    open(p,'w').write(s)
P
echo "== both stores begin with Pool::begin"
set +e
cargo test -p rullst-capital --features quota-sql,webhook-sql --no-fail-fast --test quota_sql_postgres --test quota_sql_mysql --test quota_sql_mariadb --test quota_sql_sqlite -- --test-threads=1 2>&1 | grep -E "^test |panicked|dropped after|result"
echo "== only the webhook store"
git checkout HEAD -- rullst-capital/src/quota/sql.rs
cargo test -p rullst-capital --features quota-sql,webhook-sql --no-fail-fast --test quota_sql_mysql --test quota_sql_mariadb -- --test-threads=1 2>&1 | grep -E "^test |panicked|dropped after|result"
true
