cargo test -p rullst-core --features drivers-all --lib -- db::backup test_logging server::limits > /tmp/o 2>&1 || true; tail -n 190 /tmp/o; grep "test result: ok" /tmp/o
