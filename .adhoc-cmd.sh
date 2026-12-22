cargo test -p rullst-mail --all-features --lib smtp 2>&1 | grep -E "test result|FAILED|panicked|^error" ; cargo clippy -p rullst-mail --all-features --all-targets -- -D warnings 2>&1 | tail -3
