cargo test -p rullst-iot --all-features --test ota_resume 2>&1 | tail -6; cargo clippy -p rullst-iot --all-features --all-targets -- -D warnings 2>&1 | tail -2
