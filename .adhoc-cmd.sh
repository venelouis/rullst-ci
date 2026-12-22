set +e; export RULLST_REQUIRE_TESTCONTAINERS=1
git fetch -q --depth 1 https://github.com/Rullst/Rullst 3d0effe2e039652c5b4cc32f891047942dc6303d; git checkout -q FETCH_HEAD -- rullst-orm/src; grep -c "tgrelid" rullst-orm/src/outbox/sql.rs
cargo test -p rullst-orm --all-features --test outbox_claim_postgres_test 2>&1 | grep "panicked\|assertion\|test result\|^error"; exit 0
