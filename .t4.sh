set +e
export RULLST_REQUIRE_TESTCONTAINERS=true CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
G() { grep -E "^error|^test |FAILED|test result|connection [0-9]" | cut -c1-200 | head -60; }
A="cargo test -p rullst-ai --features sql-memory --no-fail-fast --test sql_chat_memory_mysql --test sql_chat_memory_mariadb"
for i in 1 2 3 4; do $A cancelled 2>&1 | G; done
echo "== hook out"; sed -i 's/rullst_orm::__settle_on_release(options)/options/' rullst-ai/src/ai/memory/sql.rs
for i in 1 2 3 4 5; do $A cancelled 2>&1 | G; done
