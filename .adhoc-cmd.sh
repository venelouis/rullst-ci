
set +e
f() { grep -E "^error|^  *-->|(^|\.\.\. )[ATHR] |panicked|test result: (F|.* [1-9][0-9]* passed)|FAILED"; }
cargo test -p rullst-mail --features conformance --lib --test zz_scan --test delivery_identity --test conformance -- --nocapture --test-threads=2 2>&1 | f
cargo test -p rullst-ai --lib durable -- --nocapture --test-threads=1 2>&1 | f
cargo test -p rullst-security --lib honey -- --nocapture --test-threads=1 2>&1 | f
P=fixture-pw-1; docker run -d --name r --tmpfs /data -p 127.0.0.1::6379 redis:7.4-alpine redis-server --requirepass $P --appendonly yes --appendfsync always --maxmemory-policy noeviction >/dev/null; sleep 3
export RULLST_MESSAGING_TEST_REDIS_PASSWORD=$P RULLST_MESSAGING_TEST_REDIS_URL=redis://$(docker port r 6379/tcp | head -1)
cargo test -p rullst-messaging --features redis-streams --test zz_acl -- --nocapture 2>&1 | f
true
