set +e; cargo test -p rullst-security form_guard; cargo test -p rullst-security --doc form_guard; cargo clippy -p rullst-security --all-features --all-targets -- -D warnings
