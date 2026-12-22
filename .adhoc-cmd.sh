set +e; r=0; export RULLST_REQUIRE_TESTCONTAINERS=1; T="cargo test -p rullst-orm --all-features --test outbox_claim_postgres_test"
cargo clippy -p rullst-orm --all-features --test outbox_claim_postgres_test -- -D warnings || r=1
echo "== new"; $T || r=1
for c in 3d0effe2e039652c5b4cc32f891047942dc6303d 84ee8488a; do
git fetch -q --depth 60 https://github.com/Rullst/Rullst main perf/orm-small-savings; git checkout -q $c -- rullst-orm/src || r=1; touch rullst-orm/src/lib.rs rullst-orm/src/outbox/sql.rs rullst-orm/src/outbox.rs
[ $c = 84ee8488a ] && sed -i "s/^    a_new_event_takes_one_statement().await;//; s/^async fn a_new_event/#[allow(dead_code)] async fn a_new_event/" rullst-orm/tests/outbox_claim_postgres_test.rs
echo "== on $c"; $T 2>&1 | grep "panicked\|assertion\|called\|test result\|^error" -A1; done; exit $r
