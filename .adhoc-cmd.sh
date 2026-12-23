cargo fmt --all --check | head -20; cargo test --locked -p rullst-core --all-features --lib security::waf > /tmp/o 2>&1 || true; grep -E "^test result|^error|panicked" -A5 /tmp/o | head -60; true
