export TESTCONTAINERS_RYUK_DISABLED=true RULLST_REQUIRE_TESTCONTAINERS=true
f() { grep -E "^test result|FAILED|panicked|^error|^warning|Running" || true; }
set -o pipefail
for s in postgres mysql sqlite; do echo "== strict-$s"; cargo test -p rullst-capital --features quota-sql,webhook-sql,invoice-pdf,actix,conformance,rullst-orm/strict-$s --locked -- --test-threads=1 2>&1 | f; done
echo "== quota only"; cargo clippy -p rullst-capital --features quota-sql --all-targets --locked -- -D warnings 2>&1 | tail -3
echo "== webhook only"; cargo clippy -p rullst-capital --features webhook-sql --all-targets --locked -- -D warnings 2>&1 | tail -3
echo "== lms"; cargo test -p rullst-lms-example --locked 2>&1 | f
