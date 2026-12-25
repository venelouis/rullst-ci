export CARGO_PROFILE_DEV_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
docker version --format '{{.Server.Version}}'; sysctl net.ipv4.ip_local_port_range
docker pull -q mysql:8.0; docker pull -q mysql:8.4
cargo test -q --locked -p rullst-ai --features sql-memory --test sql_chat_memory_mysql --no-run 2>&1 | grep -E "^error" -A9
T="cargo test -q --locked -p rullst-ai --features sql-memory --test sql_chat_memory_mysql -- --test-threads=1"
one() { $T "$1" > o.txt 2>&1; s=$?; echo "$2 round $3: exit $s; TIME_WAIT $(ss -Htan state time-wait | wc -l)"; if [ $s != 0 ]; then p=$(grep -o "0.0.0.0:[0-9]*/tcp" o.txt | head -1 | grep -o ":[0-9]*" | tr -d :); echo "port $p"; ss -tanp | grep -E "[:.]$p\b" | head -5; grep -o "failed to bind.*\|panicked.*" o.txt | head -3; fi; }
for i in 1 2 3 4 5 6; do one orders_mysql alone $i; done
for i in 1 2 3 4 5 6 7 8; do one cancelled_calls cancelled $i; one orders_mysql after $i; done
exit 0
