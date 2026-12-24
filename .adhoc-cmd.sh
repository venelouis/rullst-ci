cargo build -q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_load 2>&1 | tail -60
rm -f /tmp/l.db*; URL="sqlite:/tmp/l.db?mode=rwc" KIND=sqlite POOLS=5 MODES=plain,cancel WORKERS=8 SECONDS=3 target/debug/examples/zz_load
