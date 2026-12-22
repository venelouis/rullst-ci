cargo test --release -p rullst-core --lib --all-features scan_cost -- --ignored --nocapture 2>&1 | grep -v Compiling | tail -n 60
