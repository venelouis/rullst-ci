cargo fmt --all --check | head -20; cargo test --locked -p rullst-core --all-features --lib security::waf > /tmp/o 2>&1; grep -E "^test result|^error|FAILED|panicked" -A7 /tmp/o | head -60; true
