cargo test --locked -p rullst-core --features orm,drivers-all --lib db::backup > /tmp/o 2>&1 || echo EXIT; grep -E "^test result|FAILED|panicked|^error" -A6 /tmp/o | head -40; true
