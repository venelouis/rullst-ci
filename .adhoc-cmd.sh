P=fixture-pw-1; docker run -d --name redis1 --tmpfs /data -p 127.0.0.1::6379 redis:7.4-alpine redis-server --requirepass $P --appendonly yes --appendfsync always --maxmemory-policy noeviction >/dev/null 2>&1; sleep 3
export RULLST_MESSAGING_TEST_REDIS_PASSWORD=$P RULLST_MESSAGING_TEST_REDIS_URL=redis://$(docker port redis1 6379/tcp | head -1)
cargo test -p rullst-messaging --features redis-streams --test zz_acl -- --nocapture 2>&1 | grep -E "R |test result|error"
