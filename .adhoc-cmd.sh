set +e; rc=0; t(){ s=$SECONDS; echo "== $*"; "$@" 2>&1 | grep -E "test result: F|FAILED|panicked|^error|Running tests/.*XX|to rerun|passed" | grep -v "ok\. 0 passed" | awk '/test result: ok/{n+=$4;next}{print}END{print "ok-tests",n}'; r=${PIPESTATUS[0]}; echo "-- rc $r $((SECONDS-s))s"; [ $r = 0 ] || rc=1; }
export TESTCONTAINERS_RYUK_DISABLED=true RULLST_REQUIRE_TESTCONTAINERS=true
t cargo test -p rullst-orm --no-default-features --features strict-sqlite --test matrix_sqlite --test derived_from_row_test
t cargo test -p rullst-core --features orm,drivers-all --locked --lib db::backup
t cargo test --locked --no-fail-fast -p rullst-orm -p rullst-studio -p rullst-nexus -p rullst -p rullst-mail -p rullst-connect --features rullst-orm/drivers-all,rullst/orm,rullst/drivers-all,rullst/queue-sqlite,rullst/oauth --lib --bins --tests
t cargo test -p rullst-orm --no-default-features --test missing_driver_test --locked
t cargo test -p rullst-core --no-default-features --locked --lib without_the_orm_feature
t cargo test -p rullst-studio --no-default-features --features local --test data_browser_mutation_sqlite --test studio_integration_tests
docker run -d --name r -p 6379:6379 redis:7-alpine >/dev/null; sleep 3; export RULLST_TEST_REDIS_URL=redis://127.0.0.1:6379
t cargo test -p rullst-orm --features redis,drivers-all --test query_cache_live --test query_cache_invalidation_live --test query_cache_transaction_test --test redis_hash_scope_live --test redis_outage_bound_test --test post_commit_transaction_test --test scout_post_commit_test
exit $rc
